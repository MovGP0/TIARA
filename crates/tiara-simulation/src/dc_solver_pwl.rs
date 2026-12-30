//! DC and transient solutions for piecewise linear currents and voltage
//! products. Keep companion sources fixed while resolving all branches.
use super::{Circuit, Error, GROUND, Part, TRIES, Table, read_bound_cards};
use crate::spice_netlist::Netlist;
use tiara_format_spice_library::body::CurrentTable;

#[path = "dc_solver_product.rs"]
mod product;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Branch {
    Clamp(Clamp),
    Product(product::Product),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Clamp {
    name: String,
    from: String,
    to: String,
    law: std::sync::Arc<CurrentTable>,
    segment: usize,
    weight: f64,
}

pub(super) fn behavioral(line: &str) -> bool {
    line.trim_start().starts_with(['B', 'b'])
}

impl Branch {
    fn parse(line: &str) -> Result<Self, Error> {
        let mut words = line.split_whitespace();
        let name = words.next().unwrap_or_default();
        let unsupported = || Error::Beyond(name.into());
        let from = words.next().ok_or_else(unsupported)?;
        let to = words.next().ok_or_else(unsupported)?;
        let expression = words.collect::<Vec<_>>().join(" ");
        if expression.starts_with("V=") {
            return product::Product::parse(name, from, to, &expression).map(Self::Product);
        }
        let law = CurrentTable::parse(from, to, &expression).map_err(|_| unsupported())?;
        let mut branch = Clamp {
            name: name.into(),
            from: from.into(),
            to: to.into(),
            law: std::sync::Arc::new(law),
            segment: 0,
            weight: 1.0,
        };
        branch.segment = branch.interval(0.);
        Ok(Self::Clamp(branch))
    }

    pub(super) fn nodes(&self) -> [&str; 2] {
        match self {
            Self::Clamp(clamp) => [&clamp.from, &clamp.to],
            Self::Product(product) => product.nodes(),
        }
    }
}

impl Clamp {
    fn interval(&self, voltage: f64) -> usize {
        let points = &self.law.points;
        points
            .partition_point(|p| p.0 < voltage)
            .clamp(1, points.len() - 1)
            - 1
    }

    fn slope(&self, index: usize) -> Result<f64, Error> {
        let (x, y) = self.law.points[index];
        let (next_x, next_y) = self.law.points[index + 1];
        let slope = (next_y - y) / (next_x - x);
        if !slope.is_finite() {
            return Err(Error::Unreadable(format!("{} PWL segment", self.name)));
        }
        Ok(slope)
    }

    fn conductance(&self, slope: f64) -> Part {
        let (a, b) = if self.law.reversed {
            (&self.to, &self.from)
        } else {
            (&self.from, &self.to)
        };
        Part::Vccs {
            from: self.from.clone(),
            to: self.to.clone(),
            sense_from: a.clone(),
            sense_to: b.clone(),
            gain: slope * self.weight,
        }
    }

    fn stamp(&self, parts: &mut Vec<Part>) -> Result<(), Error> {
        let (x, y) = self.law.points[self.segment];
        let slope = self.slope(self.segment)?;
        let offset = (-slope).mul_add(x, y);
        if !offset.is_finite() {
            return Err(Error::Unreadable(format!("{} PWL segment", self.name)));
        }
        parts.push(self.conductance(slope));
        parts.push(Part::Current {
            from: self.from.clone(),
            to: self.to.clone(),
            amps: offset * self.weight,
        });
        Ok(())
    }

    fn differential(table: &Table, from: &str, to: &str) -> Result<f64, Error> {
        let node = |name: &str| {
            if name == GROUND {
                return Ok(0.);
            }
            table
                .column(&format!("V({name})"))
                .and_then(|v| v.first().copied())
                .ok_or(Error::DoesNotSettle)
        };
        let v = node(from)? - node(to)?;
        if !v.is_finite() {
            return Err(Error::DoesNotSettle);
        }
        Ok(v)
    }

    fn voltage(&self, table: &Table) -> Result<f64, Error> {
        let v = Self::differential(table, &self.from, &self.to)?;
        Ok(if self.law.reversed { -v } else { v })
    }

