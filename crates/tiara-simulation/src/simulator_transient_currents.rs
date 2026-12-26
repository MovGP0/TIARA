//! Recover the physical branch currents after removing dependent capacitor
//! constraints from the instantaneous voltage solve.

use super::{BTreeMap, Capacitors, Error, InitialCurrent, Netlist, VoltagePreset, unsupported};
use crate::dc_solver::{self, Part, initial_voltage::VoltageForest};

#[cfg(test)]
#[path = "simulator_transient_currents_tests.rs"]
mod tests;

struct Branch {
    column: String,
    from: String,
    to: String,
    weight: f64,
}

pub(super) struct Network {
    capacitors: Vec<Branch>,
    supplies: Vec<VoltagePreset>,
}

impl Network {
    pub(super) fn new(
        deck: &Netlist,
        capacitors: &Capacitors<'_>,
        supplies: &[VoltagePreset],
    ) -> Result<Self, Error> {
        for line in &deck.lines {
            if let Some(name) = line.split_whitespace().next()
                && name.starts_with(['V', 'v'])
                && crate::independent_source::read(line)
                    .is_ok_and(|source| source.waveform.is_some())
            {
                return Err(unsupported(
                    name,
                    "a time-varying source in the initial current solve",
                ));
            }
        }
        // A common scale cancels from C dV/dt. Keep the largest conductance
        // at unity, even for networks made entirely of femtofarad parts.
        let scale = capacitors
            .values()
            .flatten()
            .map(|cap| cap.farads)
            .fold(0.0, f64::max);
        let mut branches = Vec::new();
        for ([a, b], group) in capacitors {
            for cap in group {
                let (from, to) = if cap.polarity < 0.0 { (b, a) } else { (a, b) };
                let weight = cap.farads / scale;
                if !weight.recip().is_finite() {
                    return Err(unsupported(
                        cap.name,
                        "an unrepresentable capacitance ratio",
                    ));
                }
                branches.push(Branch {
                    column: format!("I({})", cap.name.to_ascii_uppercase()),
                    from: from.clone(),
                    to: to.clone(),
                    weight,
                });
            }
        }
        Ok(Self {
            capacitors: branches,
            supplies: supplies.to_vec(),
        })
    }

    pub(super) fn recover(
        &self,
        currents: &BTreeMap<String, InitialCurrent>,
        fixed: &mut BTreeMap<String, f64>,
    ) -> Result<(), Error> {
        let mut parts = Vec::new();
        let mut forest = VoltageForest::default();
        let failure = |why: dc_solver::Error| {
            Error::Refused(format!(
                "Could not recover time-zero capacitor currents: {why}"
            ))
        };
        // The temporary sources carried exactly the net current entering
        // each node. Inject those totals into a conductance graph weighted by
        // capacitance. Its node potentials are scaled voltage derivatives.
        for Branch {
            column,
            from,
            to,
            weight,
        } in &self.capacitors
        {
            forest.add(from, to, 0.0, column).map_err(failure)?;
            parts.push(Part::Resistor {
                from: from.clone(),
                to: to.clone(),
                ohms: weight.recip(),
            });
            if let Some(current) = currents.get(column) {
                let total = fixed.get(&current.column).ok_or_else(|| {
                    Error::Unreadable(format!("{column}: missing startup constraint current."))
                })?;
                parts.push(Part::Current {
                    from: to.clone(),
                    to: from.clone(),
                    amps: total * current.fraction,
                });
            }
        }
        for supply in &self.supplies {
            forest
                .add(&supply.from, &supply.to, 0.0, &supply.name)
                .map_err(failure)?;
            parts.push(Part::Voltage {
                from: supply.from.clone(),
                to: supply.to.clone(),
                volts: 0.0,
            });
        }
        // Only differences matter. Anchor each floating component once.
        for node in self
            .capacitors
            .iter()
            .map(|branch| &branch.from)
            .chain(self.supplies.iter().map(|source| &source.from))
        {
            if forest.add(node, "0", 0.0, node).map_err(failure)? {
                parts.push(Part::Voltage {
                    from: node.clone(),
                    to: "0".into(),
                    volts: 0.0,
                });
            }
        }
        let constraints = parts
            .iter()
            .filter(|part| matches!(part, Part::Voltage { .. }))
            .count();
        if dc_solver::nodes_of(&parts).len() + constraints > 1024 {
            return Err(Error::Refused(
                "Time-zero capacitor network exceeds 1024 equations.".into(),
            ));
        }
        let solved = dc_solver::solve(&parts).map_err(failure)?;
        let read = |key: &str| {
            solved
                .column(key)
                .and_then(|values| values.first().copied())
                .filter(|value| value.is_finite())
                .ok_or_else(|| {
                    Error::Unreadable(format!("Missing or invalid startup value for {key}."))
                })
        };
        let slope = |node: &str| {
            if node == "0" {
                Ok(0.0)
            } else {
                read(&format!("V({node})"))
            }
        };
        for branch in &self.capacitors {
            let amps = branch.weight * (slope(&branch.from)? - slope(&branch.to)?);
            fixed.insert(branch.column.clone(), amps);
        }
        for (index, supply) in self.supplies.iter().enumerate() {
            let key = format!("I({})", supply.name.to_ascii_uppercase());
            if let Some(current) = fixed.get_mut(&key) {
                *current += read(&format!("I(V{})", index + 1))?;
            }
        }
        Ok(())
    }
}
