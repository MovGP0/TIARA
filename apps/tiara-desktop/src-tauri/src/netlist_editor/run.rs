//! Netlist analysis runs outside the host lock. A replacement action can
//! invalidate the ticket while compilation or solving is in flight.
use super::{
    NEXT_OPERATION, NetlistCompilation, NetlistEditorCommand, NetlistEditorInfo,
    NetlistEditorState, Ordering, compilation::Voltage,
};
use tiara_core::editable_netlist::{Diagnostic, NodeVoltage};
use tiara_core::netlist_editor::{AnalysisCommand, AnalysisRun};

#[derive(Debug)]
pub struct RunTicket {
    id: u64,
    session: String,
    run: AnalysisRun,
}

pub struct CompletedRun {
    ticket: RunTicket,
    result: Result<Vec<NodeVoltage>, Diagnostic>,
}

impl RunTicket {
    pub(crate) fn solve(self) -> CompletedRun {
        let result = self.run.dc_nodal_voltages();
        CompletedRun {
            ticket: self,
            result,
        }
    }
}

impl NetlistEditorState {
    pub(crate) fn prepare_dc_command(
        &mut self,
        session: &str,
        revision: u64,
        command: NetlistEditorCommand,
    ) -> Result<RunTicket, String> {
        let NetlistEditorCommand::DcNodalVoltages { text, generation } = command else {
            return Err("Expected Calculate nodal voltages.".into());
        };
        self.prepare_run(
            session,
            revision,
            AnalysisCommand::DcNodalVoltages,
            generation,
            text,
        )
    }

    pub(crate) fn finish_run(
        &mut self,
        completed: CompletedRun,
    ) -> Result<Option<NetlistEditorInfo>, String> {
        self.accept_run(&completed.ticket)?;
        let report = match completed.result {
            Ok(rows) => NetlistCompilation {
                success: true,
                message: "DC node voltages relative to node 0.".into(),
                voltages: Some(
                    rows.into_iter()
                        .map(|r| Voltage {
                            node: r.node,
                            volts: r.volts,
                        })
                        .collect(),
                ),
            },
            Err(diagnostic) => self.analysis_diagnostic(&diagnostic),
        };
        self.file_outcome = None;
        self.file_error = None;
        self.revision = self.revision.saturating_add(1);
        let mut info = self.info();
        if let Some(reply) = &mut info {
            reply.compilation = Some(Box::new(report));
        }
        Ok(info)
    }

    fn prepare_run(
        &mut self,
        session: &str,
        revision: u64,
        command: AnalysisCommand,
        generation: u64,
        text: String,
    ) -> Result<RunTicket, String> {
        self.validate_operation_session(session, revision)?;
        if self.pending_action.is_some() {
            return Err("Resolve the unsaved netlist question first.".into());
        }
        let run = AnalysisRun::capture(&self.document, command, generation, text)?;
        let id = NEXT_OPERATION.fetch_add(1, Ordering::Relaxed);
        self.active_run = Some(id);
        Ok(RunTicket {
            id,
            session: session.into(),
            run,
        })
    }

    fn accept_run(&mut self, ticket: &RunTicket) -> Result<(), String> {
        if self.active_run != Some(ticket.id) {
            return Err("This netlist analysis was superseded.".into());
        }
        self.active_run = None;
        if self.session.as_deref() != Some(&ticket.session)
            || self.pending_action.is_some()
            || self.pending_operation.is_some()
            || self.open_ready
            || !ticket.run.is_current(&self.document)
        {
            return Err("The netlist changed during analysis. Run again.".into());
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