    // The control voltages are solved together with the rest of the circuit.
    // Keep an invalid trial local until upstream ramp segments have settled.
    fn controls(&self, table: &Table) -> Result<[f64; 2], Error> {
        let mut values = [1.; 2];
        for (value, factor) in values.iter_mut().zip(&self.law.factors) {
            let v = Self::differential(table, &factor.positive, &factor.negative)?;
            if v < -tolerance(v) || v > 1. + tolerance(v) {
                return Err(Error::PwlDomain(format!(
                    "{}: drive voltage across {} and {} is {v} V. Expected 0 to 1 V.",
                    self.name, factor.positive, factor.negative
                )));
            }
            let v = v.clamp(0., 1.);
            *value = if factor.complement { 1. - v } else { v };
        }
        Ok(values)
    }

    fn update_weight(&mut self, table: &Table) -> Result<bool, Error> {
        let [a, b] = self.controls(table)?;
        let weight = a * b;
        if (weight - self.weight).abs() <= tolerance(weight)
            && (weight == 0.) == (self.weight == 0.)
        {
            return Ok(false);
        }
        self.weight = weight;
        Ok(true)
    }

    // d(w1*w2*I)/d(control) is the table current at bias times the
    // other factor, with a sign change for complemented controls.
    fn linearize(&self, table: &Table, parts: &mut Vec<Part>) -> Result<(), Error> {
        if self.weight != 0. {
            parts.push(self.incremental(table)?);
        }
        let factors = self.controls(table)?;
        for (index, control) in self.law.factors.iter().enumerate() {
            let other = factors[1 - index];
            if other == 0. {
                continue;
            }
            let v = self.voltage(table)?;
            let segment = self.interval(v);
            let (x, y) = self.law.points[segment];
            if v < x - tolerance(v) || v > self.law.points[segment + 1].0 + tolerance(v) {
                return Err(Error::PwlDomain(format!(
                    "{}: AC control needs a measured bias current.",
                    self.name
                )));
            }
            let current = self.slope(segment)?.mul_add(v - x, y);
            if !current.is_finite() {
                return Err(Error::DoesNotSettle);
            }
            parts.push(Part::Vccs {
                from: self.from.clone(),
                to: self.to.clone(),
                sense_from: control.positive.clone(),
                sense_to: control.negative.clone(),
                gain: if control.complement { -other } else { other } * current,
            });
        }
        Ok(())
    }

    // A sinusoidal perturbation samples both sides of the bias. Only
    // collinear interior knots have an unambiguous two-sided derivative.
    fn incremental(&self, table: &Table) -> Result<Part, Error> {
        let voltage = self.voltage(table)?;
        let slope = self.slope(self.segment)?;
        for index in [self.segment, self.segment + 1] {
            let at = self.law.points[index].0;
            if (voltage - at).abs() > tolerance(voltage) {
                continue;
            }
            if index == 0 || index + 1 == self.law.points.len() {
                return Err(Error::PwlDomain(format!(
                    "{}: DC bias {at} V is at a PWL endpoint. AC needs measurements on both sides.",
                    self.name
                )));
            }
            let left = self.slope(index - 1)?;
            let right = self.slope(index)?;
            let scale = left.abs().max(right.abs());
            if (left - right).abs() > 32. * f64::EPSILON * scale {
                return Err(Error::PwlDomain(format!(
                    "{}: ambiguous AC slope at the {at} V PWL breakpoint. Change the DC bias.",
                    self.name
                )));
            }
        }
        Ok(self.conductance(slope))
    }

