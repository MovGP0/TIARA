//! DC transfer analysis for a compiled, immutable editor snapshot.
use super::{Diagnostic, Program};
use crate::temperature::SWEPT;
use crate::{
    analysis_request::{DcTransferSettings, TemperatureSettings},
    dc_solver::{self, Part},
    dc_sweep::{self, CommandRequest, SourceGrid},
    simulator::Table,
};
use spicesharp::DcOverride;
use std::ops::Range;

/// The sweep dialog is needed only if no DC directive was authored.
#[derive(Debug)]
pub enum DcTransfer {
    ChooseSources(Vec<String>),
    Results(Table),
}

/// Temperature Analysis uses its own settings and always plots Celsius.
#[derive(Debug)]
pub enum TemperatureRun {
    Settings,
    Results(Table),
}

impl Program {
    fn sweep_targets(&self) -> Vec<String> {
        // Keep a source as the default even if a resistor appears first.
        let names = self.elements.iter().map(|e| &e.reference.text);
        names
            .clone()
            .filter(|s| s.starts_with(['V', 'v', 'I', 'i']))
            .chain(names.filter(|s| s.starts_with(['R', 'r'])))
            .cloned()
            .collect()
    }

    fn changes<'s>(
        &'s self,
        inputs: [Option<(&'s str, f64)>; 2],
        changes: &mut Vec<DcOverride<'s>>,
    ) -> Result<f64, String> {
        changes.clear();
        let inputs = inputs.into_iter().flatten();
        let ambient = inputs
            .clone()
            .find_map(|(name, value)| (name == SWEPT).then_some(value));
        if ambient.is_some_and(|t| !t.is_finite() || t <= -273.15) {
            return Err("Ambient temperature must be above absolute zero.".into());
        }
        let sweeping = ambient.is_some();
        let ambient = ambient.unwrap_or_else(|| self.analyses.temperatures.ambient());
        let mut override_r = None;
        for (name, value) in inputs {
            if name == SWEPT {
                continue;
            }
            if let Some(resistor) = self.passive_values.get(name) {
                let ohms = resistor
                    .dc_value(Some(value), ambient)
                    .map_err(|why| format!("{name}={value}: {why}."))?
                    .ok_or_else(|| format!("{name} is not a resistor."))?;
                changes.push(DcOverride::Resistance(name, ohms));
                override_r = Some(name);
            } else {
                changes.push(DcOverride::Source(name, value));
            }
        }
        if sweeping {
            for (name, device) in &self.passive_values {
                if Some(name.as_str()) != override_r
                    && let Some(ohms) = device
                        .dc_value(None, ambient)
                        .map_err(|why| format!("{name}: {why}."))?
                {
                    changes.push(DcOverride::Resistance(name, ohms));
                }
            }
        }
        Ok(ambient)
    }

    fn dc_location(&self) -> Range<usize> {
        self.analyses
            .locations
            .iter()
            .find(|l| l.keyword.eq_ignore_ascii_case(".dc"))
            .map_or(0..0, |l| l.bytes.clone())
    }

    /// Run the authored ambient sweep, or use a count-based dialog grid.
    ///
    /// # Errors
    /// Rejects conflicting directives, invalid ranges or failed samples.
    pub fn temperature(
        self,
        settings: Option<&TemperatureSettings>,
    ) -> Result<TemperatureRun, Diagnostic> {
        let problem = |message: String| Diagnostic {
            bytes: self.dc_location(),
            message,
        };
        if let Some(dc) = &self.analyses.requests.dc {
            if !matches!(dc.main.target, super::Target::Temperature) {
                return Err(problem("Temperature Analysis requires TEMP as the main .DC input. Use DC Transfer Characteristic for this directive.".into()));
            }
            if settings.is_some() {
                return Err(problem(
                    "Edit the existing .DC TEMP directive to change its sweep.".into(),
                ));
            }
            return self.dc_transfer(None).map(|result| match result {
                DcTransfer::Results(table) => TemperatureRun::Results(table),
                DcTransfer::ChooseSources(_) => TemperatureRun::Settings,
            });
        }
        let Some(fields) = settings else {
            return Ok(TemperatureRun::Settings);
        };
        let grid = SourceGrid {
            main: dc_sweep::SourceAxis {
                name: SWEPT.into(),
                values: fields.samples().map_err(problem)?,
            },
            nested: None,
        };
        self.transfer_grid(&grid, 0..0).map(TemperatureRun::Results)
    }

    /// Run a local DC command or configure a sweep for a draft without one.
    ///
    /// # Errors
    /// Invalid targets, conflicting settings and failed points prevent publication.
    pub fn dc_transfer(
        mut self,
        settings: Option<&DcTransferSettings>,
    ) -> Result<DcTransfer, Diagnostic> {
        let location = self.dc_location();
        let problem = |message: String| Diagnostic {
            bytes: location.clone(),
            message,
        };
        let mut sources = self.sweep_targets();
        if !sources.is_empty() {
            sources.push(SWEPT.into());
        }
        if sources.is_empty() {
            return Err(problem(
                "DC Transfer Characteristic requires an independent source or resistor.".into(),
            ));
        }
        let mut grid = match (self.analyses.requests.dc.take(), settings) {
            (Some(command), None) => CommandRequest::from_spice(command)
                .and_then(CommandRequest::into_source_grid)
                .map_err(problem)?,
            (None, Some(fields)) => fields
                .request(&sources)
                .and_then(|r| r.source_grid())
                .map_err(problem)?,
            (Some(_), Some(_)) => {
                return Err(problem(
                    "Edit the existing .DC directive to change its sweep.".into(),
                ));
            }
            (None, None) => return Ok(DcTransfer::ChooseSources(sources)),
        };
        for axis in std::iter::once(&mut grid.main).chain(grid.nested.as_mut()) {
            if self.axes.active(&axis.name) {
                continue;
            }
            let name = sources
                .iter()
                .find(|s| s.eq_ignore_ascii_case(&axis.name))
                .ok_or_else(|| problem(format!("Unknown DC sweep target {}.", axis.name)))?;
            axis.name.clone_from(name);
        }
        self.transfer_grid(&grid, location).map(DcTransfer::Results)
    }

    fn transfer_order(
        &self,
        parts: &[Part],
        nodes: &std::collections::BTreeMap<String, &str>,
    ) -> std::collections::BTreeMap<String, usize> {
        let mut order = dc_solver::nodes_of(parts);
        // Include terminals on devices that the two-terminal reader skips.
        for device in &self.elements {
            if device.reference.text.starts_with(super::DIRECT) {
                for terminal in &device.nodes {
                    if let Some(&name) = nodes.get(&terminal.text.to_ascii_uppercase()) {
                        let next = order.len();
                        order.entry(name.to_owned()).or_insert(next);
                    }
                }
            }
        }

        order
    }

    fn sweeps_junction_temperature(&self, grid: &SourceGrid) -> bool {
        self.elements.iter().any(|e| {
            e.reference
                .text
                .starts_with(['D', 'd', 'Q', 'q', 'J', 'j', 'M', 'm'])
        }) && std::iter::once(&grid.main)
            .chain(&grid.nested)
            .any(|axis| axis.name == SWEPT)
    }

    fn transfer_grid(
        &self,
        grid: &SourceGrid,
        location: Range<usize>,
    ) -> Result<Table, Diagnostic> {
        let problem = |message: String| Diagnostic {
            bytes: location.clone(),
            message,
        };
        let nodes = Self::checked_nodes(&self.elements, false)?;
        let parts = self.device_parts()?;
        let order = self.transfer_order(&parts, &nodes);
        let mut ordered: Vec<_> = order.into_iter().collect();
        ordered.sort_unstable_by_key(|(_, idx)| *idx);
        if ordered.len() != nodes.len() {
            return Err(problem(
                "Missing DC path for a controlling terminal.".into(),
            ));
        }
        let branches = self
            .elements
            .iter()
            .filter(|e| e.reference.text.starts_with(['V', 'v']))
            .map(|e| e.reference.text.as_str())
            .collect::<Vec<_>>();
        let width = 1 + nodes.len() + branches.len();
        let families = grid.nested.as_ref().map_or(1, |a| a.values.len());
        let cases = grid.main.values.len().saturating_mul(families);
        if cases > dc_sweep::MAX_CASES || cases.saturating_mul(width) > dc_sweep::MAX_RESULT_CELLS {
            return Err(problem("DC result exceeds the table size limit.".into()));
        }
        let columns = std::iter::once(grid.main.name.clone())
            .chain(ordered.iter().map(|(n, _)| format!("V({n})")))
            .chain(branches.iter().map(|n| format!("I({n})")))
            .collect::<Vec<_>>();
        let cards = self.axes.cards()?;
        // Keep the existing linear solver's behavior for sub-picoohm resistors.
        // Never send a bound model through the generic device path.
        let thermal = self.sweeps_junction_temperature(grid);
        let circuit = if cards.is_none() && !thermal {
            self.sweep_circuit(&parts, self.analyses.temperatures.ambient())?
        } else {
            None
        };
        let axis = &grid.main;
        let mut failure = None;
        let mut family = |outer: Option<(&str, f64)>| -> Result<Table, String> {
            // Every outer value starts a fresh sweep with the instance hints.
            let mut changes = Vec::with_capacity(2);
            let mut accepted = None;
            let solve = |value| -> Result<Vec<f64>, String> {
                let mut inputs = [Some((axis.name.as_str(), value)), outer];
                let (trial, bound, devices);
                let mut local = Vec::new();
                let (program, parts, changes, ambient) = if let Some(cards) = &cards {
                    trial = self.axes.trial(cards, &mut inputs)?;
                    devices = trial.device_parts().map_err(|why| why.message)?;
                    let ambient = trial.changes(inputs, &mut local)?;
                    (&trial, &devices, &local, ambient)
                } else {
                    let ambient = self.changes(inputs, &mut changes)?;
                    (self, &parts, &changes, ambient)
                };
                let circuit = if cards.is_some() || thermal {
                    bound = program
                        .sweep_circuit(parts, ambient)
                        .map_err(|why| why.message)?;
                    &bound
                } else {
                    &circuit
                };
                let Some(point) = program
                    .bias_trial(circuit.as_ref(), changes, accepted.as_ref())
                    .map_err(|why| {
                        if matches!(why, spicesharp::Error::NoConvergence(_)) {
                            // Use the original deck, even when a model sweep rebuilt its cards.
                            failure = Some(self.solve_error(&why).bytes);
                        }
                        why.to_string()
                    })?
                else {
                    return program.linear_point(parts, changes.iter().copied());
                };
                accepted = Some(point.switches().clone());
                ordered
                    .iter()
                    .map(|(n, _)| point.voltage(n))
                    .chain(branches.iter().map(|name| point.current(name)))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|why| why.to_string())
            };
            rows(&columns, &axis.values, solve)
        };
        let result = if let Some(outer) = &grid.nested {
            dc_sweep::run_nested_grid(
                &axis.name,
                &axis.values,
                &outer.name,
                &outer.values,
                |value| family(Some((&outer.name, value))),
            )
        } else {
            family(None)
        };
        result.map_err(|message| Diagnostic {
            bytes: failure.unwrap_or(location),
            message,
        })
    }

