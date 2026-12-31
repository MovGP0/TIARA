use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_simulation::analysis_request::{
    AcTransferSettings, AnalysisSettings, DcTransferSettings, Spacing, SweepSettings,
    TransientSettings,
};
use tiara_simulation::noise::NoiseSettings;

use super::{AnalysisRequest, AnalysisStatus, Editor, context::DocumentContext};

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BatchAnalysis {
    Transient,
    AcTransfer,
    DcTransfer,
    Noise,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The four include controls are independent."
)]
struct Included {
    transient: bool,
    ac_transfer: bool,
    dc_transfer: bool,
    noise: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BatchSettings {
    transient: TransientSettings,
    ac_transfer: AcTransferSettings,
    dc_transfer: DcTransferSettings,
    nested_enabled: bool,
    noise: NoiseSettings,
    included: Included,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchDialog {
    session: String,
    settings: BatchSettings,
    sources: Vec<String>,
    help_available: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchIssue {
    pub analysis: BatchAnalysis,
    pub message: String,
}

impl BatchIssue {
    fn new(analysis: BatchAnalysis, message: impl Into<String>) -> Self {
        Self {
            analysis,
            message: message.into(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct BatchReport {
    pub status: AnalysisStatus,
    pub issues: Vec<BatchIssue>,
}

#[derive(Debug)]
struct Session {
    id: String,
    source: DocumentContext,
    accepted: Option<AcceptedBatch>,
}

#[derive(Debug)]
struct AcceptedBatch {
    requests: Vec<(BatchAnalysis, AnalysisRequest)>,
}

impl AcceptedBatch {
    fn new(editor: &Editor, included: Included) -> Self {
        let settings = &editor.analysis_settings;
        let mut requests = Vec::new();
        if included.transient {
            requests.push((
                BatchAnalysis::Transient,
                editor.transient_request(&settings.transient),
            ));
        }
        if included.ac_transfer {
            requests.push((
                BatchAnalysis::AcTransfer,
                AnalysisRequest::AcTransfer {
                    settings: settings.ac_transfer.clone(),
                },
            ));
        }
        if included.dc_transfer {
            requests.push((
                BatchAnalysis::DcTransfer,
                AnalysisRequest::DcTransfer {
                    settings: settings.dc_transfer.clone(),
                },
            ));
        }
        if included.noise {
            requests.push((
                BatchAnalysis::Noise,
                AnalysisRequest::Noise {
                    settings: settings.noise.clone(),
                },
            ));
        }
        Self { requests }
    }
}

#[derive(Debug, Default)]
pub(super) struct BatchState {
    session: Option<Session>,
    included: Included,
    nested_input: String,
}

#[derive(Debug)]
pub struct PreparedBatch {
    source: DocumentContext,
    pub requests: Vec<(BatchAnalysis, AnalysisRequest)>,
}

impl PreparedBatch {
    /// # Errors
    /// Refuses to run or publish against a replaced or changed circuit.
    pub fn validate_source(&self, editor: &Editor) -> Result<(), String> {
        if self.source.is_current(editor) {
            Ok(())
        } else {
            Err("The circuit or scope changed during Batch Simulation.".into())
        }
    }
}

impl Editor {
    /// # Errors
    /// Reports an invalid saved native analysis setup before opening a session.
    pub fn open_batch_simulation(&mut self) -> Result<BatchDialog, String> {
        let (transient, ac_transfer) = if self.native_file {
            (
                self.native_transient_settings()?,
                self.native_ac_transfer_settings()?,
            )
        } else {
            (
                self.analysis_settings.transient.clone(),
                self.analysis_settings.ac_transfer.clone(),
            )
        };
        let sources = self.analysis_sources();
        let mut dc_transfer = self.analysis_settings.dc_transfer.clone();
        let nested_enabled = !dc_transfer.nested.input.is_empty();
        if !nested_enabled {
            dc_transfer
                .nested
                .input
                .clone_from(&self.batch_simulation.nested_input);
        }
        for (sweep, nested) in [
            (&mut dc_transfer.main, false),
            (&mut dc_transfer.nested, true),
        ] {
            let eligible = || {
                sources
                    .iter()
                    .filter(|name| !nested || !name.starts_with("POT "))
            };
            sweep.input = eligible()
                .find(|name| name.eq_ignore_ascii_case(&sweep.input))
                .or_else(|| eligible().next())
                .cloned()
                .unwrap_or_default();
        }
        let session = format!("batch-{}", NEXT_SESSION.fetch_add(1, Ordering::Relaxed));
        self.batch_simulation.session = Some(Session {
            id: session.clone(),
            source: DocumentContext::capture(self),
            accepted: None,
        });
        Ok(BatchDialog {
            session,
            settings: BatchSettings {
                transient,
                ac_transfer,
                dc_transfer,
                nested_enabled,
                noise: self.analysis_settings.noise.clone(),
                included: self.batch_simulation.included,
            },
            sources,
            help_available: true,
        })
    }

    fn batch_session(&self, id: &str, ready: bool) -> Result<&Session, String> {
        self.batch_simulation
            .session
            .as_ref()
            .filter(|session| session.id == id && session.accepted.is_some() == ready)
            .filter(|session| session.source.is_current(self))
            .ok_or_else(|| "The Batch Simulation dialog or its source is no longer current.".into())
    }

    /// # Errors
    /// Refuses stale dialog tokens and source changes.
    pub fn accept_batch_simulation(
        &mut self,
        id: &str,
        settings: BatchSettings,
    ) -> Result<Vec<BatchIssue>, String> {
        self.accept_batch_simulation_saving(id, settings, |_| Ok(()))
    }

    pub(crate) fn accept_batch_simulation_saving(
        &mut self,
        id: &str,
        settings: BatchSettings,
        save_loop_gain: impl FnOnce(bool) -> Result<(), String>,
    ) -> Result<Vec<BatchIssue>, String> {
        self.batch_session(id, false)?;
        // A parsed selector is committed even if a later range check
        // vetoes closing. Rebind this session only after our own edit.
        let frame = &settings.transient;
        if self.native_file
            && number(
                BatchAnalysis::Transient,
                "Start display",
                &frame.start_display,
                self.native_file,
            )
            .is_ok()
            && number(
                BatchAnalysis::Transient,
                "End display",
                &frame.end_display,
                self.native_file,
            )
            .is_ok()
        {
            self.apply_native_switch_mode(frame.use_switch_model)?;
            let source = DocumentContext::capture(self);
            if let Some(session) = &mut self.batch_simulation.session {
                session.source = source;
            }
        }
        let sources = self.analysis_sources();
        let mut issues = Vec::new();
        let previous = self.analysis_settings.ac_transfer.loop_gain_only;
        if let Err(parser_error) = collect_settings(
            &mut self.analysis_settings,
            &mut self.batch_simulation,
            tiara_circuit::spice_netlist::has_transient_model(self.sheet.document()),
            self.native_file,
            settings,
            &sources,
            &mut issues,
        ) {
            issues.push(parser_error);
        }
        let selected = self.analysis_settings.ac_transfer.loop_gain_only;
        if selected != previous
            && let Err(error) = save_loop_gain(selected)
        {
            self.analysis_settings.ac_transfer.loop_gain_only = previous;
            return Err(error);
        }
        let accepted = issues
            .is_empty()
            .then(|| AcceptedBatch::new(self, self.batch_simulation.included));
        if let Some(session) = &mut self.batch_simulation.session {
            session.accepted = accepted;
        }
        Ok(issues)
    }

    pub fn cancel_batch_simulation(&mut self, id: &str) {
        if self
            .batch_simulation
            .session
            .as_ref()
            .is_some_and(|session| session.id == id)
        {
            self.batch_simulation.session = None;
        }
    }

    /// # Errors
    /// Refuses a batch that was not accepted, or whose source is no longer current.
    pub fn take_batch_simulation(&mut self, id: &str) -> Result<PreparedBatch, String> {
        self.batch_session(id, true)?;
        let session = self
            .batch_simulation
            .session
            .take()
            .ok_or("Batch Simulation has expired.")?;
        let accepted = session
            .accepted
            .ok_or("Batch Simulation was not accepted.")?;
        Ok(PreparedBatch {
            source: session.source,
            requests: accepted.requests,
        })
    }
}

// FUN_01C49890 collects four frames in order. A parser error interrupts collection.
// The AC range and diagrams are copied back only after all four collectors return.
fn collect_settings(
    retained: &mut AnalysisSettings,
    state: &mut BatchState,
    has_transient_model: bool,
    native: bool,
    mut draft: BatchSettings,
    sources: &[String],
    issues: &mut Vec<BatchIssue>,
) -> Result<(), BatchIssue> {
    let transient = BatchAnalysis::Transient;
    let start = number(
        transient,
        "Start display",
        &draft.transient.start_display,
        native,
    )?;
    let end = number(
        transient,
        "End display",
        &draft.transient.end_display,
        native,
    )?;
    if has_transient_model {
        retained.transient.use_switch_model = draft.transient.use_switch_model;
    }
    if start < 0.0 || end <= start {
        issues.push(BatchIssue::new(
            transient,
            "End display must follow a nonnegative start time.",
        ));
    } else if let Err(message) = draft.transient.schematic_timing(native) {
        issues.push(BatchIssue::new(transient, message));
    } else {
        retained.transient = draft.transient;
    }

    let ac = BatchAnalysis::AcTransfer;
    let ac_range = frequency_range(
        ac,
        &draft.ac_transfer.start_frequency,
        &draft.ac_transfer.end_frequency,
        &draft.ac_transfer.points,
        native,
    )?;
    retained.ac_transfer.loop_gain_only = draft.ac_transfer.loop_gain_only;
    if !ac_range {
        issues.push(BatchIssue::new(ac, FREQUENCY_RANGE_ERROR));
    }

    let dc = BatchAnalysis::DcTransfer;
    let main = sweep_range("Main sweep", &draft.dc_transfer.main, native)?;
    let nested = sweep_range("Nested sweep", &draft.dc_transfer.nested, native)?;
    if !main || !nested {
        let message = if main {
            "The nested sweep range is invalid."
        } else {
            "The main sweep range is invalid."
        };
        issues.push(BatchIssue::new(dc, message));
    } else if let Some(issue) = dc_source_error(&draft.dc_transfer, sources) {
        issues.push(issue);
    } else {
        state
            .nested_input
            .clone_from(&draft.dc_transfer.nested.input);
        if !draft.nested_enabled {
            draft.dc_transfer.nested.input.clear();
        }
        retained.dc_transfer = draft.dc_transfer;
    }

    let noise = BatchAnalysis::Noise;
    let noise_range = frequency_range(
        noise,
        &draft.noise.start_frequency,
        &draft.noise.end_frequency,
        &draft.noise.points,
        native,
    )?;
    draft
        .noise
        .schematic_signal(native)
        .map_err(|error| BatchIssue::new(noise, error))?;
    if noise_range {
        retained.noise = draft.noise;
    } else {
        issues.push(BatchIssue::new(noise, FREQUENCY_RANGE_ERROR));
    }
    if ac_range {
        retained.ac_transfer = draft.ac_transfer;
    }
    state.included = draft.included;
    Ok(())
}

fn dc_source_error(draft: &DcTransferSettings, sources: &[String]) -> Option<BatchIssue> {
    let main = &draft.main.input;
    let nested = &draft.nested.input;
    let missing = if !main.is_empty() && !sources.contains(main) {
        "Select an available main sweep source."
    } else if nested.starts_with("POT ") || (!nested.is_empty() && !sources.contains(nested)) {
        "Select an available nested sweep source."
    } else {
        return None;
    };
    Some(BatchIssue::new(BatchAnalysis::DcTransfer, missing))
}

const FLOAT_LIMIT: f64 = 1e50;
const FREQUENCY_RANGE_ERROR: &str =
    "End frequency must be greater than a positive start frequency.";

fn number(
    analysis: BatchAnalysis,
    label: &str,
    text: &str,
    native: bool,
) -> Result<f64, BatchIssue> {
    tiara_simulation::analysis_request::schematic_value(label, text, native)
        .ok()
        .filter(|value| value.abs() <= FLOAT_LIMIT)
        .ok_or_else(|| {
            BatchIssue::new(
                analysis,
                format!("{label} must be a number between -1e50 and 1e50."),
            )
        })
}

fn points(analysis: BatchAnalysis, label: &str, text: &str) -> Result<(), BatchIssue> {
    text.trim()
        .parse::<u16>()
        .ok()
        .filter(|value| *value > 0)
        .map(|_| ())
        .ok_or_else(|| {
            BatchIssue::new(
                analysis,
                format!("{label} must be an integer between 1 and 65535."),
            )
        })
}

fn frequency_range(
    analysis: BatchAnalysis,
    start: &str,
    end: &str,
    count: &str,
    native: bool,
) -> Result<bool, BatchIssue> {
    let start = number(analysis, "Start frequency", start, native)?;
    let end = number(analysis, "End frequency", end, native)?;
    points(analysis, "Number of points", count)?;
    Ok(start > 0.0 && end > start)
}

fn sweep_range(label: &str, sweep: &SweepSettings, native: bool) -> Result<bool, BatchIssue> {
    let dc = BatchAnalysis::DcTransfer;
    let start = number(dc, &format!("{label} Start value"), &sweep.start, native)?;
    let end = number(dc, &format!("{label} End value"), &sweep.end, native)?;
    points(dc, &format!("{label} Number of points"), &sweep.points)?;
    Ok(match sweep.sweep_type {
        Spacing::Linear => start.partial_cmp(&end) != Some(std::cmp::Ordering::Equal),
        Spacing::Logarithmic => start > 0.0 && end > start,
    })
}

#[cfg(test)]
mod tests;
