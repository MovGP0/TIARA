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
        self,
        settings: Option<&TransientSettings>,
    ) -> Result<TransientRun, Diagnostic> {
        self.transient_with_omissions(settings).map(|p| p.0)
    }

    /// Return the exact report times at which an ideal source step made
    /// the current or voltage of a diffusive line unbounded. The table
    /// contains only complete finite rows.
    ///
    /// # Errors
    /// Reports invalid requests, failed solves and wholly singular output.
    pub fn transient_with_omissions(
        mut self,
        settings: Option<&TransientSettings>,
    ) -> Result<(TransientRun, Vec<f64>), Diagnostic> {
        let mut omitted = Vec::new();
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
            (None, None) => return Ok((TransientRun::Settings, omitted)),
        };
        let Analysis::TransientConfigured { initial_state, .. } = &request else {
            return Err(problem("Expected a transient request.".into()));
        };
        let node_count = Self::checked_nodes(&self.elements, true)?.len();
        let bindings = self.prepare_transient(&problem)?;
        let mut table =
            dc_solver::edited_transient(&self.netlist, &request, bindings, &mut omitted).map_err(
                |why| {
                    let mut diagnostic = problem(why.to_string());
                    if matches!(why, dc_solver::Error::Pivot(_))
                        && let Some(key) = &self.analyses.pivot_key
                    {
                        diagnostic.bytes.clone_from(key);
                    }
                    if let dc_solver::Error::Newton { device, .. }
                    | dc_solver::Error::DeviceConstraint { device, .. } = why
                        && let Some(part) =
                            self.elements.iter().find(|e| e.reference.text == device)
                    {
                        diagnostic.bytes.clone_from(&part.reference.bytes);
                    }
                    diagnostic
                },
            )?;
        if table.rows.is_empty() && !omitted.is_empty() {
            return Err(problem("All requested samples coincide with unbounded line responses. Use a finite rise time or choose later samples.".into()));
        }
        let sources = self
            .elements
            .iter()
            .map(|e| &e.reference.text)
            .filter(|name| name.starts_with(['V', 'v']));
        let first = 1 + node_count;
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
        Ok((TransientRun::Results(table), omitted))
    }

    pub(crate) fn schematic_transient_models(
        &mut self,
    ) -> Result<dc_solver::EditedModels, dc_solver::Error> {
        Self::checked_nodes(&self.elements, true)
            .map_err(|why| dc_solver::Error::Beyond(why.message))?;
        self.prepare_transient(&|message| Diagnostic {
            bytes: 0..0,
            message,
        })
        .map_err(|why| dc_solver::Error::Beyond(why.message))
    }

    fn prepare_transient(
        &mut self,
        problem: &impl Fn(String) -> Diagnostic,
    ) -> Result<dc_solver::EditedModels, Diagnostic> {
        let bindings = self.bind_transient(problem)?;
        self.netlist.lines.truncate(self.elements.len());
        self.netlist
            .lines
            .retain(|line| !line.starts_with(super::DIRECT));
        Ok(bindings)
    }

    fn bind_transient(
        &mut self,
        problem: &impl Fn(String) -> Diagnostic,
    ) -> Result<dc_solver::EditedModels, Diagnostic> {
        let mut diodes = std::collections::BTreeMap::new();
        let mut jfets = Vec::new();
        let mut mosfets = Vec::new();
        let mut bipolars = Vec::new();
        let mut switches = Vec::new();
        let mut lines = Vec::new();
        let models = self.local_models()?;
        let mut basic = 0;
        let ambient = self.analyses.temperatures.ambient();
        for (index, e) in self.elements.iter().enumerate() {
            if !e.lines.is_empty() {
                for line in &e.lines {
                    lines.push(line.transient(&e.reference)?);
                }
                continue;
            }
            let ordinal = basic;
            if !e.reference.text.starts_with(super::DIRECT) {
                basic += 1;
            }
            let Some(model) = models.get(&index) else {
                continue;
            };
            if let Some(switch) = &self.elements[index].switch {
                switches.push(switch.as_ref().clone());
            } else if let Some(q) = &self.elements[index].bipolar {
                let mut bound = q.nominal.clone();
                bound.parameters = q.at(&e.reference, ambient)?;
                bipolars.push(bound);
            } else if let Some(instance) = &self.elements[index].mosfet {
                mosfets.push(
                    dc_solver::BoundMosfet::new(
                        &self.netlist.lines[index],
                        instance.at(&e.reference, ambient)?,
                        instance.initial,
                    )
                    .map_err(|why| problem(why.to_string()))?,
                );
            } else if let Some(j) = &e.jfet {
                jfets.push(
                    dc_solver::BoundJfet::new(
                        &self.netlist.lines[index],
                        j.at(&e.reference, ambient)?,
                        j.initial,
                    )
                    .map_err(|why| problem(why.to_string()))?,
                );
            } else {
                // Model indices follow the remaining two-terminal cards.
                diodes.insert(
                    ordinal,
                    (e.reference.text.clone(), e.diode_at(model, ambient)?),
                );
            }
        }
        Ok(dc_solver::EditedModels {
            tolerances: self.tolerances(),
            pivoting: self.pivoting()?,
            iterations: self.analyses.numerical.iterations,
            error_control: self.analyses.numerical.transient,
            diodes,
            jfets,
            mosfets,
            bipolars,
            switches,
            lines,
            couplings: std::mem::take(&mut self.couplings),
        })
    }
}
