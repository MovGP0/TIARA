//! Digital timing stays scoped to the current editor ticket.
use serde::{Deserialize, Serialize};
use tiara_core::{
    digital_solver::timing::Transition,
    editable_netlist::{Diagnostic, digital},
    netlist_editor::{AnalysisCommand, AnalysisRun},
};

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Settings {
    DigitalTransient {
        end: Option<String>,
        #[serde(default)]
        ideal: bool,
    },
}

impl Settings {
    pub(super) const fn command(&self) -> AnalysisCommand {
        match self {
            Self::DigitalTransient { .. } => AnalysisCommand::DigitalTransient,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    kind: &'static str,
    start_ps: u64,
    end_ps: u64,
    ideal: bool,
    lanes: Vec<(String, Vec<Transition>)>,
}

pub(super) fn solve(
    run: &AnalysisRun,
    settings: &Settings,
) -> Result<(String, Report), Diagnostic> {
    let Settings::DigitalTransient { end, ideal } = settings;
    let diagram = digital::transient(&run.request().source, end.as_deref(), *ideal)?;
    let message = format!(
        "Digital transient analysis of {} signals.",
        diagram.lanes.len()
    );
    Ok((
        message,
        Report {
            kind: "digitalTransient",
            start_ps: diagram.start_ps,
            end_ps: diagram.end_ps,
            ideal: *ideal,
            lanes: diagram.lanes,
        },
    ))
}
