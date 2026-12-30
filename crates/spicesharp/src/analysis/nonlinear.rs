//! Newton iteration at the junction voltages. Diodes eliminate series
//! resistance analytically, transistors use private junction nodes.
use super::{BTreeMap, C, Circuit, Drive, Element, Error, Matrix, StampTarget};
use crate::{DiodeModel, behavior};
mod shared;

#[derive(Default)]
pub(super) struct Stamps<'a> {
    pub switches: crate::SwitchStates,
    pub custom: BTreeMap<&'a str, behavior::Stamp>,
    pub diodes: BTreeMap<&'a str, Stamp>,
    pub mos1: BTreeMap<&'a str, super::mos1::Stamp>,
    pub jfet: BTreeMap<&'a str, super::jfet::Stamp>,
    pub bipolar: BTreeMap<&'a str, super::bipolar::Stamp>,
}
impl<'a> Stamps<'a> {
    fn load_models(
        &mut self,
        circuit: &Circuit<'a>,
        drive: &Drive<'_>,
        custom: &[behavior::Bias<'a>],
        mos: &[super::mos1::Bias<'a, '_>],
        fets: &[super::jfet::Bias<'a, '_>],
    ) -> Result<(), Error> {
        let groups = &circuit.groups;
        let hz = drive.ac.then_some(drive.s.im / super::TAU);
        groups.collect(&mut self.custom, custom.iter().map(|m| (m.name, m)), |m| {
            m.stamp(hz)
        })?;
        groups.collect(&mut self.mos1, mos.iter().map(|m| (m.name, m)), |m| {
            m.stamp(drive)
        })?;
        groups.collect(&mut self.jfet, fets.iter().map(|m| (m.name, m)), |m| {
            m.stamp(drive)
        })
    }

    fn update_models(
        &self,
        circuit: &Circuit<'a>,
        drive: &Drive<'_>,
        x: &[C],
        custom: &mut [behavior::Bias<'a>],
        mos: &mut [super::mos1::Bias<'a, '_>],
        fets: &mut [super::jfet::Bias<'a, '_>],
    ) -> Result<Option<&'a str>, Error> {
        let groups = &circuit.groups;
        let tol = &circuit.tolerances;
        let custom = groups.converge(custom.iter_mut().map(|m| (m.name, m)), |m| {
            m.update(x, &self.custom[m.name], tol)
        })?;
        let mos = groups.converge(mos.iter_mut().map(|m| (m.name, m)), |m| {
            m.update(drive, x, &self.mos1, tol)
        })?;
        let fets = groups.converge(fets.iter_mut().map(|m| (m.name, m)), |m| {
            m.update(drive, x, &self.jfet, tol)
        })?;
        Ok(fets.or(mos).or(custom))
    }

    fn update_bipolars(
        &mut self,
        transistors: &[(&'a str, [usize; 5], super::bipolar::Context<'_>)],
        biases: &mut [[f64; 4]],
        x: &[C],
        tol: &crate::Tolerances,
        parallel: &shared::Groups<'_>,
    ) -> Result<Option<&'a str>, Error> {
        let mut failed = None;
        for (&(name, [c, b, e, ext, sub], ctx), v) in transistors.iter().zip(biases) {
            let stamp = self
                .bipolar
                .get_mut(name)
                .ok_or_else(|| Error::Unknown(name.into()))?;
            let (next, done) = stamp.update(
                ctx,
                [x[b] - x[e], x[b] - x[c], x[ext] - x[c], x[sub] - x[c]],
                tol,
                parallel.contains(name),
            )?;
            *v = next;
            if !done {
                failed = Some(name);
            }
        }
        Ok(failed)
    }

    pub(super) fn load_diode(
        &self,
        matrix: &mut dyn StampTarget,
        device: &crate::Device<'_>,
        model: DiodeModel,
        drive: &Drive<'_>,
    ) {
        let (p, n, name) = (device.p, device.n, device.name);
        if drive.hold_storage && model.stores_charge() {
            // Vterminal = Vjunction + Rs * I. The branch current includes
            // displacement current and remains an unknown even at Rs=0.
            let row = drive.extra_branches[name];
            matrix.branch(p, n, row);
            matrix.add(row, row, (-model.resistance).into());
            matrix.source(row, drive.history(name));
        } else {
            let d = &self.diodes[name];
            if let Some(row) = d.row {
                // Invert the intrinsic tangent about its bias point. This
                // keeps the terminal current in KCL instead of recovering
                // it by subtracting two large companion currents.
                let r = d.conductance.recip();
                matrix.branch(p, n, row);
                matrix.add(row, row, (-(r + model.resistance)).into());
                matrix.source(row, (-r).mul_add(d.bias_current, d.junction).into());
                return;
            }
            matrix.transconductance(p, n, p, n, d.admittance);
            matrix.source(p, -d.offset);
            matrix.source(n, d.offset);
        }
    }
}

