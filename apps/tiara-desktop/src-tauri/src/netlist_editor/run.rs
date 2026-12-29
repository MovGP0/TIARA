//! Netlist analysis runs outside the host lock. A replacement action can
//! invalidate the ticket while compilation or solving is in flight.
use super::{
    AnalysisSettings, NEXT_OPERATION, NetlistCompilation, NetlistEditorCommand, NetlistEditorInfo,
    NetlistEditorState, Ordering,
    compilation::{Frequency, Transfer, Voltage},
};
use tiara_core::analysis_options::ErcOptions;
use tiara_core::analysis_request::{
    AcTransferSettings, DcTransferSettings, TemperatureSettings, TransientSettings,
    ac_nodal_frequency,
};
use tiara_core::editable_netlist::{
    AcTransfer, DcTransfer, Diagnostic, TemperatureRun, TransientRun,
};
use tiara_core::netlist_editor::{
    AnalysisCommand, AnalysisRun, EditorCompileKind, EditorCompileRequest, NetlistEditorDocument,
    compile_request,
};

#[derive(Debug)]
enum RunKind {
    Analyze(Box<AnalysisSettings>),
    Dc,
    Noise,
    Ac(Frequency),
    Temperature(Option<Box<TemperatureSettings>>),
    Transfer(Option<Box<DcTransferSettings>>),
    Sweep(Option<Box<AcTransferSettings>>),
    Transient(Option<Box<TransientSettings>>),
}

#[derive(Debug)]
pub struct RunTicket {
    id: u64,
    session: String,
    input: RunInput,
}

#[derive(Debug)]
enum RunInput {
    Analysis(AnalysisRun, RunKind),
    Erc {
        request: EditorCompileRequest,
        file: std::path::PathBuf,
        options: ErcOptions,
    },
}

impl RunInput {
    fn is_current(&self, document: &NetlistEditorDocument) -> bool {
        match self {
            Self::Analysis(run, _) => run.is_current(document),
            Self::Erc { request, file, .. } => {
                request.is_current(document) && file == &document.file_name
            }
        }
    }
}

pub struct CompletedRun {
    ticket: RunTicket,
    result: Result<NetlistCompilation, Diagnostic>,
}

impl RunTicket {
    #[cfg(feature = "desktop")]
    pub(crate) fn solve_with_options(self, preference: u16, compile: bool) -> CompletedRun {
        use crate::editor::analysis_workers::{budget, matrix_route};
        use tiara_simulation::parallel;

        let RunInput::Analysis(_, kind) = &self.input else {
            return self.solve();
        };
        let workers = if matches!(kind, RunKind::Sweep(_)) {
            budget(preference)
        } else {
            1
        };
        let matrix = parallel::MatrixExecution::new(compile);
        let mut completed =
            parallel::with_solver(workers, &std::sync::Arc::default(), &matrix, || {
                self.solve()
            });
        if let Ok(report) = &mut completed.result
            && !matches!(
                report.transfer,
                Some(
                    Transfer::TemperatureSettings
                        | Transfer::TransientSettings
                        | Transfer::AcSettings
                        | Transfer::Settings { .. }
                )
            )
        {
            report.message.push(' ');
            report.message.push_str(matrix_route(&matrix, false));
            report.message.push('.');
        }
        completed
    }

    pub(crate) fn solve(self) -> CompletedRun {
        let result = match &self.input {
            RunInput::Analysis(run, kind) => solve_analysis(run, kind),
            RunInput::Erc {
                request, options, ..
            } => request
                .check_rules(options.clone())
                .map(|report| NetlistCompilation {
                    success: true,
                    message: report.summary,
                    findings: Some(report.findings),
                    voltages: None,
                    ac: None,
                    transfer: None,
                }),
        };
        CompletedRun {
            ticket: self,
            result,
        }
    }
}

