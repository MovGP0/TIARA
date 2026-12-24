//! DC transfer analysis for a compiled, immutable editor snapshot.
use super::{Diagnostic, Program};
use crate::{
    analysis_request::DcTransferSettings,
    dc_solver::{self, Part},
    dc_sweep::{self, CommandRequest, SourceGrid},
    simulator::Table,
};
use std::ops::Range;

/// The source dialog is needed only if no DC directive was authored.
#[derive(Debug)]
pub enum DcTransfer {
    ChooseSources(Vec<String>),
    Results(Table),
}

impl Program {
    fn independent_sources(&self) -> Vec<String> {
        self.elements
            .iter()
            .map(|e| &e.reference.text)
            .filter(|s| s.starts_with(['V', 'v', 'I', 'i']))
            .cloned()
            .collect()
    }

    /// Run a local DC command or configure a sweep for a draft without one.
    ///
    /// # Errors
    /// Invalid sources, conflicting settings and failed points prevent publication.
    pub fn dc_transfer(
        mut self,
        settings: Option<&DcTransferSettings>,
    ) -> Result<DcTransfer, Diagnostic> {
        let location = self
            .analyses
            .locations
            .iter()
            .find(|l| l.keyword.eq_ignore_ascii_case(".dc"))
            .map_or(0..0, |l| l.bytes.clone());
        let problem = |message: String| Diagnostic {
            bytes: location.clone(),
            message,
        };
        let sources = self.independent_sources();
        if sources.is_empty() {
            return Err(problem(
                "DC Transfer Characteristic requires an independent voltage or current source."
                    .into(),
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
            let name = sources
                .iter()
                .find(|s| s.eq_ignore_ascii_case(&axis.name))
                .ok_or_else(|| problem(format!("Unknown DC source {}.", axis.name)))?;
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
        // Keep the existing linear solver's behavior for sub-picoohm resistors.
        // Never send a bound model through the generic device path.
        let tiny = parts.iter().any(
            |p| matches!(p, Part::Resistor { ohms, .. } if *ohms < spicesharp::MIN_RESISTANCE),
        );
        let circuit = if tiny && !self.elements.iter().any(|e| e.model.is_some()) {
            None
        } else {
            Some(self.bound_circuit(&parts, true)?)
        };
        let axis = &grid.main;
        let family = |outer: Option<(&str, f64)>| -> Result<Table, String> {
            // Every outer value starts a fresh sweep with the instance hints.
            let mut accepted = None;
            let mut solve = |drives: &[(&str, f64)]| -> Result<Vec<f64>, String> {
                let Some(circuit) = &circuit else {
                    return self.linear_point(&parts, drives);
                };
                let point = accepted
                    .as_ref()
                    .map_or_else(
                        || circuit.op_with(drives),
                        |states| circuit.op_with_switches(drives, states),
                    )
                    .map_err(|why| why.to_string())?;
                accepted = Some(point.switches().clone());
                ordered
                    .iter()
                    .map(|(n, _)| point.voltage(n))
                    .chain(branches.iter().map(|name| point.current(name)))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|why| why.to_string())
            };
            let mut rows = Vec::with_capacity(axis.values.len());
            for &value in &axis.values {
                let main = (axis.name.as_str(), value);
                let result = if let Some(other) = outer {
                    solve(&[main, other])
                } else {
                    solve(&[main])
                };
                let mut row = Vec::with_capacity(width);
                row.push(value);
                row.extend(result.map_err(|why| format!("DC sweep {}={value}: {why}", axis.name))?);
                if row.len() != width || row.iter().any(|v| !v.is_finite()) {
                    return Err(format!("Incomplete DC result at {}={value}.", axis.name));
                }
                rows.push(row);
            }
            Ok(Table {
                columns: columns.clone(),
                rows,
            })
        };
        grid.nested
            .as_ref()
            .map_or_else(
                || family(None),
                |outer| {
                    dc_sweep::run_nested_grid(
                        &axis.name,
                        &axis.values,
                        &outer.name,
                        &outer.values,
                        |value| family(Some((&outer.name, value))),
                    )
                },
            )
            .map_err(problem)
    }

    fn linear_point(&self, parts: &[Part], drives: &[(&str, f64)]) -> Result<Vec<f64>, String> {
        let mut point = parts.to_vec();
        for &(name, value) in drives {
            let at = self
                .elements
                .iter()
                .position(|e| e.reference.text == name)
                .ok_or_else(|| format!("Unknown DC source {name}."))?;
            match &mut point[at] {
                Part::Voltage { volts, .. } => *volts = value,
                Part::Current { amps, .. } => *amps = value,
                _ => return Err(format!("Invalid DC source {name}.")),
            }
        }
        dc_solver::solve(&point)
            .map_err(|why| why.to_string())?
            .rows
            .pop()
            .ok_or_else(|| "No DC operating point.".into())
    }
}
