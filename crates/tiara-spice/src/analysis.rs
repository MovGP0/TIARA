use crate::matrix::{Matrix, StampTarget};
use crate::{Circuit, Complex64 as C, Device, Element, Error, Point, Sweep};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

mod bipolar;
mod jfet;
mod line;
mod mos1;
pub mod noise;
mod nonlinear;
mod rail;
pub mod simulation;
mod switch;
pub mod transient;

/// Numerical zero-ohm regularization and lower limit for switch models, in ohms.
pub const MIN_RESISTANCE: f64 = 1e-12;

fn finite_currents<const N: usize>(values: [C; N]) -> Result<[C; N], Error> {
    if values.iter().all(|v| v.is_finite()) {
        Ok(values)
    } else {
        Err(Error::NonFinite)
    }
}

/// One trial change to an immutable DC circuit.
#[derive(Clone, Copy, Debug)]
pub enum DcOverride<'a> {
    /// Independent voltage or current, in volts or amperes.
    Source(&'a str, f64),
    /// Effective terminal resistance in ohms, after any model corrections.
    Resistance(&'a str, f64),
}

#[derive(Default)]
struct Drive<'a> {
    // A held-storage solve uses capacitor and intrinsic diode voltages
    // and winding fluxes. Positive-time trials supply companion offsets.
    hold_storage: bool,
    sharing: std::collections::BTreeSet<&'a str>,
    slopes: BTreeMap<&'a str, Option<f64>>,
    switches: Option<&'a crate::SwitchStates>,
    // A crossing probe solves only the accepted topology, even if the
    // controls would change it. Report that fact before touching history.
    crossing: Option<&'a std::sync::atomic::AtomicBool>,
    diffusion: BTreeMap<&'a str, crate::rlgc::diffusion::Incident>,
    dispersion: BTreeMap<&'a str, crate::rlgc::dispersive::Incident>,
    waves: BTreeMap<&'a str, [f64; 2]>,
    s: C,
    ac: bool,
    bipolar: BTreeMap<&'a str, bipolar::History>,
    mos1: BTreeMap<&'a str, mos1::State>,
    jfet: BTreeMap<&'a str, [f64; 2]>,
    fet_edge: Option<rail::Edge<'a>>,
    history: BTreeMap<&'a str, C>,
    sources: BTreeMap<&'a str, C>,
    resistances: BTreeMap<&'a str, f64>,
    // DC overrides can cross the threshold without mutating the bound circuit.
    extra_branches: BTreeMap<&'a str, usize>,
}

impl Drive<'_> {
    fn right_slope(&self, name: &str) -> Result<f64, Error> {
        if let Some(edge) = &self.fet_edge
            && let Some((_, wave)) = edge.waves.iter().find(|(k, _)| *k == name)
        {
            return wave.right_slope(edge.time);
        }
        self.slopes
            .get(name)
            .copied()
            .unwrap_or(Some(0.))
            .ok_or_else(|| {
                Error::InvalidValue(format!("{name}: missing source slope for shared BE charge"))
            })
    }

    const fn internal_lines(&self) -> bool {
        !self.dispersion.is_empty() || !self.diffusion.is_empty()
    }

    fn resistance(&self, name: &str, nominal: f64) -> f64 {
        self.resistances
            .get(name)
            .copied()
            .unwrap_or(if nominal == 0. {
                MIN_RESISTANCE
            } else {
                nominal
            })
    }

    fn history(&self, name: &str) -> C {
        self.history.get(name).copied().unwrap_or_default()
    }

    fn source(&self, name: &str, dc: f64) -> C {
        self.sources
            .get(name)
            .copied()
            .unwrap_or_else(|| if self.ac { C::ZERO } else { dc.into() })
    }
}