impl AnalysisSettings {
    const fn action(&self) -> AnalysisCommand {
        match self {
            Self::Harmonic(settings) => settings.command(),
            Self::Periodic(settings) => settings.command(),
            Self::Symbolic(settings) => settings.command(),
            Self::Digital(settings) => settings.command(),
        }
    }

    fn solve(&self, run: &AnalysisRun) -> Result<NetlistCompilation, Diagnostic> {
        let (message, result) = match self {
            Self::Harmonic(settings) => {
                super::harmonic::solve(run, settings).map(|(message, data)| {
                    (
                        message,
                        Transfer::Harmonic {
                            data: Box::new(data),
                        },
                    )
                })
            }
            Self::Periodic(settings) => {
                super::periodic::solve(run, settings).map(|(message, data)| {
                    (
                        message,
                        Transfer::Periodic {
                            data: Box::new(data),
                        },
                    )
                })
            }
            Self::Symbolic(settings) => {
                super::symbolic::solve(run, settings).map(|(message, data)| {
                    (
                        message,
                        Transfer::Symbolic {
                            data: Box::new(data),
                        },
                    )
                })
            }
            Self::Digital(settings) => {
                super::digital::solve(run, settings).map(|(message, data)| {
                    (
                        message,
                        Transfer::Digital {
                            data: Box::new(data),
                        },
                    )
                })
            }
        }?;
        Ok(NetlistCompilation {
            success: true,
            message,
            transfer: Some(result),
            ac: None,
            voltages: None,
            findings: None,
        })
    }
}