pub(super) struct Stamp {
    pub admittance: C,
    pub capacitance: f64,
    pub offset: C,
    junction: f64,
    conductance: f64,
    intercept: f64,
    bias_current: f64,
    row: Option<usize>,
}

impl Stamp {
    fn new(model: &DiodeModel, v: f64, drive: &Drive<'_>, name: &str) -> Result<Self, Error> {
        let state = model.junction(v)?;
        let intrinsic = drive.s * state.capacitance + state.conductance;
        let series = intrinsic * model.resistance + C::ONE;
        let bias_current = drive.s.re.mul_add(state.charge, drive.history(name).re) + state.current;
        let intercept = if drive.ac {
            0.
        } else {
            (-intrinsic.re).mul_add(v, bias_current)
        };
        let admittance = intrinsic.fdiv(series);
        let offset = C::from(intercept).fdiv(series);
        if !admittance.is_finite() || !offset.is_finite() {
            return Err(Error::NonFinite);
        }
        Ok(Self {
            admittance,
            capacitance: state.capacitance,
            offset,
            junction: v,
            conductance: intrinsic.re,
            intercept,
            bias_current,
            row: None,
        })
    }

    pub fn current(&self, terminal: C) -> C {
        self.admittance * terminal + self.offset
    }

    pub(super) fn solved_current(&self, x: &[C], terminal: C) -> C {
        self.row
            .map_or_else(|| self.current(terminal), |row| x[row])
    }

    fn update(
        &self,
        model: &DiodeModel,
        (terminal, estimated): (f64, f64),
        drive: &Drive<'_>,
        name: &str,
        tolerances: &crate::Tolerances,
    ) -> Result<(f64, bool), Error> {
        let rs = model.resistance;
        let raw = if self.row.is_some() {
            (-rs).mul_add(estimated, terminal)
        } else {
            (-rs).mul_add(self.intercept, terminal) / rs.mul_add(self.conductance, 1.)
        };
        if !raw.is_finite() {
            return Err(Error::NonFinite);
        }
        let next = model.limit(self.junction, raw);
        // A limited step cannot be accepted, even when the update is tiny.
        if next.to_bits() != raw.to_bits() || !tolerances.voltage_ok(self.junction, next) {
            return Ok((next, false));
        }
        let j = model.junction(next)?;
        if self.row.is_some() && model.knee().is_none_or(|k| self.junction.min(next) > -k) {
            // Above avalanche both transport slope and depletion
            // capacitance are monotone. The difference between the
            // nonlinear current and its tangent is bounded by the step
            // times the change in slope. The large history term cancels.
            let slope = drive.s.re.mul_add(j.capacitance, j.conductance);
            let error = (slope - self.conductance) * (next - self.junction);
            if tolerances.current_ok(0., error) {
                return Ok((next, true));
            }
        }
        let actual = drive.s.re.mul_add(j.charge, drive.history(name).re) + j.current;
        Ok((next, tolerances.current_ok(actual, estimated)))
    }
}

impl<'a> Circuit<'a> {
    pub(super) fn bipolar_devices(
        &self,
        drive: &Drive<'_>,
    ) -> Vec<(&'a str, [usize; 5], super::bipolar::Context<'_>)> {
        self.devices
            .iter()
            .filter_map(|d| match &d.element {
                Element::Bipolar(base, model) => {
                    let [c, b, e] = self.bipolar_nodes[d.name];
                    let ctx = super::bipolar::Context {
                        model,
                        // DC operating points do not depend on stored charge.
                        dynamics: if drive.ac || drive.bipolar.contains_key(d.name) {
                            self.dynamics.get(d.name)
                        } else {
                            None
                        },
                        s: drive.s,
                        ac: drive.ac,
                        history: drive.bipolar.get(d.name).copied().unwrap_or_default(),
                    };
                    Some((
                        d.name,
                        [c, b, e, self.nodes[base], self.substrate_node(d.name)],
                        ctx,
                    ))
                }
                _ => None,
            })
            .collect()
    }

