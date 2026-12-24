//! Netlist analysis runs outside the host lock. A replacement action can
//! invalidate the ticket while compilation or solving is in flight.
use super::{
    NEXT_OPERATION, NetlistCompilation, NetlistEditorCommand, NetlistEditorInfo,
    NetlistEditorState, Ordering,
    compilation::{Frequency, Transfer, Voltage},
};
use tiara_core::analysis_request::{
    AcTransferSettings, DcTransferSettings, TransientSettings, ac_nodal_frequency,
};
use tiara_core::editable_netlist::{AcTransfer, DcTransfer, Diagnostic, TransientRun};
use tiara_core::netlist_editor::{AnalysisCommand, AnalysisRun};

#[derive(Debug)]
enum RunKind {
    Dc,
    Ac(Frequency),
    Transfer(Option<Box<DcTransferSettings>>),
    Sweep(Option<Box<AcTransferSettings>>),
    Transient(Option<Box<TransientSettings>>),
}

#[derive(Debug)]
pub struct RunTicket {
    id: u64,
    session: String,
    run: AnalysisRun,
    kind: RunKind,
}

pub struct CompletedRun {
    ticket: RunTicket,
    result: Result<NetlistCompilation, Diagnostic>,
}

impl RunTicket {
    pub(crate) fn solve(self) -> CompletedRun {
        let result = match &self.kind {
            RunKind::Dc => self.run.dc_nodal_voltages().map(|rows| NetlistCompilation {
                success: true,
                message: "DC node voltages relative to node 0.".into(),
                voltages: Some(
                    rows.into_iter()
                        .map(|r| Voltage {
                            node: r.node,
                            volts: r.volts,
                            phase_degrees: None,
                        })
                        .collect(),
                ),
                ac: None,
                transfer: None,
            }),
            RunKind::Ac(f) => self
                .run
                .ac_nodal_voltages(f.hertz)
                .map(|rows| NetlistCompilation {
                    success: true,
                    message: "AC magnitudes and phase angles relative to node 0.".into(),
                    voltages: Some(
                        rows.into_iter()
                            .map(|r| Voltage {
                                node: r.node,
                                volts: r.magnitude,
                                phase_degrees: Some(r.phase_degrees),
                            })
                            .collect(),
                    ),
                    ac: Some(f.clone()),
                    transfer: None,
                }),
            RunKind::Transient(settings) => self
                .run
                .transient(settings.as_deref())
                .map(transient_report),
            RunKind::Sweep(settings) => self.run.ac_transfer(settings.as_deref()).map(ac_report),
            RunKind::Transfer(settings) => self
                .run
                .dc_transfer(settings.as_deref())
                .map(transfer_report),
        };
        CompletedRun {
            ticket: self,
            result,
        }
    }
}

fn transient_report(response: TransientRun) -> NetlistCompilation {
    let (message, transfer) = match response {
        TransientRun::Settings => (
            "Choose the transient timing and starting point.".into(),
            Transfer::TransientSettings,
        ),
        TransientRun::Results(table) => (
            format!("Transient analysis with {} samples.", table.rows.len()),
            Transfer::TransientResults {
                columns: table.columns,
                rows: table.rows,
            },
        ),
    };
    NetlistCompilation {
        success: true,
        message,
        voltages: None,
        ac: None,
        transfer: Some(transfer),
    }
}

fn ac_report(response: AcTransfer) -> NetlistCompilation {
    let (message, transfer) = match response {
        AcTransfer::Settings => (
            "Choose the AC frequency range and diagrams.".into(),
            Transfer::AcSettings,
        ),
        AcTransfer::Results { voltages, currents } => (
            format!("AC transfer at {} frequencies.", voltages.table.rows.len()),
            Transfer::AcResults {
                voltage: Box::new(voltages.into()),
                current: currents.map(|c| Box::new(c.into())),
            },
        ),
    };
    NetlistCompilation {
        success: true,
        message,
        voltages: None,
        ac: None,
        transfer: Some(transfer),
    }
}

fn transfer_report(response: DcTransfer) -> NetlistCompilation {
    let (message, transfer) = match response {
        DcTransfer::ChooseSources(sources) => (
            "Choose the DC sweep source and range.".into(),
            Transfer::Settings { sources },
        ),
        DcTransfer::Results(table) => (
            format!("DC transfer with {} samples per curve.", table.rows.len()),
            Transfer::Results {
                columns: table.columns,
                rows: table.rows,
            },
        ),
    };
    NetlistCompilation {
        success: true,
        message,
        voltages: None,
        ac: None,
        transfer: Some(transfer),
    }
}

impl NetlistEditorState {
    pub(crate) fn prepare_analysis_command(
        &mut self,
        session: &str,
        revision: u64,
        command: NetlistEditorCommand,
    ) -> Result<RunTicket, String> {
        let (text, generation, kind) = match command {
            NetlistEditorCommand::Transient {
                text,
                generation,
                settings,
            } => (text, generation, RunKind::Transient(settings)),
            NetlistEditorCommand::AcTransfer {
                text,
                generation,
                settings,
            } => (text, generation, RunKind::Sweep(settings)),
            NetlistEditorCommand::DcTransfer {
                text,
                generation,
                settings,
            } => (text, generation, RunKind::Transfer(settings)),
            NetlistEditorCommand::DcNodalVoltages { text, generation } => {
                (text, generation, RunKind::Dc)
            }
            NetlistEditorCommand::AcNodalVoltages {
                text,
                generation,
                frequency,
            } => {
                let hertz = ac_nodal_frequency(&frequency)?;
                (
                    text,
                    generation,
                    RunKind::Ac(Frequency {
                        input: frequency,
                        hertz,
                    }),
                )
            }
            _ => return Err("Expected an editor analysis command.".into()),
        };
        self.prepare_run(session, revision, kind, generation, text)
    }

    pub(crate) fn finish_run(
        &mut self,
        completed: CompletedRun,
    ) -> Result<Option<NetlistEditorInfo>, String> {
        self.accept_run(&completed.ticket)?;
        let report = match completed.result {
            Ok(report) => report,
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
        kind: RunKind,
        generation: u64,
        text: String,
    ) -> Result<RunTicket, String> {
        self.validate_operation_session(session, revision)?;
        if self.pending_action.is_some() {
            return Err("Resolve the unsaved netlist question first.".into());
        }
        let command = match &kind {
            RunKind::Dc => AnalysisCommand::DcNodalVoltages,
            RunKind::Ac(_) => AnalysisCommand::AcNodalVoltages,
            RunKind::Transfer(_) => AnalysisCommand::DcTransferCharacteristic,
            RunKind::Sweep(_) => AnalysisCommand::AcTransferCharacteristic,
            RunKind::Transient(_) => AnalysisCommand::Transient,
        };
        let run = AnalysisRun::capture(&self.document, command, generation, text)?;
        let id = NEXT_OPERATION.fetch_add(1, Ordering::Relaxed);
        self.active_run = Some(id);
        Ok(RunTicket {
            id,
            session: session.into(),
            run,
            kind,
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
