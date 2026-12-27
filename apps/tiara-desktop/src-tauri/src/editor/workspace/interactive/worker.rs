use super::{Calculated, Calculation, CompletedInteractive, Frame, InteractiveJob, Mode, Session};
use crate::editor::{AnalysisRun, analysis};
use tiara_circuit::spice_netlist::Netlist;
use tiara_simulation::simulator::{Simulator, Table};

impl InteractiveJob {
    #[must_use]
    pub const fn ticket(&self) -> u64 {
        self.ticket
    }

    /// Executes outside the workspace lock; external engines remain separate processes.
    #[must_use]
    pub fn execute(self) -> CompletedInteractive {
        self.execute_with_fallback(|netlist, reason| {
            analysis::external_table(netlist, reason, Simulator::found().as_ref())
        })
    }

    pub(super) fn execute_with_fallback(
        self,
        mut fallback: impl FnMut(&Netlist, &str) -> Result<Table, String>,
    ) -> CompletedInteractive {
        let result = match self.work {
            Calculation::Meters(circuit, document) => super::impedance::measure(circuit, &document)
                .map(|values| Calculated {
                    session: Some(super::LiveSession::Meters(values)),
                    run: None,
                }),
            Calculation::SingleShot(prepared) => {
                prepared
                    .execute_with_fallback(fallback)
                    .map(|run| Calculated {
                        session: None,
                        run: Some(run),
                    })
            }
            Calculation::Live(calculation) => {
                let mut external = false;
                let mut solve = |netlist: &Netlist| {
                    if let Some((document, classes)) = &calculation.digital {
                        return tiara_simulation::digital_solver::table(document, &|kind| {
                            classes.get(kind).cloned()
                        });
                    }
                    match analysis::built_in(netlist) {
                        Ok(table) => Ok(table),
                        Err(tiara_simulation::dc_solver::Error::PwlDomain(reason)) => Err(reason),
                        Err(reason) => {
                            external = true;
                            fallback(netlist, &reason.to_string())
                        }
                    }
                };
                let computed = if let Some(session) = calculation.prior {
                    session
                        .refresh(&calculation.netlist, true, true, &mut solve)
                        .map(|(session, _)| session)
                } else {
                    Session::start(
                        calculation.mode,
                        calculation.analysis,
                        &calculation.netlist,
                        &mut solve,
                    )
                };
                computed.and_then(|session| {
                    let run = if session.table().rows.is_empty() {
                        None
                    } else {
                        Some(calculation.frame.run(&session, external)?)
                    };
                    Ok(Calculated {
                        session: (!calculation.once)
                            .then(|| super::LiveSession::Analysis(Box::new(session))),
                        run,
                    })
                })
            }
        };
        CompletedInteractive {
            ticket: self.ticket,
            result,
        }
    }
}

impl Frame {
    fn run(&self, session: &Session, external: bool) -> Result<AnalysisRun, String> {
        let table = session.table();
        Ok(AnalysisRun {
            archive: None,
            fourier_series: None,
            phasor_diagram: None,
            noise: None,
            nodal: crate::editor::analysis::NodalSamples::default(),
            id: self.id.clone(),
            curve_groups: Vec::new(),
            output_groups: Vec::new(),
            processing: crate::editor::post_processor::Page::default(),
            sample_revision: Some(analysis::next_result_id()),
            speaker_audio: None,
            curve_width: self.width,
            title: format!("Interactive {}", self.mode.caption()),
            engine: if external {
                "External simulator"
            } else if self.mode == Mode::Digital {
                "Built-in logic solver"
            } else {
                "Built-in solver"
            },
            summary: tiara_simulation::run_results::described(table),
            domain: match self.mode {
                Mode::Ac => "frequency",
                Mode::Transient => "time",
                _ => "sweep",
            },
            table: analysis::RunTable {
                columns: table.columns.clone(),
                rows: table.rows.clone(),
            },
            plots: self
                .ac
                .as_ref()
                .map(|settings| tiara_simulation::ac_response::plots(table, settings))
                .transpose()?,
        })
    }
}