impl<'a> Circuit<'a> {
    /// Solve the DC bias point with open capacitors and shorted inductors.
    ///
    /// # Errors
    /// Reports singular, oversized or nonfinite equations.
    pub fn op(&self) -> Result<Point<'a, f64>, Error> {
        self.op_with(&[])
    }

    /// Evaluate a DC point with simultaneous overrides of independent sources.
    /// Omitted sources keep their nominal bias values. No override persists.
    ///
    /// # Errors
    /// Reports duplicate, unknown or invalid drives and any bias solve error.
    pub fn op_with(&self, drives: &[(&str, f64)]) -> Result<Point<'a, f64>, Error> {
        self.op_at(drives.iter().map(|&(n, v)| DcOverride::Source(n, v)), None)
    }

    /// Solve a trial DC point from the last accepted switch memory. Advance
    /// that memory only by accepting the returned point.
    ///
    /// # Errors
    /// Rejects mismatched switch names, invalid drives and failed solves.
    pub fn op_with_switches(
        &self,
        drives: &[(&str, f64)],
        accepted: &crate::SwitchStates,
    ) -> Result<Point<'a, f64>, Error> {
        self.op_at(
            drives.iter().map(|&(n, v)| DcOverride::Source(n, v)),
            Some(accepted),
        )
    }

    /// Solve a trial DC point with simultaneous source and resistor changes.
    /// Pass `None` for the instance switch hints, or reuse `point.switches()`
    /// from the last accepted point. Neither input is modified.
    ///
    /// # Errors
    /// Rejects unknown, mismatched or duplicate targets, nonfinite values,
    /// nonpositive resistances, invalid switch memory and solve errors.
    pub fn op_at<'s>(
        &self,
        changes: impl IntoIterator<Item = DcOverride<'s>>,
        accepted: Option<&crate::SwitchStates>,
    ) -> Result<Point<'a, f64>, Error> {
        if let Some(states) = accepted {
            self.initial_switches.check(states)?;
        }
        let mut drive = Drive {
            switches: accepted,
            ..Drive::default()
        };
        for change in changes {
            match change {
                DcOverride::Source(name, value) => {
                    self.insert_source(&mut drive.sources, name, value.into())?;
                }
                DcOverride::Resistance(name, ohms) => {
                    let device = self
                        .devices
                        .iter()
                        .find(|d| d.name == name)
                        .ok_or_else(|| Error::Unknown(name.into()))?;
                    if !matches!(device.element, Element::Resistor(_)) {
                        return Err(Error::NotResistor(name.into()));
                    }
                    if !ohms.is_finite() || ohms <= 0. {
                        return Err(Error::InvalidValue(name.into()));
                    }
                    if drive.resistances.insert(name, ohms).is_some() {
                        return Err(Error::Duplicate(name.into()));
                    }
                }
            }
        }
        if !drive.resistances.is_empty() {
            // A changed load can require a branch for an unchanged lead.
            let mut names =
                crate::resistor_branches(&self.devices, self.nodes.len(), &drive.resistances);
            names.sort_unstable();
            for name in names {
                if !self.branches.contains_key(name) {
                    let index = self.labels.len() + drive.extra_branches.len();
                    drive.extra_branches.insert(name, index);
                }
            }
        }
        self.solve(&drive).map(Self::real)
    }

    fn resistor_branch(&self, drive: &Drive<'_>, name: &str) -> Option<usize> {
        self.branches
            .get(name)
            .or_else(|| drive.extra_branches.get(name))
            .copied()
    }

    fn excitations<'s, T: Copy + Into<C>>(
        &self,
        drives: &[(&'s str, T)],
    ) -> Result<BTreeMap<&'s str, C>, Error> {
        let mut sources = BTreeMap::new();
        for &(name, value) in drives {
            self.insert_source(&mut sources, name, value.into())?;
        }
        Ok(sources)
    }

    fn insert_source<'s>(
        &self,
        sources: &mut BTreeMap<&'s str, C>,
        name: &'s str,
        value: C,
    ) -> Result<(), Error> {
        self.check_source(name)?;
        if !value.is_finite() {
            return Err(Error::InvalidValue(name.into()));
        }
        if sources.insert(name, value).is_some() {
            return Err(Error::Duplicate(name.into()));
        }
        Ok(())
    }

    fn real(solution: Point<'a, C>) -> Point<'a, f64> {
        Point {
            origin: solution.origin,
            diffusion_past: solution
                .diffusion_past
                .into_iter()
                .map(|(key, v)| (key, v.map(|x| x.re)))
                .collect(),
            switches: solution.switches,
            lines: solution
                .lines
                .into_iter()
                .map(|(name, v)| (name, v.map(|i| i.re)))
                .collect(),
            mos1: solution
                .mos1
                .into_iter()
                .map(|(name, values)| (name, values.map(|v| v.re)))
                .collect(),
            jfet: solution
                .jfet
                .into_iter()
                .map(|(name, values)| (name, values.map(|v| v.re)))
                .collect(),
            bipolar: solution
                .bipolar
                .into_iter()
                .map(|(name, values)| (name, values.map(|v| v.re)))
                .collect(),
            voltages: solution
                .voltages
                .into_iter()
                .map(|(k, v)| (k, v.re))
                .collect(),
            currents: solution
                .currents
                .into_iter()
                .map(|(k, v)| (k, v.re))
                .collect(),
        }
    }

    fn check_source(&self, name: &str) -> Result<(), Error> {
        match self
            .devices
            .iter()
            .find(|d| d.name == name)
            .map(|d| d.element)
        {
            Some(Element::Voltage(_) | Element::Current(_)) => Ok(()),
            Some(_) => Err(Error::InvalidExcitation(name.into())),
            None => Err(Error::Unknown(name.into())),
        }
    }

    /// Sweep one independent source without changing the saved bias values.
    ///
    /// # Errors
    /// The named component must be an independent source. Each sample
    /// reports its own solve errors.
    pub fn dc<'s>(
        &'s self,
        source: &'s str,
        sweep: Sweep,
    ) -> Result<impl Iterator<Item = Result<(f64, Point<'a, f64>), Error>> + 's, Error> {
        self.check_source(source)?;
        let mut accepted = self.initial_switches.clone();
        Ok(sweep.map(move |value| {
            let point = self
                .solve(&Drive {
                    sources: BTreeMap::from([(source, C::from(value))]),
                    switches: Some(&accepted),
                    ..Drive::default()
                })
                .map(Self::real)?;
            accepted.clone_from(point.switches());
            Ok((value, point))
        }))
    }

    /// Solve at one frequency in Hz. Source phasors are peak values.
    /// Independent sources absent from the list have zero AC excitation.
    ///
    /// # Errors
    /// Reports invalid frequencies, duplicate or invalid drives, and solve errors.
    pub fn ac(&self, hz: f64, drives: &[(&str, C)]) -> Result<Point<'a, C>, Error> {
        let omega = TAU * hz;
        if !omega.is_finite() || hz < 0.0 {
            return Err(Error::InvalidValue("frequency".into()));
        }
        let sources = self.excitations(drives)?;
        self.solve(&Drive {
            s: C::new(0.0, omega),
            ac: true,
            sources,
            ..Drive::default()
        })
    }

    /// Stream frequency/solution pairs. Each item reports errors as in [`Self::ac`].
    pub fn ac_sweep<'s>(
        &'s self,
        sweep: Sweep,
        drives: &'s [(&'s str, C)],
    ) -> impl Iterator<Item = Result<(f64, Point<'a, C>), Error>> + 's {
        sweep.map(move |hz| Ok((hz, self.ac(hz, drives)?)))
    }

    // One row per free node (KCL) and one constraint per voltage-defined
    // branch. Match the sign conventions of each Biasing and Frequency load.
    fn stamp(
        &self,
        m: &mut dyn StampTarget,
        device: &Device<'a>,
        drive: &Drive<'_>,
        stamps: &nonlinear::Stamps<'_>,
        switches: &crate::SwitchStates,
    ) -> Result<(), Error> {
        use Element::{Capacitor, Cccs, Ccvs, Current, Inductor, Resistor, Vccs, Vcvs, Voltage};
        let Device {
            name,
            p,
            n,
            element,
        } = *device;
        match element {
            Element::DistributedLine(far, model) => {
                self.stamp_distributed(m, device, far, model, drive, stamps)?;
            }
            Element::Line(line) => self.stamp_line(m, device, line, 1., drive),
            Element::Mos1(..) | Element::Mos2(..) | Element::Mos3(..) => {
                stamps.mos1[name].load(m, p, n);
            }
            Element::Jfet(..) => stamps.jfet[name].load(m, p, n),
            Element::Bipolar(base, _) => {
                stamps.bipolar[name].load(
                    m,
                    [p, self.nodes[base], n, self.substrate_node(name)],
                    self.bipolar_nodes[name],
                );
            }
            Element::Custom(_) => stamps.custom[name].load(m, p, n),
            Element::Diode(model) => stamps.load_diode(m, device, model, drive),
            Element::Switch(sw) => m.transconductance(
                p,
                n,
                p,
                n,
                sw.model.resistance(switches.0[name]).recip().into(),
            ),
            Resistor(r) => {
                let ohms = drive.resistance(name, r);
                if let Some(row) = self.resistor_branch(drive, name) {
                    // Vp - Vn = R I. Stamping 1/R instead could round away
                    // a parallel load before elimination even starts.
                    m.branch(p, n, row);
                    m.add(row, row, (-ohms).into());
                } else {
                    m.transconductance(p, n, p, n, C::from(ohms.recip()));
                }
            }
            Capacitor(c) if drive.hold_storage && c > 0. => {
                let row = drive.extra_branches[name];
                m.branch(p, n, row);
                m.source(row, drive.history(name));
            }
            Capacitor(c) => {
                m.transconductance(p, n, p, n, drive.s * c);
                let history = drive.history(name);
                m.source(p, -history);
                m.source(n, history);
            }
            Current(dc) => {
                let current = drive.source(name, dc);
                m.source(p, -current);
                m.source(n, current);
            }
            Vccs(a, b, gain) => m.transconductance(p, n, self.nodes[a], self.nodes[b], gain.into()),
            Cccs(control, gain) => {
                let sensor = self.branches[control];
                m.add(p, sensor, gain.into());
                m.add(n, sensor, (-gain).into());
            }
            Voltage(dc) => {
                let branch = self.branches[name];
                m.branch(p, n, branch);
                m.source(branch, drive.source(name, dc));
            }
            Inductor(l) if drive.hold_storage && l > 0. => {
                // Preserve total flux. Mutual terms enter the same row.
                let branch = self.branches[name];
                m.add(p, branch, C::ONE);
                m.add(n, branch, -C::ONE);
                m.add(branch, branch, l.into());
                m.source(branch, drive.history(name));
            }
            Inductor(l) => {
                let branch = self.branches[name];
                m.branch(p, n, branch);
                m.add(branch, branch, -drive.s * l);
                m.source(branch, drive.history(name));
            }
            Vcvs(a, b, gain) | Element::Transformer(a, b, gain) => {
                let branch = self.branches[name];
                m.branch(p, n, branch);
                m.add(branch, self.nodes[a], (-gain).into());
                m.add(branch, self.nodes[b], gain.into());
                if matches!(element, Element::Transformer(..)) {
                    // The transpose terms return the secondary current to
                    // the primary. Power entering the two windings sums to zero.
                    m.add(self.nodes[a], branch, (-gain).into());
                    m.add(self.nodes[b], branch, gain.into());
                }
            }
            Ccvs(control, gain) => {
                let branch = self.branches[name];
                m.branch(p, n, branch);
                m.add(branch, self.branches[control], (-gain).into());
            }
        }
        Ok(())
    }

    fn solve(&self, drive: &Drive<'_>) -> Result<Point<'a, C>, Error> {
        self.solve_with_state(
            drive,
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
        )
    }

    fn check_topology(&self, drive: &Drive<'_>) -> Result<(), Error> {
        if let Some(binding) = &self.dispersion {
            binding.validate(drive.ac, drive.s.re, drive.internal_lines())?;
        }
        if (drive.s.re > 0.
            || self
                .dispersion
                .as_ref()
                .is_some_and(|b| b.elapsed.is_some()))
            && self.line_inputs.is_empty()
            && drive.waves.is_empty()
            && self.devices.iter().any(|d| d.element.wave_line().is_some())
        {
            return Err(Error::InvalidValue(
                "missing transmission line history".into(),
            ));
        }
        // A zero-bias linear circuit has an all-zero steady solution even
        // when it is not unique (e.g. AC voltage drive across a winding).
        // Keep the DC check for biased sources: a capacitor carrying DC
        // current or an inductor under DC voltage would drift indefinitely.
        let linear_ac = drive.ac
            && drive.s.im != 0.
            && self.dc_issue.is_some()
            && self.devices.iter().all(|d| match d.element {
                Element::Current(dc) | Element::Voltage(dc) => dc == 0.,
                Element::Custom(_)
                | Element::Diode(_)
                | Element::Switch(_)
                | Element::Bipolar(..)
                | Element::Jfet(..)
                | Element::Mos1(..)
                | Element::Mos2(..)
                | Element::Mos3(..) => false,
                _ => true,
            });
        let issue = if drive.hold_storage
            || linear_ac
            || drive.s.re > 0.0
            || drive.bipolar.values().any(|h| h.hold[3].is_some())
        {
            self.dynamic_issue
        } else {
            self.dc_issue
        };
        if let Some(name) = issue {
            return Err(Error::Singular(name.into()));
        }
        Ok(())
    }

    fn solve_with_state(
        &self,
        drive: &Drive<'_>,
        states: &mut BTreeMap<&'a str, bipolar::State>,
        storage: &mut BTreeMap<&'a str, mos1::State>,
        gates: &mut BTreeMap<&'a str, jfet::State>,
    ) -> Result<Point<'a, C>, Error> {
        use Element::{Capacitor, Cccs, Ccvs, Current, Inductor, Resistor, Vccs, Vcvs, Voltage};
        self.check_topology(drive)?;
        let (x, stamps) = self.iterate(drive)?;
        let mut bipolar = BTreeMap::new();
        let mut mos1 = BTreeMap::new();
        let mut jfet = BTreeMap::new();
        let voltages = self.nodes.iter().map(|(&name, &i)| (name, x[i])).collect();
        let mut lines = BTreeMap::new();
        let mut currents = BTreeMap::new();
        for &Device {
            name,
            p,
            n,
            element,
        } in &self.devices
        {
            let current = match element {
                Element::Line(_) | Element::DistributedLine(..) => {
                    let i = self.branches[name];
                    lines.insert(name, [x[i], x[i + 1]]);
                    x[i]
                }
                Element::Mos1(..) | Element::Mos2(..) | Element::Mos3(..) => {
                    let stamp = &stamps.mos1[name];
                    if !drive.ac && (drive.s.re > 0. || drive.mos1.contains_key(name)) {
                        let model = element
                            .mos_model()
                            .ok_or_else(|| Error::Unknown(name.into()))?;
                        let state = stamp.state(model, &x, drive.s.re, drive.mos1.get(name))?;
                        storage.insert(name, state);
                    }
                    let values = finite_currents(stamp.currents(&x))?;
                    mos1.insert(name, values);
                    values[0]
                }
                Element::Jfet(_, model) => {
                    let stamp = &stamps.jfet[name];
                    if let Some(&offsets) = drive.jfet.get(name) {
                        gates.insert(name, stamp.state(&model, &x, drive.s.re, offsets)?);
                    }
                    let values = finite_currents(stamp.currents(&x))?;
                    jfet.insert(name, values);
                    values[0]
                }
                Element::Bipolar(base, _) => {
                    let [c, b, e] = self.bipolar_nodes[name];
                    let stamp = &stamps.bipolar[name];
                    if drive.bipolar.contains_key(name) {
                        states.insert(name, stamp.state);
                    }
                    let values = finite_currents(stamp.currents([
                        x[b] - x[e],
                        x[b] - x[c],
                        x[self.nodes[base]] - x[c],
                        x[self.substrate_node(name)] - x[c],
                    ]))?;
                    bipolar.insert(name, values);
                    values[0]
                }
                Element::Diode(_) | Capacitor(_) if drive.extra_branches.contains_key(name) => {
                    x[drive.extra_branches[name]]
                }
                Element::Custom(_) => stamps.custom[name].current(x[p] - x[n]),
                Element::Diode(_) => stamps.diodes[name].solved_current(&x, x[p] - x[n]),
                Element::Switch(sw) => (x[p] - x[n]) / sw.model.resistance(stamps.switches.0[name]),
                Resistor(r) => self
                    .resistor_branch(drive, name)
                    .map_or_else(|| (x[p] - x[n]) / drive.resistance(name, r), |row| x[row]),
                Capacitor(c) => drive.s * c * (x[p] - x[n]) + drive.history(name),
                Current(dc) => drive.source(name, dc),
                Vccs(a, b, gain) => (x[self.nodes[a]] - x[self.nodes[b]]) * gain,
                Cccs(control, gain) => x[self.branches[control]] * gain,
                Voltage(_) | Inductor(_) | Vcvs(..) | Ccvs(..) | Element::Transformer(..) => {
                    x[self.branches[name]]
                }
            };
            if !current.is_finite() {
                return Err(Error::NonFinite);
            }
            currents.insert(name, current);
        }
        self.verify_line_point(
            drive,
            Point {
                origin: None,
                diffusion_past: self.storage_currents(drive, &x, &mut currents, &stamps)?,
                switches: stamps.switches,
                lines,
                voltages,
                currents,
                bipolar,
                mos1,
                jfet,
            },
        )
    }

    fn verify_line_point(
        &self,
        drive: &Drive<'_>,
        mut point: Point<'a, C>,
    ) -> Result<Point<'a, C>, Error> {
        if let Some(binding) = &self.dispersion {
            point.origin = binding.origin(drive.ac || drive.internal_lines(), drive.s.re);
            for edge in &binding.edges {
                edge.check(&point)?;
            }
        }
        Ok(point)
    }
}