    fn diode_devices(&self, drive: &Drive<'_>) -> Vec<(&crate::Device<'a>, &DiodeModel)> {
        self.devices
            .iter()
            .filter_map(|d| match &d.element {
                Element::Diode(model) if !drive.extra_branches.contains_key(d.name) => {
                    Some((d, model))
                }
                _ => None,
            })
            .collect()
    }

    fn constrained_solution(
        &self,
        drive: &Drive<'_>,
        switches: &crate::SwitchStates,
        constraints: &Constraints<'_, '_>,
        stamps: &Stamps<'_>,
    ) -> Result<Vec<C>, Error> {
        let mut matrix = constraints.matrix(stamps, self)?;
        self.load_devices(&mut matrix, |target, d| {
            if let Some(rule) = constraints.diffusion.get(d.name) {
                rule.load(target, d.p, d.n, drive.extra_branches[d.name]);
            } else if !constraints.parallel.contains(d.name)
                || !matches!(d.element, Element::Capacitor(_) | Element::Diode(_))
            {
                self.stamp(target, d, drive, stamps, switches)?;
            }
            Ok(())
        })?;
        self.stamp_mutual(&mut matrix, drive);
        constraints.load_parallel(&mut matrix, self, drive, stamps)?;
        matrix.solve(
            &constraints.labels,
            self.pivoting,
            self.matrix_execution.as_ref(),
        )
    }

    pub(super) fn iterate_fixed(
        &self,
        drive: &Drive<'_>,
        switches: &crate::SwitchStates,
    ) -> Result<(Vec<C>, Stamps<'a>), Error> {
        let junctions = self.diode_devices(drive);
        let mut bias = vec![0.; junctions.len()];
        let transistors = self.bipolar_devices(drive);
        let mut biases = transistors
            .iter()
            .map(|(_, _, ctx)| ctx.initial_bias())
            .collect::<Vec<_>>();
        let mut mos = super::mos1::devices(self);
        let mut fets = super::jfet::devices(self);
        let mut custom = behavior::devices(self);
        let linear = junctions.is_empty()
            && transistors.is_empty()
            && fets.is_empty()
            && mos.is_empty()
            && custom.is_empty();
        if drive.ac && !linear {
            // The AC excitation never changes the DC operating point.
            let (dc, stamps) = self.iterate_fixed(&Drive::default(), switches)?;
            for model in &mut custom {
                model.initialize(&dc)?;
            }
            for m in &mut mos {
                m.initialize(&dc);
            }
            for fet in &mut fets {
                fet.initialize(&dc);
            }
            for ((_, nodes, ctx), v) in transistors.iter().zip(&mut biases) {
                *v = ctx.bias(*nodes, &dc);
            }
            for ((d, model), v) in junctions.iter().zip(&mut bias) {
                let terminal = dc[d.p] - dc[d.n];
                let current = stamps.diodes[d.name].current(terminal);
                *v = (-model.resistance).mul_add(current.re, terminal.re);
            }
        }
        let mut constraints = Constraints::new(self, drive, &transistors, &fets, &mos)?;
        let base_rows = constraints.labels.len();
        let mut last = "";
        for _ in 0..self.iteration_limit {
            let mut stamps = Stamps::default();
            stamps.load_models(self, drive, &custom, &mos, &fets)?;
            self.groups.collect(
                &mut stamps.bipolar,
                transistors
                    .iter()
                    .zip(&biases)
                    .map(|(&(name, _, ctx), &v)| (name, (ctx, v))),
                |(ctx, v)| super::bipolar::Stamp::new(ctx, v),
            )?;
            constraints.load_junctions(
                &self.groups,
                drive,
                &junctions,
                &bias,
                base_rows,
                &mut stamps,
            )?;
            let x = self.constrained_solution(drive, switches, &constraints, &stamps)?;
            if drive.ac || linear {
                return Ok((x, stamps));
            }
            let tol = &self.tolerances;
            let mut failed =
                stamps.update_models(self, drive, &x, &mut custom, &mut mos, &mut fets)?;
            failed = stamps
                .update_bipolars(&transistors, &mut biases, &x, tol, &constraints.parallel)?
                .or(failed);
            let diodes = junctions
                .iter()
                .zip(&mut bias)
                .map(|(&(d, model), v)| (d.name, (d, model, v)));
            failed = self
                .groups
                .converge(diodes, |(d, model, v)| {
                    let terminal = x[d.p] - x[d.n];
                    let stamp = &stamps.diodes[d.name];
                    let estimated = stamp.solved_current(&x, terminal);
                    let (next, done) =
                        stamp.update(model, (terminal.re, estimated.re), drive, d.name, tol)?;
                    *v = next;
                    Ok(done)
                })?
                .or(failed);
            let Some(name) = failed.or_else(|| constraints.parallel.unsettled(&stamps, &x)) else {
                constraints.currents(&x, &mut stamps)?;
                return Ok((x, stamps));
            };
            last = name;
        }
        Err(Error::NoConvergence(last.into()))
    }
}

