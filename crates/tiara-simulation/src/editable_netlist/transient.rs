//! Solve the captured editor circuit from time zero, including any hidden interval.
use super::{Diagnostic, Program};
use crate::{
    analysis_request::{TransientSettings, spice_transient_request},
    dc_solver, run_results,
    simulator::Table,
    spice_netlist::Analysis,
};

#[derive(Debug)]
pub enum TransientRun {
    Settings,
    Results(Table),
}

impl Program {
    /// Run a draft directive or request a transient dialog for a deck without one.
    ///
    /// # Errors
    /// Invalid settings, unsupported models and failed integrations prevent publication.
    pub fn transient(
        mut self,
        settings: Option<&TransientSettings>,
    ) -> Result<TransientRun, Diagnostic> {
        let location = self
            .analyses
            .locations
            .iter()
            .find(|l| l.keyword.eq_ignore_ascii_case(".tran"))
            .map_or(0..0, |l| l.bytes.clone());
        let problem = |message: String| Diagnostic {
            bytes: location.clone(),
            message,
        };
        let request = match (self.analyses.requests.transient, settings) {
            (Some(command), None) => spice_transient_request(command).map_err(problem)?,
            (Some(_), Some(_)) => {
                return Err(problem(
                    "Edit the existing .TRAN directive to change its timing.".into(),
                ));
            }
            (None, Some(fields)) => fields.request().map_err(problem)?,
            (None, None) => return Ok(TransientRun::Settings),
        };
        let Analysis::TransientConfigured { initial_state, .. } = &request else {
            return Err(problem("Expected a transient request.".into()));
        };
        let nodes = Self::checked_nodes(&self.elements, true)?;
        let mut diodes = std::collections::BTreeMap::new();
        let mut jfets = Vec::new();
        let mut mosfets = Vec::new();
        let mut bipolars = Vec::new();
        let mut switches = Vec::new();
        for (index, model) in self.local_models()? {
            if let Some(switch) = &self.elements[index].switch {
                switches.push(switch.as_ref().clone());
            } else if let Some(q) = &self.elements[index].bipolar {
                bipolars.push(q.as_ref().clone());
            } else if let Some(instance) = &self.elements[index].mosfet {
                mosfets.push(
                    dc_solver::BoundMosfet::new(
                        &self.netlist.lines[index],
                        instance.model,
                        instance.initial,
                    )
                    .map_err(|why| problem(why.to_string()))?,
                );
            } else if model.device_kind() == b'J' {
                jfets.push(
                    dc_solver::BoundJfet::new(&self.netlist.lines[index], model.jfet()?)
                        .map_err(|why| problem(why.to_string()))?,
                );
            } else {
                // Model indices follow the remaining two-terminal cards.
                diodes.insert(
                    index - jfets.len() - mosfets.len() - bipolars.len() - switches.len(),
                    model.diode()?,
                );
            }
        }
        self.netlist.lines.truncate(self.elements.len());
        self.netlist
            .lines
            .retain(|line| !line.starts_with(super::DIRECT));
        let mut table = dc_solver::edited_transient(
            &self.netlist,
            &request,
            dc_solver::EditedModels {
                diodes,
                jfets,
                mosfets,
                bipolars,
                switches,
                couplings: self.couplings,
            },
        )
        .map_err(|why| problem(why.to_string()))?;
        let sources = self
            .elements
            .iter()
            .map(|e| &e.reference.text)
            .filter(|name| name.starts_with(['V', 'v']));
        let first = 1 + nodes.len();
        if table.columns.len() != first + sources.clone().count()
            || table.rows.is_empty()
            || table
                .rows
                .iter()
                .any(|r| r.len() != table.columns.len() || !r.iter().all(|v| v.is_finite()))
            || table.rows.windows(2).any(|p| p[0][0] >= p[1][0])
        {
            return Err(problem("The transient result is incomplete.".into()));
        }
        for (column, source) in table.columns[first..].iter_mut().zip(sources) {
            *column = format!("I({source})");
        }
        if settings.is_none_or(|f| f.draw_excitation) {
            run_results::append_transient_excitation(
                &self.netlist,
                &mut table,
                Some(*initial_state),
            )
            .map_err(problem)?;
        }
        Ok(TransientRun::Results(table))
    }
}