    // None selects the exact linear fallback for tiny resistances.
    fn bias_trial<'s>(
        &self,
        circuit: Option<&spicesharp::Circuit<'s>>,
        changes: &[DcOverride<'_>],
        accepted: Option<&spicesharp::SwitchStates>,
    ) -> Result<Option<spicesharp::Point<'s, f64>>, spicesharp::Error> {
        let tiny = changes.iter().any(|change| matches!(change, DcOverride::Resistance(_, r) if *r < spicesharp::MIN_RESISTANCE));
        circuit
            .filter(|_| !tiny || self.requires_binding())
            .map(|c| c.op_at(changes.iter().copied(), accepted))
            .transpose()
    }

    fn sweep_circuit<'s>(
        &'s self,
        parts: &'s [Part],
        ambient: f64,
    ) -> Result<Option<spicesharp::Circuit<'s>>, Diagnostic> {
        let tiny = parts
            .iter()
            .any(|p| matches!(p,Part::Resistor{ohms,..} if *ohms < spicesharp::MIN_RESISTANCE));
        if tiny && !self.requires_binding() {
            Ok(None)
        } else {
            let mut circuit = self.bound_circuit_at(parts, true, ambient)?;
            if let Some(limit) = self.analyses.numerical.iterations.sweep {
                circuit = circuit.with_iteration_limit(limit);
            }
            Ok(Some(circuit))
        }
    }

    fn linear_point<'a>(
        &self,
        parts: &[Part],
        changes: impl Iterator<Item = DcOverride<'a>>,
    ) -> Result<Vec<f64>, String> {
        let mut point = parts.to_vec();
        for change in changes {
            let (DcOverride::Source(name, value) | DcOverride::Resistance(name, value)) = change;
            let at = self
                .elements
                .iter()
                .position(|e| e.reference.text == name)
                .ok_or_else(|| format!("Unknown DC target {name}."))?;
            match &mut point[at] {
                Part::Resistor { ohms, .. } => *ohms = value,
                Part::Voltage { volts, .. } => *volts = value,
                Part::Current { amps, .. } => *amps = value,
                _ => return Err(format!("Invalid DC target {name}.")),
            }
        }
        dc_solver::solve(&point)
            .map_err(|why| why.to_string())?
            .rows
            .pop()
            .ok_or_else(|| "No DC operating point.".into())
    }
}

fn rows(
    columns: &[String],
    values: &[f64],
    mut solve: impl FnMut(f64) -> Result<Vec<f64>, String>,
) -> Result<Table, String> {
    let width = columns.len();
    let name = &columns[0];
    let mut rows = Vec::with_capacity(values.len());
    for &value in values {
        let result = solve(value);
        let mut row = Vec::with_capacity(width);
        row.push(value);
        row.extend(result.map_err(|why| format!("DC sweep {name}={value}: {why}"))?);
        if row.len() != width || row.iter().any(|v| !v.is_finite()) {
            return Err(format!("Incomplete DC result at {name}={value}."));
        }
        rows.push(row);
    }
    Ok(Table {
        columns: columns.to_vec(),
        rows,
    })
}