enum Terminal {
    Bipolar { collector: usize, junction: usize },
    Jfet(usize),
    Mos1(usize),
}

struct Hold {
    p: usize,
    n: usize,
    terminal: Terminal,
    rule: Option<super::rail::CurrentRule>,
    row: usize,
    voltage: f64,
}

struct Constraints<'s, 'a> {
    labels: std::borrow::Cow<'s, [&'a str]>,
    holds: Vec<Hold>,
    parallel: shared::Groups<'a>,
    diffusion: BTreeMap<&'a str, super::rail::CurrentRule>,
}

impl<'s, 'a> Constraints<'s, 'a> {
    fn new(
        circuit: &'s Circuit<'a>,
        drive: &Drive<'a>,
        transistors: &[(&'a str, [usize; 5], super::bipolar::Context<'_>)],
        fets: &[super::jfet::Bias<'a, '_>],
        mos: &[super::mos1::Bias<'a, '_>],
    ) -> Result<Self, Error> {
        // Zero-time holds use the actual intrinsic nodes, even behind
        // bias-dependent base resistance. Allocate one KVL row per independent hold.
        let mut labels = std::borrow::Cow::Borrowed(circuit.labels.as_slice());
        for (&name, &index) in &drive.extra_branches {
            debug_assert_eq!(index, labels.len());
            labels.to_mut().push(name);
        }
        let mut holds = Vec::new();
        for &(name, [c, b, e, ext, sub], ctx) in transistors {
            for (junction, ((p, n), value)) in [(b, e), (b, c), (ext, c), (sub, c)]
                .into_iter()
                .zip(ctx.history.hold)
                .enumerate()
            {
                if let Some(voltage) = value {
                    if p == n && voltage == 0. {
                        continue;
                    }
                    holds.push(Hold {
                        p,
                        n,
                        rule: None,
                        terminal: Terminal::Bipolar {
                            collector: c,
                            junction,
                        },
                        row: labels.len(),
                        voltage,
                    });
                    labels.to_mut().push(name);
                }
            }
        }

        let parallel = shared::Groups::new(circuit, drive, &holds, &mut labels)?;
        let mut constraints = Self {
            labels,
            holds,
            parallel,
            diffusion: super::rail::Rails::diffusion_holds(
                circuit.labels.len(),
                &circuit.devices,
                drive,
            )?,
        };
        if let Some(edge) = &drive.fet_edge
            && !(fets.is_empty() && mos.is_empty())
        {
            let mut rails = super::rail::Rails::new(circuit.labels.len(), &circuit.devices, drive);
            for fet in fets {
                constraints.hold_gate(fet, edge, &mut rails)?;
            }
            for fet in mos {
                let left = edge.mos[fet.name].previous;
                let right = drive.mos1[fet.name].previous;
                for (i, (a, b)) in super::mos1::BRANCHES.into_iter().enumerate() {
                    let [p, n] = [fet.nodes[a], fet.nodes[b]];
                    let voltage = fet.model.common().sign() * left.voltage[i];
                    let cap = right.capacitance[i];
                    if cap == 0. || (p == n && voltage == 0.) {
                        continue;
                    }
                    let row = constraints.labels.len();
                    let rule = rails.hold(edge, fet.name, [p, n], voltage, row, cap)?;
                    constraints.holds.push(Hold {
                        p,
                        n,
                        voltage,
                        row,
                        rule,
                        terminal: Terminal::Mos1(i),
                    });
                    constraints.labels.to_mut().push(fet.name);
                }
            }
        }
        Ok(constraints)
    }