    fn contains(&self, voltage: f64) -> bool {
        let low = self.law.points[self.segment].0;
        let high = self.law.points[self.segment + 1].0;
        let tolerance = tolerance(voltage);
        voltage >= low - tolerance && voltage <= high + tolerance
    }
}

fn tolerance(voltage: f64) -> f64 {
    16. * f64::EPSILON * voltage.abs().max(1.)
}

struct Bias {
    table: Table,
    parts: Vec<Part>,
    branches: Vec<Branch>,
}

pub(super) fn operating_point(netlist: &Netlist, instruments: Vec<Part>) -> Result<Table, Error> {
    Ok(bias(netlist, instruments)?.table)
}

pub(super) fn small_signal(netlist: &Netlist) -> Result<Vec<Part>, Error> {
    let Bias {
        table,
        mut parts,
        branches,
    } = bias(netlist, Vec::new())?;
    for branch in branches {
        // The intercept is a DC offset, not another AC drive.
        match branch {
            Branch::Clamp(clamp) => clamp.linearize(&table, &mut parts)?,
            Branch::Product(product) => return Err(product.unsupported_ac()),
        }
    }
    Ok(parts)
}

fn bias(netlist: &Netlist, instruments: Vec<Part>) -> Result<Bias, Error> {
    let circuit = read(netlist)?;
    let mut parts = circuit.parts;
    parts.extend(instruments);
    resolve(parts, circuit.clamps, false)
}

pub(super) fn read(netlist: &Netlist) -> Result<Circuit, Error> {
    if !netlist.lines.iter().any(|line| behavioral(line)) {
        return Circuit::read(netlist);
    }
    if let Some(reason) = netlist.wanting.first() {
        return Err(Error::Beyond(reason.clone()));
    }
    let mut branches = Vec::new();
    let mut cards = Vec::new();
    for line in &netlist.lines {
        if behavioral(line) {
            branches.push(Branch::parse(line)?);
        } else {
            cards.push(line.clone());
        }
    }
    let mut circuit = read_bound_cards(&cards, netlist.programs.as_deref())?;
    if !circuit.nodesets.is_empty() {
        return Err(Error::Beyond("PWL bias with nodesets".into()));
    }
    if circuit.has_models() && branches.iter().any(|b| matches!(b, Branch::Product(_))) {
        return Err(Error::Beyond("multiplier with bound models".into()));
    }
    circuit.clamps = branches;
    Ok(circuit)
}

// Integrator companions are fixed for the duration of a segment search.
// Only accepted solutions update history, including on adaptive retries.
pub(super) fn transient(
    circuit: &Circuit,
    parts: Vec<Part>,
    segments: &mut Vec<usize>,
    at: f64,
) -> Result<Table, Error> {
    if circuit.clamps.is_empty() {
        if circuit.pivoting != tiara_spice::Pivoting::default() {
            return crate::linear::configured_bias(&parts, false, circuit.pivoting);
        }
        return super::solve(&parts);
    }
    continue_from(circuit, parts, segments, false).map_err(|why| match why {
        Error::PwlDomain(reason) => Error::PwlDomain(format!("{reason} at t={at:e} s")),
        other => other,
    })
}

pub(super) fn initial(
    circuit: &Circuit,
    parts: &[Part],
    segments: &mut Vec<usize>,
) -> Result<Table, Error> {
    if circuit.clamps.is_empty() {
        if circuit.pivoting != tiara_spice::Pivoting::default() {
            return crate::linear::configured_bias(parts, true, circuit.pivoting);
        }
        return super::solve_with_nodesets(parts, &circuit.nodesets, true);
    }
    continue_from(circuit, parts.to_vec(), segments, true)
}

// Segment indices travel with the rest of the accepted storage history.
// Adaptive trials and interactive retries work on their own history copies.
fn continue_from(
    circuit: &Circuit,
    parts: Vec<Part>,
    segments: &mut Vec<usize>,
    measure_coils: bool,
) -> Result<Table, Error> {
    let mut branches = circuit.clamps.clone();
    for (branch, &index) in branches.iter_mut().zip(segments.iter()) {
        if let Branch::Clamp(clamp) = branch {
            clamp.segment = index;
        }
    }
    let solved = resolve(parts, branches, measure_coils)?;
    segments.clear();
    segments.extend(solved.branches.iter().map(|branch| match branch {
        Branch::Clamp(clamp) => clamp.segment,
        Branch::Product(_) => 0,
    }));
    Ok(solved.table)
}

fn resolve(
    mut parts: Vec<Part>,
    mut branches: Vec<Branch>,
    measure_coils: bool,
) -> Result<Bias, Error> {
    let fixed = parts.len();
    let models = branches
        .iter()
        .filter(|b| matches!(b, Branch::Product(_)))
        .count();
    for _ in 0..TRIES {
        parts.truncate(fixed);
        for b in &branches {
            match b {
                Branch::Clamp(clamp) => clamp.stamp(&mut parts)?,
                Branch::Product(product) => parts.push(product.source()),
            }
        }
        // Exact inductor branch equations avoid subtracting potentials
        // across a 1 nΩ package when measuring microampere clamp currents.
        let mut table = crate::linear::bias_with_ideal_coils(&parts, measure_coils)
            .ok_or_else(|| Error::Beyond("PWL bias with nonlinear devices".into()))??;
        let mut changed = false;
        let mut outside = None;
        for item in &mut branches {
            let branch = match item {
                Branch::Product(product) => {
                    changed |= product.correct(&table)?;
                    continue;
                }
                Branch::Clamp(branch) => branch,
            };
            if !branch.law.factors.is_empty() {
                match branch.update_weight(&table) {
                    Ok(updated) => changed |= updated,
                    Err(Error::PwlDomain(reason)) => {
                        outside = Some(reason);
                        continue;
                    }
                    Err(error) => return Err(error),
                }
                if branch.weight == 0. {
                    continue;
                }
            }
            let v = branch.voltage(&table)?;
            if !branch.contains(v) {
                let next = branch.interval(v);
                if next == branch.segment {
                    outside = Some(format!(
                        "{} at {v} V outside measured PWL range",
                        branch.name
                    ));
                } else {
                    branch.segment = next;
                    changed = true;
                }
            }
        }
        if !changed {
            if let Some(reason) = outside {
                return Err(Error::PwlDomain(reason));
            }
            parts.truncate(fixed);
            if models > 0 {
                product::remove_internal_currents(&mut table, models)?;
            }
            return Ok(Bias {
                table,
                parts,
                branches,
            });
        }
    }
    Err(Error::DoesNotSettle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dc_solver::operating_point as solve;

    fn driver(data: &str, enable: &str) -> Netlist {
        Netlist {
            lines: vec![
                format!("Vdata d lo {data}"),
                format!("Ven en lo {enable}"),
                "Vlo lo 0 DC 0.25 AC 0".into(),
                "Vpower hi lo DC 3 AC 0".into(),
                "Bup out hi I=(1-v(en,lo))*v(d,lo)*pwl(v(hi,out),-1,0.02,4,-0.08)".into(),
                "Bdn out lo I=(1-v(en,lo))*(1-v(d,lo))*pwl(v(out,lo),-1,-0.02,4,0.08)".into(),
                "Rload out lo 50".into(),
            ],
            ..Netlist::default()
        }
    }

    #[test]
    fn weighted_tables_follow_the_reference_and_linearize_both_controls() -> Result<(), Error> {
        // Two 50 ohm channels at fractional drive d and common weight w
        // into a 50 ohm load give Vout - Vlo = 3*d*w/(1+w).
        for (drive, enable, derivative) in [
            ("DC 0.25 AC 1", "DC 0.5 AC 0", 1.),
            ("DC 0.25 AC 0", "DC 0.5 AC 1", -0.75 / 2.25),
        ] {
            let net = driver(drive, enable);
            let dc = solve(&net)?;
            assert!((dc.column("V(out)").ok_or(Error::DoesNotSettle)?[0] - 0.5).abs() < 1e-12);
            let ac = crate::ac_solver::ac_nodal(&net, 1000.).map_err(|_| Error::DoesNotSettle)?;
            let magnitude = ac.column("V(out)").ok_or(Error::DoesNotSettle)?[0];
            let phase = ac.column("P(out)").ok_or(Error::DoesNotSettle)?[0];
            assert!(
                magnitude
                    .mul_add(phase.to_radians().cos(), -derivative)
                    .abs()
                    < 1e-12
            );
        }
        for invalid in [driver("1.2", "0"), driver("1", "-0.1")] {
            assert!(
                matches!(solve(&invalid),Err(Error::PwlDomain(message)) if message.contains("drive voltage"))
            );
        }
        Ok(())
    }

    #[test]
    fn disabled_weighted_channels_do_not_load_the_bus() -> Result<(), Error> {
        let mut bus = driver("1", "1");
        bus.lines.push("Itest lo out 0.01".into());
        let point = solve(&bus)?;
        assert!((point.column("V(out)").ok_or(Error::DoesNotSettle)?[0] - 0.75).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn solve_active_segment_with_series_resistance_and_reverse_high_rail() -> Result<(), Error> {
        let mut netlist = Netlist {
            lines: [
                "V1 drive 0 4",
                "V2 high 0 3",
                "R1 drive die 100",
                "B1 die high I=pwl(v(high,die),-1,0.01,0,0,2,0)",
                "B2 die 0 I=pwl(v(die,0),-1,-1,0,0,5,0)",
            ]
            .map(str::to_owned)
            .to_vec(),
            ..Netlist::default()
        };
        let result = solve(&netlist)?;
        // (4 - die)/100 = (die - 3)/100
        assert!((result.column("V(die)").ok_or(Error::DoesNotSettle)?[0] - 3.5).abs() < 1e-12);
        assert!((result.column("I(V2)").ok_or(Error::DoesNotSettle)?[0] - 0.005).abs() < 1e-12);
        netlist.lines[0] = "V1 drive 0 10".into();
        assert!(solve(&netlist).is_err_and(|e| e.to_string().contains("outside measured")));
        netlist.lines[3] = "B1 die high I=sin(time)".into();
        assert_eq!(solve(&netlist), Err(Error::Beyond("B1".into())));
        Ok(())
    }
}