fn solve_analysis(run: &AnalysisRun, kind: &RunKind) -> Result<NetlistCompilation, Diagnostic> {
    match kind {
        RunKind::Analyze(request) => request.solve(run),
        RunKind::Noise => run.noise().map(|response| NetlistCompilation {
            success: true,
            findings: None,
            message: format!("Noise analysis at {} frequencies.", response.rows.len()),
            voltages: None,
            ac: None,
            transfer: Some(Transfer::NoiseResults {
                source: response.source,
                probe: response.probe,
                columns: response.columns,
                rows: response.rows,
            }),
        }),
        RunKind::Dc => run.dc_nodal_voltages().map(|rows| NetlistCompilation {
            success: true,
            findings: None,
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
        RunKind::Ac(f) => run
            .ac_nodal_voltages(f.hertz)
            .map(|rows| NetlistCompilation {
                success: true,
                findings: None,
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
        RunKind::Transient(settings) => run
            .transient_with_omissions(settings.as_deref())
            .map(transient_report),
        RunKind::Sweep(settings) => run.ac_transfer(settings.as_deref()).map(ac_report),
        RunKind::Temperature(settings) => {
            run.temperature(settings.as_deref()).map(temperature_report)
        }
        RunKind::Transfer(settings) => run.dc_transfer(settings.as_deref()).map(transfer_report),
    }
}

fn transient_report((response, omitted): (TransientRun, Vec<f64>)) -> NetlistCompilation {
    let (message, transfer) = match response {
        TransientRun::Settings => (
            "Choose the transient timing and starting point.".into(),
            Transfer::TransientSettings,
        ),
        TransientRun::Results(table) => (
            {
                let count = table.rows.len();
                if omitted.is_empty() {
                    format!("Transient analysis with {count} samples.")
                } else {
                    let times = omitted
                        .iter()
                        .take(3)
                        .map(|t| format!("{t:e} s"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let suffix = if omitted.len() > 3 { ", …" } else { "" };
                    format!(
                        "Transient analysis with {count} samples. Omitted {} because the line response is unbounded at {times}{suffix}. Use a finite rise or fall time to sample those edges.",
                        omitted.len()
                    )
                }
            },
            Transfer::TransientResults {
                columns: table.columns,
                rows: table.rows,
                omitted,
            },
        ),
    };
    NetlistCompilation {
        success: true,
        message,
        voltages: None,
        ac: None,
        transfer: Some(transfer),
        findings: None,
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
        findings: None,
    }
}

fn temperature_report(response: TemperatureRun) -> NetlistCompilation {
    let (message, transfer) = match response {
        TemperatureRun::Settings => (
            "Choose the temperature range and number of points.".into(),
            Transfer::TemperatureSettings,
        ),
        TemperatureRun::Results(table) => (
            format!(
                "Temperature analysis with {} samples per curve.",
                table.rows.len()
            ),
            Transfer::TemperatureResults {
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
        findings: None,
    }
}

fn transfer_report(response: DcTransfer) -> NetlistCompilation {
    let (message, transfer) = match response {
        DcTransfer::ChooseSources(sources) => (
            "Choose the DC sweep input and range.".into(),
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
        findings: None,
    }
}

impl NetlistEditorState {
    pub(crate) fn prepare_analysis_command(
        &mut self,
        session: &str,
        revision: u64,
        command: NetlistEditorCommand,
        options: Option<ErcOptions>,
    ) -> Result<RunTicket, String> {
        if let NetlistEditorCommand::Erc { text, generation } = command {
            self.validate_run(session, revision)?;
            if self.document.reset_generation != generation || self.document.editor.text != text {
                return Err("The netlist source changed before ERC.".into());
            }
            return Ok(self.begin_run(
                session,
                RunInput::Erc {
                    request: compile_request(
                        &self.document,
                        EditorCompileKind::ElectricalRulesCheck,
                    ),
                    file: self.document.file_name.clone(),
                    options: options.ok_or("ERC settings are unavailable.")?,
                },
            ));
        }
        let (text, generation, kind) = match command {
            NetlistEditorCommand::Analyze {
                text,
                generation,
                request,
            } => (text, generation, RunKind::Analyze(request)),
            NetlistEditorCommand::Transient {
                text,
                generation,
                settings,
            } => (text, generation, RunKind::Transient(settings)),
            NetlistEditorCommand::Noise { text, generation } => (text, generation, RunKind::Noise),
            NetlistEditorCommand::AcTransfer {
                text,
                generation,
                settings,
            } => (text, generation, RunKind::Sweep(settings)),
            NetlistEditorCommand::Temperature {
                text,
                generation,
                settings,
            } => (text, generation, RunKind::Temperature(settings)),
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
        self.validate_run(session, revision)?;
        let command = match &kind {
            RunKind::Analyze(request) => request.action(),
            RunKind::Noise => AnalysisCommand::Noise,
            RunKind::Dc => AnalysisCommand::DcNodalVoltages,
            RunKind::Ac(_) => AnalysisCommand::AcNodalVoltages,
            RunKind::Temperature(_) => AnalysisCommand::Temperature,
            RunKind::Transfer(_) => AnalysisCommand::DcTransferCharacteristic,
            RunKind::Sweep(_) => AnalysisCommand::AcTransferCharacteristic,
            RunKind::Transient(_) => AnalysisCommand::Transient,
        };
        let run = AnalysisRun::capture(&self.document, command, generation, text)?;
        Ok(self.begin_run(session, RunInput::Analysis(run, kind)))
    }

    fn validate_run(&self, session: &str, revision: u64) -> Result<(), String> {
        self.validate_operation_session(session, revision)?;
        if self.pending_action.is_some() {
            return Err("Resolve the unsaved netlist question first.".into());
        }
        Ok(())
    }

    fn begin_run(&mut self, session: &str, input: RunInput) -> RunTicket {
        let id = NEXT_OPERATION.fetch_add(1, Ordering::Relaxed);
        self.active_run = Some(id);
        RunTicket {
            id,
            session: session.into(),
            input,
        }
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
            || !ticket.input.is_current(&self.document)
        {
            return Err("The netlist changed during analysis. Run again.".into());
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "analysis_cases.rs"]
mod analysis_cases;