    fn hold_gate(
        &mut self,
        fet: &super::jfet::Bias<'a, '_>,
        edge: &super::rail::Edge<'_>,
        rails: &mut super::rail::Rails<'a>,
    ) -> Result<(), Error> {
        let [d, g, s] = fet.nodes;
        let caps = [fet.model.cgs, fet.model.cgd];
        let state = edge.jfets.get(fet.name).copied().unwrap_or_default();
        for (junction, n) in [s, d].into_iter().enumerate() {
            let voltage = state.voltage[junction];
            if caps[junction] == 0. || (g == n && voltage == 0.) {
                continue;
            }
            let (_, cap) = fet
                .model
                .depletion(fet.model.sign() * voltage, caps[junction])?;
            let row = self.labels.len();
            let rule = rails.hold(edge, fet.name, [g, n], voltage, row, cap)?;
            self.holds.push(Hold {
                p: g,
                n,
                voltage,
                row,
                rule,
                terminal: Terminal::Jfet(junction),
            });
            self.labels.to_mut().push(fet.name);
        }
        Ok(())
    }

    fn load_junctions<'c: 'a>(
        &mut self,
        groups: &crate::parallel::Groups<'_>,
        drive: &Drive<'_>,
        junctions: &[(&crate::Device<'c>, &DiodeModel)],
        bias: &[f64],
        base_rows: usize,
        stamps: &mut Stamps<'c>,
    ) -> Result<(), Error> {
        if self.labels.len() > base_rows {
            self.labels.to_mut().truncate(base_rows);
        }
        groups.evaluate(
            junctions
                .iter()
                .zip(bias)
                .map(|(&(d, model), &v)| (d.name, (d.name, model, v))),
            |(name, model, v)| Ok((model.stores_charge(), Stamp::new(model, v, drive, name)?)),
            |name, (stores_charge, mut stamp)| {
                // Allocate stiff companion branch rows in circuit order.
                if drive.s.re > 0. && stores_charge && stamp.conductance > 1. {
                    stamp.row = Some(self.labels.len());
                    self.labels.to_mut().push(name);
                }
                stamps.diodes.insert(name, stamp);
            },
        )
    }

    fn matrix(&self, stamps: &Stamps<'_>, circuit: &Circuit<'_>) -> Result<Matrix, Error> {
        let mut matrix = Matrix::for_circuit(self.labels.len(), circuit.local.as_ref())?;
        for h in &self.holds {
            if matches!(h.terminal, Terminal::Bipolar { junction: 0, .. })
                && self.parallel.contains(self.labels[h.row])
            {
                continue;
            }
            if let Some(rule) = &h.rule {
                rule.load(&mut matrix, h.p, h.n, h.row);
                continue;
            }
            matrix.branch(h.p, h.n, h.row);
            if let Terminal::Bipolar {
                collector,
                junction: 0,
            } = h.terminal
                && let Some((gain, rhs)) = stamps.bipolar[self.labels[h.row]].forward_constraint()
            {
                matrix.add(h.row, h.p, gain.into());
                matrix.add(h.row, collector, (-gain).into());
                matrix.source(h.row, rhs.into());
            } else {
                matrix.source(h.row, h.voltage.into());
            }
        }
        Ok(matrix)
    }

    // Only the converged branch currents belong to the terminal readings.
    // These signed MNA currents already include the physical polarity.
    fn currents(&self, x: &[C], stamps: &mut Stamps<'_>) -> Result<(), Error> {
        for h in &self.holds {
            let name = self.labels[h.row];
            match h.terminal {
                Terminal::Bipolar { junction, .. } => {
                    let stamp = stamps
                        .bipolar
                        .get_mut(name)
                        .ok_or_else(|| Error::Unknown(name.into()))?;
                    stamp.held_currents[junction] = x[h.row];
                }
                Terminal::Mos1(junction) => {
                    let stamp = stamps
                        .mos1
                        .get_mut(name)
                        .ok_or_else(|| Error::Unknown(name.into()))?;
                    stamp.held[junction] = x[h.row];
                }
                Terminal::Jfet(junction) => {
                    let stamp = stamps
                        .jfet
                        .get_mut(name)
                        .ok_or_else(|| Error::Unknown(name.into()))?;
                    stamp.held[junction] = x[h.row];
                }
            }
        }
        Ok(())
    }
}

impl Circuit<'_> {
    pub(super) fn stamp_mutual(&self, matrix: &mut Matrix, drive: &Drive<'_>) {
        for pair in &self.mutual {
            let (i, j) = (self.branches[pair.a], self.branches[pair.b]);
            let z = if drive.hold_storage {
                C::from(pair.mutual)
            } else {
                -drive.s * pair.mutual
            };
            matrix.add(i, j, z);
            matrix.add(j, i, z);
        }
    }
}
