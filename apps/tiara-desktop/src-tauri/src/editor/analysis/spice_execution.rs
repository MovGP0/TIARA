use serde::Serialize;
use tiara_circuit::spice_commands::{Directives, ac, noise};
use tiara_circuit::spice_netlist::{self, Analysis, Netlist};
use tiara_simulation::dc_sweep::CommandRequest;
use tiara_simulation::noise::PreparedNoise;
use tiara_simulation::simulator::{Simulator, Table};

#[cfg(test)]
#[path = "spice_execution_tests.rs"]
mod tests;

use super::super::{AnalysisRun, Snapshot, Workspace};
use super::{
    AcSweep, AnalysisStatus, DocumentContext, Editor, Plan, PreparedAnalysis, Spacing, Sweep,
    TableAttempt, ac_solver, split_ac_nodal_samples,
};

pub struct PreparedSpiceExecution {
    source: DocumentContext,
    jobs: Vec<(&'static str, Result<PreparedAnalysis, String>)>,
}

pub struct CompletedSpiceExecution {
    source: DocumentContext,
    pages: Vec<AnalysisRun>,
    issues: Vec<String>,
}

#[derive(Serialize)]
pub struct SpiceExecutionReport {
    document: Option<Snapshot>,
    status: Option<AnalysisStatus>,
    published: bool,
    issues: Vec<String>,
}

impl Editor {
    pub(in crate::editor) fn prepare_spice_execution(
        &self,
        directives: Directives,
        transient: Option<Analysis>,
    ) -> PreparedSpiceExecution {
        let document = self.sheet.document();
        let draft = (!self.native_file)
            .then(|| spice_netlist::for_spice_command_execution(document, "TIARA circuit"));
        let deck = |analysis: Analysis| {
            if let Some(netlist) = &draft {
                return Ok(netlist.clone());
            }
            spice_netlist::native_command_deck(
                document,
                "TIARA circuit",
                analysis,
                self.path.as_deref().and_then(std::path::Path::parent),
            )
        };
        let prepare = |plan: Plan, title, netlist: Netlist| {
            if !netlist.wanting.is_empty()
                && !matches!(&plan, Plan::DcCommand(request) if request.sweeps_parameters())
            {
                return Err(netlist.wanting.join("\n"));
            }
            Ok(self.capture_plan(plan, title, netlist))
        };
        // FUN_01c92e80 runs each enabled analysis in this sequence.
        let mut jobs = Vec::new();
        if let Some(analysis) = transient {
            jobs.push((
                ".tran",
                deck(analysis.clone()).and_then(|netlist| {
                    prepare(Plan::Single(analysis), "Transient Analysis", netlist)
                }),
            ));
        }
        if let Some(arguments) = directives.ac {
            jobs.push((
                ".ac",
                self.spice_ac_plan(arguments).and_then(|plan| {
                    // The editor grid drives the solve. The AC request selects
                    // the native sinusoidal excitation during compilation.
                    let netlist = deck(super::single_ac_point(arguments.start_hz))?;
                    prepare(plan, "AC Transfer Characteristic", netlist)
                }),
            ));
        }
        if let Some(arguments) = directives.dc {
            jobs.push((
                ".dc",
                CommandRequest::from_spice(arguments).and_then(|request| {
                    let netlist = deck(Analysis::OperatingPoint)?;
                    let request = request.bind_document(document, &netlist)?;
                    prepare(
                        Plan::DcCommand(request),
                        "DC Transfer Characteristic",
                        netlist,
                    )
                }),
            ));
        }
        if let Some(noise::Arguments {
            node,
            reference,
            source,
        }) = directives.noise
        {
            let settings = self.analysis_settings.noise.clone();
            let prepared = (|| {
                let output =
                    spice_netlist::command_voltage_output(document, &node, reference.as_deref())?;
                let netlist = deck(Analysis::OperatingPoint)?;
                let request =
                    PreparedNoise::from_netlist(netlist, Some(&source), vec![output], &settings)?;
                Ok(self.capture_plan(
                    Plan::Noise(request, settings),
                    "Noise Analysis",
                    Netlist::default(),
                ))
            })();
            jobs.push((".noise", prepared));
        }
        PreparedSpiceExecution {
            source: DocumentContext::capture(self),
            jobs,
        }
    }

