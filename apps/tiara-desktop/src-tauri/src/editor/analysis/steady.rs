use super::{
    Analysis, Editor, Path, Plan, PreparedAnalysis, VoltageOutput, dc_solver, spice_netlist, value,
};
use crate::SteadyStateDraft;

#[derive(Debug)]
pub(super) struct Run {
    pub draft: SteadyStateDraft,
    pub solver: dc_solver::steady::Prepared,
    pub outputs: Vec<VoltageOutput>,
}

impl Editor {
    pub(super) fn prepare_steady_state(
        &self,
        draft: SteadyStateDraft,
    ) -> Result<PreparedAnalysis, String> {
        let mut settings = draft.request()?;
        let document = self.sheet.document();
        // Reuse the native storage and source bindings and the saved TR
        // ceiling. Remove the compiler's analysis directive before capture:
        // convergence is always evaluated by the dedicated state solver.
        let bindings = Analysis::TransientConfigured {
            step: "0".into(),
            stop: settings.check_until.to_string(),
            start: "0".into(),
            max_step: None,
            initial_state: settings.initial,
            integration: Some(settings.integration),
        };
        let mut deck = if self.native_file {
            spice_netlist::native_transient_in(
                document,
                "TIARA circuit",
                bindings,
                self.path.as_deref().and_then(Path::parent),
            )
            .map_err(|why| format!("Cannot prepare the state convergence solver: {why}"))?
        } else {
            spice_netlist::of(document, "TIARA circuit")
                .asking_for(spice_netlist::draft_transient_request(document, bindings)?)
        };
        if let Some(Analysis::TransientConfigured {
            max_step: Some(limit),
            ..
        }) = deck.asking.take()
        {
            settings.max_step = Some(value(&limit)?);
        }
        let run = Run {
            draft,
            solver: dc_solver::steady::Prepared::new(&deck, settings)?,
            outputs: spice_netlist::output_markers(document)?,
        };
        Ok(self.capture_plan(Plan::Steady(Box::new(run)), "Steady State Analysis", deck))
    }
}

#[cfg(test)]
mod tests;
