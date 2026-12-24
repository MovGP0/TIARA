//! DC operating points for two-terminal PWL current laws. Each linear
//! segment is a conductance in parallel with a fixed current. Iterate on
//! the active segments and accept only a solution within all measured ranges.
use super::{Error, GROUND, Part, TRIES, Table, read_cards};
use crate::spice_netlist::Netlist;
use tiara_format_spice_library::body::CurrentTable;

struct Branch {
    name: String,
    from: String,
    to: String,
    law: CurrentTable,
    segment: usize,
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
        let law = CurrentTable::parse(from, to, &expression).map_err(|_| unsupported())?;
        let mut branch = Self {
            name: name.into(),
            from: from.into(),
            to: to.into(),
            law,
            segment: 0,
        };
        branch.segment = branch.interval(0.);
        Ok(branch)
    }

    fn interval(&self, voltage: f64) -> usize {
        let points = &self.law.points;
        points
            .partition_point(|p| p.0 < voltage)
            .clamp(1, points.len() - 1)
            - 1
    }

    fn stamp(&self, parts: &mut Vec<Part>) -> Result<(), Error> {
        let (x, y) = self.law.points[self.segment];
        let (next_x, next_y) = self.law.points[self.segment + 1];
        let slope = (next_y - y) / (next_x - x);
        let offset = (-slope).mul_add(x, y);
        if !slope.is_finite() || !offset.is_finite() {
            return Err(Error::Unreadable(format!("{} PWL segment", self.name)));
        }
        let (a, b) = if self.law.reversed {
            (&self.to, &self.from)
        } else {
            (&self.from, &self.to)
        };
        parts.push(Part::Vccs {
            from: self.from.clone(),
            to: self.to.clone(),
            sense_from: a.clone(),
            sense_to: b.clone(),
            gain: slope,
        });
        parts.push(Part::Current {
            from: self.from.clone(),
            to: self.to.clone(),
            amps: offset,
        });
        Ok(())
    }

    fn voltage(&self, table: &Table) -> Result<f64, Error> {
        let node = |name: &str| {
            if name == GROUND {
                return Ok(0.);
            }
            table
                .column(&format!("V({name})"))
                .and_then(|v| v.first().copied())
                .ok_or(Error::DoesNotSettle)
        };
        let v = node(&self.from)? - node(&self.to)?;
        if !v.is_finite() {
            return Err(Error::DoesNotSettle);
        }
        Ok(if self.law.reversed { -v } else { v })
    }

    fn contains(&self, voltage: f64) -> bool {
        let low = self.law.points[self.segment].0;
        let high = self.law.points[self.segment + 1].0;
        let tolerance = 16. * f64::EPSILON * voltage.abs().max(1.);
        voltage >= low - tolerance && voltage <= high + tolerance
    }
}

pub(super) fn operating_point(netlist: &Netlist, instruments: Vec<Part>) -> Result<Table, Error> {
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
    let circuit = read_cards(&cards)?;
    if !circuit.nodesets.is_empty() {
        return Err(Error::Beyond("PWL bias with nodesets".into()));
    }
    let mut parts = circuit.parts;
    parts.extend(instruments);
    let fixed = parts.len();
    for _ in 0..TRIES {
        parts.truncate(fixed);
        for b in &branches {
            b.stamp(&mut parts)?;
        }
        // Exact inductor branch equations avoid subtracting potentials
        // across a 1 nΩ package when measuring microampere clamp currents.
        let table = crate::linear::bias_with_ideal_coils(&parts)
            .ok_or_else(|| Error::Beyond("PWL bias with nonlinear devices".into()))??;
        let mut changed = false;
        let mut outside = None;
        for branch in &mut branches {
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
                return Err(Error::Unreadable(reason));
            }
            return Ok(table);
        }
    }
    Err(Error::DoesNotSettle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dc_solver::operating_point as solve;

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