    fn spice_ac_plan(&self, arguments: ac::Arguments) -> Result<Plan, String> {
        let grid = tiara_simulation::analysis_request::spice_ac_grid(arguments)?;
        let mut settings = self.analysis_settings.ac_transfer.clone();
        if settings.loop_gain_only {
            return Err("Show Loop Gain output only needs a loop-gain probe mapping, which is not supported yet".into());
        }
        settings.sweep_type = if arguments.sweep == Sweep::Linear {
            Spacing::Linear
        } else {
            Spacing::Logarithmic
        };
        settings.start_frequency = arguments.start_hz.to_string();
        settings.end_frequency = arguments.end_hz.to_string();
        settings.points = grid.len().to_string();
        Ok(Plan::Ac(AcSweep::SpiceEditorGrid(grid), settings))
    }
}

impl PreparedAnalysis {
    pub(super) fn solve_spice_ac_grid(&self, grid: &[f64]) -> TableAttempt {
        let (result, external) = match ac_solver::ac_sweep_at(&self.netlist, grid) {
            Ok(table) => (Ok(table), false),
            Err(tiara_simulation::dc_solver::Error::Cancelled) => {
                (Err(tiara_simulation::parallel::Cancelled.into()), false)
            }
            Err(error) => {
                let result = Simulator::found()
                    .ok_or_else(|| format!("{error}; no external simulator was found"))
                    .and_then(|simulator| {
                        simulator
                            .run_ac_grid(&self.netlist, grid)
                            .map_err(|error| error.to_string())
                    })
                    .and_then(grid_voltages);
                (result, true)
            }
        };
        TableAttempt {
            result,
            dc_width: 0,
            external,
            voltage_solution_unavailable: false,
        }
    }
}

fn grid_voltages(table: Table) -> Result<Table, String> {
    if super::ac_response::column_pairs(&table.columns, &table.rows).is_ok() {
        return Ok(table);
    }
    let mut voltages = Table {
        columns: Vec::new(),
        rows: Vec::with_capacity(table.rows.len()),
    };
    for row in table.rows {
        let point = Table {
            columns: table.columns.clone(),
            rows: vec![row],
        };
        let (point, _) = split_ac_nodal_samples(point)?;
        if voltages.columns.is_empty() {
            voltages.columns = point.columns;
        }
        voltages.rows.extend(point.rows);
    }
    Ok(voltages)
}

impl PreparedSpiceExecution {
    pub(in crate::editor) fn has_prepared_analysis(&self) -> bool {
        self.jobs.iter().any(|(_, job)| job.is_ok())
    }

    /// Runs each prepared analysis in sequence and collects complete results.
    #[must_use]
    pub fn execute(self, curve_width: u8) -> CompletedSpiceExecution {
        let mut pages = Vec::new();
        let mut issues = Vec::new();
        for (command, job) in self.jobs {
            match job.and_then(|prepared| prepared.execute_pages()) {
                Ok(mut completed) => {
                    for page in &mut completed {
                        page.curve_width = curve_width;
                    }
                    pages.append(&mut completed);
                }
                Err(error) => issues.push(format!("{command}: {error}")),
            }
        }
        CompletedSpiceExecution {
            source: self.source,
            pages,
            issues,
        }
    }
}

impl Workspace {
    /// Publishes the successful pages when the batch still owns the active circuit.
    pub fn finish_spice_execution(
        &mut self,
        completed: CompletedSpiceExecution,
    ) -> SpiceExecutionReport {
        let CompletedSpiceExecution {
            source,
            pages,
            mut issues,
        } = completed;
        let editor = self.active_mut();
        if !source.is_current(editor) {
            issues.push("The circuit or scope changed during SPICE command execution.".into());
            return SpiceExecutionReport {
                document: None,
                status: None,
                published: false,
                issues,
            };
        }
        let published = if pages.is_empty() {
            false
        } else {
            match editor.result_pages.publish_batch(pages) {
                Ok(()) => true,
                Err(error) => {
                    issues.push(error);
                    false
                }
            }
        };
        let status = editor.analysis_status();
        SpiceExecutionReport {
            document: Some(self.snapshot()),
            status: Some(status),
            published,
            issues,
        }
    }
}
