use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_circuit::schematic_document::{Document, Id};
use tiara_circuit::schematic_file::{
    self, AcTransferSetupEdit, SavedTransientInitialState, TransientSetup, TransientSetupEdit,
};
use tiara_circuit::spice_netlist::{
    Analysis, ImpedancePort, MeterBinding, Netlist, SpeakerOutput, Sweep, VoltageOutput,
};
use tiara_core::editor_settings::AcBaseFunction;
use tiara_core::{
    ac_response, ac_solver, dc_solver, dc_sweep, expression, run_results, spice_netlist,
};
use tiara_formats::numeric_format::format_display_value;
use tiara_simulation::ac_solver::{ImpedanceNetwork, PortImpedance};
use tiara_simulation::analysis_request::{
    AcTransferSettings, AnalysisSettings, DcTransferSettings, Spacing, StartingPoint,
    TemperatureSettings, TransientSettings, ac_nodal_request, schematic_frequency, schematic_value,
};
use tiara_simulation::instrument::{NodalCurrents, dc_nodal_currents, split_ac_nodal_samples};
use tiara_simulation::noise::{NoiseSettings, PreparedNoise};
use tiara_simulation::simulator::{Simulator, Table};
use tiara_simulation::spice_export::{AnalysisKind, AnalysisSelection};

use super::{
    Editor,
    context::DocumentContext,
    phasor_diagram::{self, PhasorDiagram},
    result_audio::SpeakerAudio,
};

mod ac_grid;
mod curve_groups;
mod dc_sources;
mod frequency;
#[cfg(feature = "desktop")]
mod interpreter;
mod steady;
pub use frequency::FrequencyRequest;
pub mod nodal_table;
mod output_voltages;
mod parameter_steps;
mod regulator;
mod spice_execution;
pub use spice_execution::{CompletedSpiceExecution, PreparedSpiceExecution, SpiceExecutionReport};

static NEXT_RESULT: AtomicU64 = AtomicU64::new(1);
const NATIVE_ANALYSES: &str = "Native circuit solving currently supports DC operating points, DC Transfer Characteristic, AC nodal voltages, AC Transfer Characteristic, Phasor Diagram and Transient Analysis.";

pub(super) fn next_result_id() -> String {
    format!(
        "{}-{}",
        std::process::id(),
        NEXT_RESULT.fetch_add(1, Ordering::Relaxed)
    )
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum AnalysisRequest {
    OperatingPoint,
    DcTable,
    AcTable { frequency: String },
    DcTransfer { settings: DcTransferSettings },
    Transient { settings: TransientSettings },
    AcTransfer { settings: AcTransferSettings },
    AcNodal { frequency: String },
    AcPhasor,
    AcTimeFunction { cycles: u32 },
    Frequency { settings: Box<FrequencyRequest> },
    Noise { settings: NoiseSettings },
    Temperature { settings: TemperatureSettings },
    SteadyState { settings: crate::SteadyStateDraft },
    Repeat,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunTable {
    pub columns: Vec<String>,
    #[serde(serialize_with = "serialize_rows")]
    pub rows: Vec<Vec<f64>>,
}

// JSON would collapse S/N limits and 0/0 to the same null. Preserve each
// meaning for display and text export without changing numeric samples.
fn serialize_rows<S: serde::Serializer>(
    rows: &[Vec<f64>],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    #[serde(untagged)]
    enum Cell {
        Value(f64),
        Limit(&'static str),
    }
    struct Row<'a>(&'a [f64]);
    impl Serialize for Row<'_> {
        fn serialize<T: serde::Serializer>(&self, serializer: T) -> Result<T::Ok, T::Error> {
            serializer.collect_seq(self.0.iter().map(|&value| {
                if value.is_finite() {
                    Cell::Value(value)
                } else if value.is_nan() {
                    Cell::Limit("Undefined")
                } else if value.is_sign_positive() {
                    Cell::Limit("+∞")
                } else {
                    Cell::Limit("−∞")
                }
            }))
        }
    }
    serializer.collect_seq(rows.iter().map(|row| Row(row)))
}

#[derive(Debug, Clone, Serialize)]
pub struct AnalysisRun {
    pub id: String,
    /// Ordered diagram rows. Entries index the unchanged curve array in each plot.
    #[serde(rename = "curveGroups", skip_serializing_if = "Vec::is_empty")]
    pub(super) curve_groups: Vec<Vec<usize>>,
    /// Stable source identities, independent of automatic separation and edited captions.
    #[serde(rename = "outputGroups", skip_serializing_if = "Vec::is_empty")]
    pub(super) output_groups: Vec<Vec<usize>>,
    #[serde(rename = "sampleRevision", skip_serializing_if = "Option::is_none")]
    pub sample_revision: Option<String>,
    #[serde(
        rename = "postProcessor",
        skip_serializing_if = "super::post_processor::Page::absent"
    )]
    pub(super) processing: super::post_processor::Page,
    #[serde(rename = "curveWidth")]
    pub curve_width: u8,
    pub title: String,
    pub engine: &'static str,
    pub summary: String,
    pub domain: &'static str,
    pub table: RunTable,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plots: Option<Vec<ac_response::Plot>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive: Option<super::ArchivedResult>,
    #[serde(rename = "fourierSeries", skip_serializing_if = "Option::is_none")]
    pub(super) fourier_series: Option<super::fourier::SeriesResult>,
    #[serde(rename = "noiseAnalysis", skip_serializing_if = "Option::is_none")]
    pub(super) noise: Option<super::noise_analysis::ComputedNoise>,
    #[serde(rename = "phasorDiagram", skip_serializing_if = "Option::is_none")]
    pub(super) phasor_diagram: Option<PhasorDiagram>,
    #[serde(rename = "speakerAudio", skip_serializing_if = "Option::is_none")]
    pub(super) speaker_audio: Option<SpeakerAudio>,
    #[serde(flatten)]
    pub(super) nodal: NodalSamples,
}

#[derive(Debug, Clone, Default, Serialize)]
pub(super) struct NodalSamples {
    #[serde(rename = "nodalTable", skip_serializing_if = "Option::is_none")]
    pub(super) table: Option<nodal_table::Report>,
    #[serde(skip)]
    pub(super) currents: NodalCurrents,
    #[serde(skip)]
    pub(super) dc_sources: BTreeMap<Id, MeterBinding>,
    #[serde(skip)]
    pub(super) impedances: BTreeMap<Id, Result<PortImpedance, String>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The desktop status exposes capability flags."
)]
pub struct AnalysisStatus {
    /// Set when opening analysis controls for the active circuit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loop_gain_available: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<AnalysisSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_transient: Option<NativeSetupStatus<TransientSettings>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_ac_transfer: Option<NativeSetupStatus<AcTransferSettings>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ac_nodal_frequency: Option<String>,
    pub sources: Vec<String>,
    pub can_repeat: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repeat_symbolic: Option<&'static str>,
    pub repeat_series: Option<super::fourier::SeriesRepeat>,
    pub repeat_spectrum: bool,
    pub repeat_noise: bool,
    #[cfg(any(feature = "desktop", test))]
    pub repeat_timing: bool,
    pub result: Option<AnalysisRun>,
    pub pages: Vec<super::ResultPageInfo>,
    pub help_available: bool,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum NativeSetupStatus<T> {
    Ready { settings: T },
    Unavailable { message: String },
}

impl<T> From<Result<T, String>> for NativeSetupStatus<T> {
    fn from(result: Result<T, String>) -> Self {
        match result {
            Ok(settings) => Self::Ready { settings },
            Err(message) => Self::Unavailable { message },
        }
    }
}

#[derive(Debug)]
enum Plan {
    Frequency(Box<FrequencyRequest>),
    Steady(Box<steady::Run>),
    Single(Analysis),
    Transient {
        analysis: Analysis,
        draw_excitation: bool,
        outputs: Vec<VoltageOutput>,
    },
    Dc(dc_sweep::CommandRequest, Vec<VoltageOutput>),
    DcCommand(dc_sweep::CommandRequest),
    Ac(AcSweep, AcTransferSettings),
    AcNodal {
        analysis: Analysis,
        frequency: String,
    },
    AcPhasor {
        analysis: Analysis,
        frequency: f64,
        meters: Vec<MeterBinding>,
        cycles: Option<u32>,
    },
    Noise(PreparedNoise, NoiseSettings),
}

#[derive(Debug)]
enum AcSweep {
    Directive(Analysis),
    Grid(Vec<f64>),
}

impl AcSweep {
    fn draft(settings: &AcTransferSettings) -> Result<Self, String> {
        match settings.sweep_type {
            Spacing::Linear => settings.request().map(Self::Directive),
            Spacing::Logarithmic => settings.draft_logarithmic_grid().map(Self::Grid),
        }
    }
}

impl Plan {
    fn transient(
        settings: &TransientSettings,
        document: &Document,
        native: bool,
    ) -> Result<Self, String> {
        Ok(Self::Transient {
            analysis: settings.schematic_request(native)?,
            draw_excitation: settings.draw_excitation,
            outputs: spice_netlist::output_markers(document)?,
        })
    }
}

/// Owns a circuit snapshot so solver work does not hold the editor lock.
#[derive(Debug)]
pub struct PreparedAnalysis {
    source: DocumentContext,
    result_table: bool,
    netlist: Netlist,
    native_cases: Option<Vec<(String, Netlist)>>,
    impedance_ports: Vec<(Id, ImpedancePort)>,
    ac_base_function: AcBaseFunction,
    plan: Plan,
    title: &'static str,
    native_transient: Option<NativeTransientRun>,
    native_transfer: Option<NativeTransferRun>,
}

#[derive(Debug)]
struct NativeTransferRun {
    input: VoltageOutput,
    outputs: Vec<VoltageOutput>,
    logarithmic_grid: Option<Vec<f64>>,
    edit: Option<AcTransferSetupEdit>,
    stepped: Option<parameter_steps::SteppedRun>,
}

#[derive(Debug)]
struct NativeTransientRun {
    settings: TransientSettings,
    edit: Option<TransientSetupEdit>,
    speakers: Vec<SpeakerOutput>,
}

struct TableAttempt {
    result: Result<Table, String>,
    dc_width: usize,
    external: bool,
    voltage_solution_unavailable: bool,
}

impl NativeTransientRun {
    fn prepare(
        document: &Document,
        settings: &TransientSettings,
        selected: Option<&TransientSettings>,
    ) -> Result<Self, String> {
        // A solver default must not upgrade a legacy record or dirty the sheet.
        let edit = match selected {
            Some(selected) => {
                let setup = native_setup(selected)?;
                if schematic_file::transient_setup(document)?.is_none()
                    && setup == native_setup(&TransientSettings::default())?
                {
                    None
                } else {
                    schematic_file::prepare_transient_setup(document, setup)?
                }
            }
            None => None,
        };
        Ok(Self {
            settings: settings.clone(),
            edit,
            speakers: spice_netlist::speaker_outputs(document)?,
        })
    }
}

/// Typed selected requests for a target converter. A logarithmic nested DC
/// request stays logarithmic; the target adapter must handle or refuse it.
#[derive(Debug)]
pub struct PreparedExportAnalyses {
    source: DocumentContext,
    settings: AnalysisSettings,
    selection: AnalysisSelection,
    pub transient: Option<Analysis>,
    pub dc_transfer: Option<dc_sweep::Request>,
    pub ac_transfer: Option<Analysis>,
}

impl Editor {
    #[must_use]
    pub fn analysis_status(&self) -> AnalysisStatus {
        AnalysisStatus {
            loop_gain_available: None,
            settings: (!self.native_file).then(|| self.analysis_settings.clone()),
            native_transient: self
                .native_file
                .then(|| self.native_transient_settings().into()),
            native_ac_transfer: self
                .native_file
                .then(|| self.native_ac_transfer_settings().into()),
            ac_nodal_frequency: self.last_ac_nodal_frequency.clone().or_else(|| {
                spice_netlist::native_harmonic_frequency(self.sheet.document())
                    .map(display_exact_value)
            }),
            sources: self.analysis_sources(),
            repeat_symbolic: self.symbolic_repeat(),
            can_repeat: if self.symbolic.repeat.is_some() {
                self.symbolic_repeat().is_some()
            } else if self.series.repeat.is_some() {
                self.series_repeat_ready()
            } else {
                self.spectrum.repeat
                    || self.repeat_request().is_some()
                    || self.digital_repeat.is_some()
            },
            repeat_series: self.series.repeat.clone(),
            repeat_spectrum: self.spectrum.repeat,
            repeat_noise: self.can_repeat_noise(),
            #[cfg(any(feature = "desktop", test))]
            repeat_timing: self.digital_repeat == Some(super::DigitalRepeat::Timing)
                && self.series.repeat.is_none()
                && !self.spectrum.repeat
                && self.symbolic.repeat.is_none(),
            result: self.result_pages.current().cloned(),
            pages: self.result_pages.metadata(),
            help_available: true,
        }
    }

    pub(super) fn native_transient_settings(&self) -> Result<TransientSettings, String> {
        let use_switch_model = self.native_switch_mode()?.unwrap_or(false);
        let Some(setup) = schematic_file::transient_setup(self.sheet.document())? else {
            return Ok(TransientSettings {
                use_switch_model,
                ..TransientSettings::default()
            });
        };
        Ok(TransientSettings {
            start_display: display_exact_value(setup.start),
            end_display: display_exact_value(setup.stop),
            starting_point: match setup.initial_state {
                SavedTransientInitialState::OperatingPoint => {
                    StartingPoint::CalculateOperatingPoint
                }
                SavedTransientInitialState::SavedConditions => StartingPoint::UseInitialConditions,
                SavedTransientInitialState::Zero => StartingPoint::ZeroInitialValues,
            },
            draw_excitation: setup.draw_excitation,
            use_switch_model,
            integration: setup.integration,
            ..TransientSettings::default()
        })
    }

    pub(super) fn native_ac_transfer_settings(&self) -> Result<AcTransferSettings, String> {
        let setup = schematic_file::ac_transfer_setup(self.sheet.document())?.unwrap_or_default();
        let mut settings = AcTransferSettings {
            loop_gain_only: self.analysis_settings.ac_transfer.loop_gain_only,
            start_frequency: display_exact_value(setup.start),
            end_frequency: display_exact_value(setup.stop),
            points: setup.points.to_string(),
            sweep_type: if setup.logarithmic {
                Spacing::Logarithmic
            } else {
                Spacing::Linear
            },
            ..AcTransferSettings::default()
        };
        if let Some(diagrams) = schematic_file::ac_transfer_diagrams(self.sheet.document())? {
            settings.diagrams = diagrams;
        }
        Ok(settings)
    }

    fn repeat_request(&self) -> Option<&AnalysisRequest> {
        self.last_request.as_ref().filter(|request| {
            let scoped = matches!(
                request,
                AnalysisRequest::AcNodal { .. }
                    | AnalysisRequest::AcTable { .. }
                    | AnalysisRequest::DcTable
                    | AnalysisRequest::AcPhasor
                    | AnalysisRequest::Frequency { .. }
                    | AnalysisRequest::SteadyState { .. }
                    | AnalysisRequest::AcTimeFunction { .. }
            ) || (self.native_file
                && matches!(
                    request,
                    AnalysisRequest::Transient { .. }
                        | AnalysisRequest::AcTransfer { .. }
                        | AnalysisRequest::Noise { .. }
                ));
            !scoped
                || self
                    .analysis_repeat_scope
                    .as_ref()
                    .is_some_and(|scope| *scope == self.sheet.scope_path())
        })
    }

    #[must_use]
    pub const fn can_repeat_noise(&self) -> bool {
        self.digital_repeat.is_none()
            && self.series.repeat.is_none()
            && !self.spectrum.repeat
            && matches!(self.last_request, Some(AnalysisRequest::Noise { .. }))
    }

    pub(super) fn analysis_sources(&self) -> Vec<String> {
        let document = self.sheet.document();
        let mut sources = spice_netlist::independent_sources(document);
        sources.extend(spice_netlist::resistive_sweep_targets(document));
        sources.extend(
            document
                .global_parameters()
                .rows
                .iter()
                .filter(|row| !row.name.trim().is_empty())
                .map(|row| format!("PARAM {}", row.name.trim())),
        );
        sources
    }

    /// Validates an analysis request and captures its circuit.
    /// # Errors
    /// Returns named native-format, field, source and circuit errors.
    pub fn prepare_analysis(
        &mut self,
        request: AnalysisRequest,
    ) -> Result<PreparedAnalysis, String> {
        self.prepare_analysis_saving(request, |_| Ok(()))
    }

    pub(crate) fn prepare_analysis_saving(
        &mut self,
        request: AnalysisRequest,
        save_loop_gain: impl FnOnce(bool) -> Result<(), String>,
    ) -> Result<PreparedAnalysis, String> {
        if matches!(request, AnalysisRequest::Repeat) {
            if self.series.repeat.is_some() {
                return Err(
                    "Open the Fourier Series dialog to repeat the previous analysis".into(),
                );
            }
            if self.spectrum.repeat {
                return Err(
                    "Open the Frequency Spectrum dialog to repeat the previous analysis".into(),
                );
            }
            return self.prepare_captured_analysis(
                self.repeat_request()
                    .cloned()
                    .ok_or("No previous simulation request is available")?,
            );
        }
        self.collect_model_options(&request, save_loop_gain)?;
        if let AnalysisRequest::Transient { settings } = request {
            return self.prepare_request(self.transient_request(&settings), Some(settings), true);
        }
        self.prepare_request(request, None, true)
    }

    /// Batch and Interactive already captured the effective integration choice.
    /// Retaining it as a dialog edit would turn an inherited value into an override.
    pub(crate) fn prepare_captured_analysis(
        &mut self,
        request: AnalysisRequest,
    ) -> Result<PreparedAnalysis, String> {
        self.prepare_request(request, None, false)
    }

    /// Batch frames have their own settings. Publishing the AC result must
    /// not edit the native sweep record beneath subsequent frames.
    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn prepare_batch_analysis(
        &mut self,
        request: AnalysisRequest,
    ) -> Result<PreparedAnalysis, String> {
        let mut prepared = self.prepare_captured_analysis(request)?;
        if let Some(transfer) = &mut prepared.native_transfer {
            transfer.edit = None;
        }
        Ok(prepared)
    }

    pub(super) fn transient_request(&self, selected: &TransientSettings) -> AnalysisRequest {
        let mut settings = selected.clone();
        settings.integration = settings.integration.or(self.default_integration);
        AnalysisRequest::Transient { settings }
    }

    fn prepare_request(
        &mut self,
        request: AnalysisRequest,
        selected_transient: Option<TransientSettings>,
        from_dialog: bool,
    ) -> Result<PreparedAnalysis, String> {
        if self.sheet.document().has_spice_command_data() {
            return Err(tiara_circuit::spice_commands::PROCESSING_UNSUPPORTED.to_owned());
        }
        crate::analysis_parameters::check_run(
            self.sheet.document(),
            self.native_file,
            matches!(
                request,
                AnalysisRequest::Transient { .. } | AnalysisRequest::SteadyState { .. }
            ),
        )?;
        if matches!(
            request,
            AnalysisRequest::DcTable | AnalysisRequest::AcTable { .. }
        ) {
            let (plan, title) = self.plan_for_request(&request)?;
            let mut prepared = self.prepare_plan(plan, title)?;
            prepared.result_table = true;
            return Ok(prepared);
        }
        if let AnalysisRequest::SteadyState { settings } = request {
            return self.prepare_steady_state(settings);
        }
        if let AnalysisRequest::Frequency { settings } = request {
            return self.prepare_frequency(settings);
        }
        if matches!(request, AnalysisRequest::AcPhasor) {
            return self.prepare_phasor(None);
        }
        if let AnalysisRequest::AcTimeFunction { cycles } = request {
            return self.prepare_phasor(Some(cycles));
        }
        if let Some(prepared) =
            self.regulator_request(&request, selected_transient.as_ref(), from_dialog)?
        {
            return Ok(prepared);
        }
        if let (true, AnalysisRequest::AcTransfer { settings }) = (self.native_file, &request) {
            return self.prepare_native_transfer(settings);
        }
        if self.native_file
            && !matches!(
                &request,
                AnalysisRequest::OperatingPoint
                    | AnalysisRequest::DcTransfer { .. }
                    | AnalysisRequest::Transient { .. }
                    | AnalysisRequest::Noise { .. }
                    | AnalysisRequest::AcNodal { .. }
            )
        {
            return Err(NATIVE_ANALYSES.into());
        }
        let (plan, title) = self.plan_for_request(&request)?;
        if self.native_file && matches!(&plan, Plan::Noise(..)) {
            return Ok(self.capture_plan(plan, title, Netlist::default()));
        }
        if matches!(&plan, Plan::AcNodal { .. }) {
            return self.prepare_plan(plan, title);
        }
        if self.native_file {
            let native_transient = if let AnalysisRequest::Transient { settings } = &request {
                Some(NativeTransientRun::prepare(
                    self.sheet.document(),
                    settings,
                    selected_transient.as_ref(),
                )?)
            } else {
                None
            };
            let mut prepared = self.prepare_plan(plan, title)?;
            if matches!(
                request,
                AnalysisRequest::OperatingPoint | AnalysisRequest::DcTransfer { .. }
            ) {
                if from_dialog {
                    self.retain_draft_analysis_settings(&request);
                }
                self.remember_analysis_request(request);
            }
            prepared.native_transient = native_transient;
            return Ok(prepared);
        }
        if let Some(selected) = selected_transient {
            self.analysis_settings.transient = selected;
        } else if from_dialog {
            self.retain_draft_analysis_settings(&request);
        }
        self.remember_analysis_request(request);
        self.prepare_plan(plan, title)
    }

    fn plan_for_request(&self, request: &AnalysisRequest) -> Result<(Plan, &'static str), String> {
        Ok(match request {
            AnalysisRequest::DcTable => (
                Plan::Single(Analysis::OperatingPoint),
                "Table of DC results",
            ),
            AnalysisRequest::OperatingPoint => {
                (Plan::Single(Analysis::OperatingPoint), "DC operating point")
            }
            AnalysisRequest::DcTransfer { settings } => {
                (self.dc_plan(settings)?, "DC Transfer Characteristic")
            }
            AnalysisRequest::Transient { settings } => {
                let mut timing = settings.clone();
                if self.native_file && settings.use_switch_model {
                    if self.native_switch_mode()? != Some(true) {
                        return Err(
                            "Use switch model requires an active native TR_Mode selector.".into(),
                        );
                    }
                    // The native compiler resolves the property in element
                    // expressions. It is not a solver time-grid option.
                    timing.use_switch_model = false;
                }
                (
                    Plan::transient(&timing, self.sheet.document(), self.native_file)?,
                    "Transient Analysis",
                )
            }
            AnalysisRequest::AcTransfer { settings } => (
                Plan::Ac(AcSweep::draft(settings)?, settings.clone()),
                "AC Transfer Characteristic",
            ),
            AnalysisRequest::AcNodal { frequency } | AnalysisRequest::AcTable { frequency } => (
                Plan::AcNodal {
                    analysis: if self.native_file {
                        single_ac_point(schematic_frequency(frequency, true)?)
                    } else {
                        ac_nodal_request(frequency)?
                    },
                    frequency: frequency.trim().to_owned(),
                },
                if matches!(request, AnalysisRequest::AcTable { .. }) {
                    "Table of AC results"
                } else {
                    "AC Nodal Voltages"
                },
            ),
            AnalysisRequest::Noise { settings } => (
                Plan::Noise(
                    PreparedNoise::from_editor(self.sheet.document(), settings, self.native_file)?,
                    settings.clone(),
                ),
                "Noise Analysis",
            ),
            AnalysisRequest::Temperature { settings } => {
                (Plan::Single(settings.request()?), "Temperature Analysis")
            }
            AnalysisRequest::Repeat
            | AnalysisRequest::SteadyState { .. }
            | AnalysisRequest::AcPhasor
            | AnalysisRequest::Frequency { .. }
            | AnalysisRequest::AcTimeFunction { .. } => {
                return Err("No previous simulation request is available".into());
            }
        })
    }

    fn dc_plan(&self, settings: &DcTransferSettings) -> Result<Plan, String> {
        let document = self.sheet.document();
        let sweep = settings.schematic_request(&self.analysis_sources(), self.native_file)?;
        Ok(Plan::Dc(
            dc_sweep::CommandRequest::from_schematic(sweep, document)?,
            spice_netlist::output_markers(document)?,
        ))
    }

    fn retain_draft_analysis_settings(&mut self, request: &AnalysisRequest) {
        match request {
            AnalysisRequest::DcTransfer { settings } => {
                self.analysis_settings.dc_transfer = settings.clone();
            }
            AnalysisRequest::AcTransfer { settings } => {
                self.analysis_settings.ac_transfer = settings.clone();
            }
            AnalysisRequest::Noise { settings } => {
                self.analysis_settings.noise = settings.clone();
            }
            AnalysisRequest::Temperature { settings } => {
                self.analysis_settings.temperature = settings.clone();
            }
            AnalysisRequest::OperatingPoint
            | AnalysisRequest::DcTable
            | AnalysisRequest::AcTable { .. }
            | AnalysisRequest::Transient { .. }
            | AnalysisRequest::AcNodal { .. }
            | AnalysisRequest::AcPhasor
            | AnalysisRequest::Frequency { .. }
            | AnalysisRequest::AcTimeFunction { .. }
            | AnalysisRequest::Repeat
            | AnalysisRequest::SteadyState { .. } => {}
        }
    }

    fn remember_analysis_request(&mut self, request: AnalysisRequest) {
        self.symbolic.repeat = None;
        self.last_request = Some(request);
        self.digital_repeat = None;
        self.series.repeat = None;
        self.spectrum.repeat = false;
    }

    /// Supplies validated selected analysis groups to the export converter.
    /// This does not run a solver, change repeat state, or choose a dialect.
    /// # Errors
    /// Refuses unavailable native settings and invalid selected settings. An
    /// unselected group does not need an input source or a valid request.
    pub fn prepare_export_analyses(
        &self,
        selection: AnalysisSelection,
    ) -> Result<PreparedExportAnalyses, String> {
        if self.native_file && selection.mask() != 0 {
            return Err("Native analysis settings are not decoded for SPICE export yet.".into());
        }
        Ok(PreparedExportAnalyses {
            source: DocumentContext::capture(self),
            settings: self.analysis_settings.clone(),
            selection,
            transient: selection
                .contains(AnalysisKind::Transient)
                .then(|| {
                    spice_netlist::draft_transient_request(
                        self.sheet.document(),
                        self.analysis_settings.transient.request()?,
                    )
                })
                .transpose()?,
            dc_transfer: selection
                .contains(AnalysisKind::DcTransfer)
                .then(|| {
                    self.analysis_settings
                        .dc_transfer
                        .request(&spice_netlist::independent_sources(self.sheet.document()))
                })
                .transpose()?,
            ac_transfer: selection
                .contains(AnalysisKind::AcTransfer)
                .then(|| self.analysis_settings.ac_transfer.request())
                .transpose()?,
        })
    }

    /// # Errors
    /// Refuses a changed source/scope or changed selected analysis settings.
    /// An update to an unselected group does not change this prepared export.
    pub fn validate_export_analyses(
        &self,
        prepared: &PreparedExportAnalyses,
    ) -> Result<(), String> {
        if !prepared.source.is_current(self) {
            return Err("The circuit or scope changed during export preparation.".into());
        }
        if !self.export_settings_match(&prepared.settings, prepared.selection) {
            return Err("Selected analysis settings changed during export preparation.".into());
        }
        Ok(())
    }

    pub(super) fn export_settings_match(
        &self,
        saved: &AnalysisSettings,
        selected: AnalysisSelection,
    ) -> bool {
        let current = &self.analysis_settings;
        (!selected.contains(AnalysisKind::Transient) || current.transient == saved.transient)
            && (!selected.contains(AnalysisKind::DcTransfer)
                || current.dc_transfer == saved.dc_transfer)
            && (!selected.contains(AnalysisKind::AcTransfer)
                || current.ac_transfer == saved.ac_transfer)
    }

    pub(super) fn prepare_fourier_transient(
        &self,
        analysis: Analysis,
    ) -> Result<PreparedAnalysis, String> {
        if self.sheet.document().has_spice_command_data() {
            return Err(tiara_circuit::spice_commands::PROCESSING_UNSUPPORTED.to_owned());
        }
        crate::analysis_parameters::check_run(self.sheet.document(), self.native_file, true)?;
        self.prepare_plan(Plan::Single(analysis), "Fourier source transient")
    }

    fn prepare_plan(
        &self,
        mut plan: Plan,
        title: &'static str,
    ) -> Result<PreparedAnalysis, String> {
        let netlist = if self.native_file {
            let document = self.sheet.document();
            // Fourier requests need one transient, not a family of waveforms.
            if let Plan::Single(analysis @ Analysis::OperatingPoint)
            | Plan::Transient { analysis, .. }
            | Plan::AcNodal { analysis, .. } = &mut plan
                && let Some(cases) = spice_netlist::native_stepped_analysis(
                    document,
                    "TIARA circuit",
                    analysis,
                    self.path.as_deref().and_then(Path::parent),
                )?
            {
                // Every case carries the same saved integration ceiling.
                let request = cases
                    .first()
                    .and_then(|(_, deck)| deck.asking.as_ref())
                    .ok_or("Saved Parameter stepping produced no analysis request.")?;
                analysis.clone_from(request);
                let mut prepared = self.capture_plan(plan, title, Netlist::default());
                prepared.native_cases = Some(cases);
                return Ok(prepared);
            }
            match &mut plan {
                Plan::Single(Analysis::OperatingPoint) | Plan::Dc(..) => {
                    spice_netlist::native_operating_point(document, "TIARA circuit")?
                }
                Plan::Transient { analysis, .. }
                | Plan::Single(analysis @ Analysis::TransientConfigured { .. }) => {
                    let deck = spice_netlist::native_transient_in(
                        document,
                        "TIARA circuit",
                        analysis.clone(),
                        self.path.as_deref().and_then(Path::parent),
                    )?;
                    if let Some(request) = &deck.asking {
                        analysis.clone_from(request);
                    }
                    deck
                }
                Plan::AcNodal { analysis, .. } => {
                    spice_netlist::native_ac(document, "TIARA circuit", analysis.clone())?
                }
                _ => return Err(NATIVE_ANALYSES.into()),
            }
        } else if matches!(plan, Plan::Noise(..)) {
            // Noise has already resolved its probes and captured the netlist.
            Netlist::default()
        } else {
            let document = self.sheet.document();
            if let Plan::Transient { analysis, .. }
            | Plan::Single(analysis @ Analysis::TransientConfigured { .. }) = &mut plan
            {
                *analysis = spice_netlist::draft_transient_request(document, analysis.clone())?;
            }
            spice_netlist::of(document, "TIARA circuit")
        };
        if !netlist.wanting.is_empty() {
            return Err(netlist.wanting.join("\n"));
        }
        Ok(self.capture_plan(plan, title, netlist))
    }

    fn prepare_native_transfer(
        &self,
        settings: &AcTransferSettings,
    ) -> Result<PreparedAnalysis, String> {
        let request = settings.native_request()?;
        let document = self.sheet.document();
        let (netlist, input, outputs, stepped) = if let Some(steps) =
            spice_netlist::native_stepped_transfer(document, "TIARA circuit", &request.analysis)?
        {
            (
                Netlist::default(),
                steps.input,
                steps.outputs,
                Some(parameter_steps::SteppedRun {
                    cases: steps.cases,
                    separate: steps.separate,
                }),
            )
        } else {
            let transfer = spice_netlist::native_voltage_transfer(
                document,
                "TIARA circuit",
                request.analysis.clone(),
            )?;
            (transfer.netlist, transfer.input, transfer.outputs, None)
        };
        let edit =
            schematic_file::prepare_ac_transfer_setup(document, request.setup, &settings.diagrams)?;
        let mut prepared = self.capture_plan(
            Plan::Ac(AcSweep::Directive(request.analysis), settings.clone()),
            "AC Transfer Characteristic",
            netlist,
        );
        prepared.native_transfer = Some(NativeTransferRun {
            input,
            outputs,
            logarithmic_grid: request.logarithmic_grid,
            edit,
            stepped,
        });
        Ok(prepared)
    }

    fn prepare_phasor(&self, cycles: Option<u32>) -> Result<PreparedAnalysis, String> {
        if cycles.is_some_and(|n| !(1..=100).contains(&n)) {
            return Err("Choose 1 to 100 complete cycles.".into());
        }
        let title = if cycles.is_some() {
            "AC Time Function"
        } else {
            "Phasor Diagram"
        };
        let document = self.sheet.document();
        let (netlist, frequency) = if self.native_file {
            let frequency = spice_netlist::native_phasor_frequency(document)?;
            let analysis = single_ac_point(frequency);
            (
                spice_netlist::native_ac(document, "TIARA circuit", analysis)?,
                frequency,
            )
        } else {
            let mut netlist = spice_netlist::of(document, "TIARA circuit");
            if !netlist.wanting.is_empty() {
                return Err(netlist.wanting.join("\n"));
            }
            let frequency = ac_solver::prepare_harmonic_sources(&mut netlist)?;
            (netlist, frequency)
        };
        let meters = spice_netlist::phasor_meters(document)?;
        if meters.is_empty() {
            return Err(format!(
                "{title} needs an output marker, voltage pin, or AC meter."
            ));
        }
        let plan = Plan::AcPhasor {
            analysis: single_ac_point(frequency),
            frequency,
            meters,
            cycles,
        };
        Ok(self.capture_plan(plan, title, netlist))
    }

    fn capture_plan(&self, plan: Plan, title: &'static str, netlist: Netlist) -> PreparedAnalysis {
        let impedance_ports = if matches!(
            plan,
            Plan::Single(Analysis::OperatingPoint) | Plan::AcNodal { .. }
        ) {
            spice_netlist::impedance_ports(self.sheet.document())
        } else {
            Vec::new()
        };
        PreparedAnalysis {
            source: DocumentContext::capture(self),
            result_table: false,
            netlist,
            native_cases: None,
            impedance_ports,
            ac_base_function: AcBaseFunction::default(),
            plan,
            title,
            native_transient: None,
            native_transfer: None,
        }
    }

    /// Publishes a complete result only while its source circuit is still current.
    /// # Errors
    /// A changed source keeps the previous successful result intact.
    pub fn finish_analysis(
        &mut self,
        prepared: &PreparedAnalysis,
        result: AnalysisRun,
    ) -> Result<AnalysisRun, String> {
        self.finish_analysis_pages(prepared, prepared.process_curves(result))?
            .ok_or_else(|| "No result was produced.".into())
    }

    /// Publishes an entire analysis result set against its original source.
    ///
    /// # Errors
    /// Rejects a changed circuit or a duplicate result page before publication.
    pub fn finish_analysis_pages(
        &mut self,
        prepared: &PreparedAnalysis,
        pages: Vec<AnalysisRun>,
    ) -> Result<Option<AnalysisRun>, String> {
        if !prepared.source_is_current(self) {
            return Err("The circuit changed during analysis. Run the analysis again.".into());
        }
        let Some(last) = pages.last() else {
            return Ok(None);
        };
        let id = last.id.clone();
        let bind = !last.processing.absent();
        self.result_pages.publish_batch(pages)?;
        self.accept_analysis_setup(prepared);
        if bind {
            self.result_pages
                .bind_formulas(&id, DocumentContext::capture(self));
        }
        self.set_nodal_probe(prepared, &id);
        Ok(self.result_pages.current().cloned())
    }

    fn accept_analysis_setup(&mut self, prepared: &PreparedAnalysis) {
        if let Some(run) = &prepared.native_transient {
            if let Some(edit) = &run.edit {
                edit.apply(&mut self.sheet);
            }
            self.analysis_repeat_scope = Some(self.sheet.scope_path());
            self.remember_analysis_request(AnalysisRequest::Transient {
                settings: run.settings.clone(),
            });
        }
        if let Plan::AcNodal { frequency, .. } = &prepared.plan {
            self.last_ac_nodal_frequency = Some(frequency.clone());
            self.analysis_repeat_scope = Some(self.sheet.scope_path());
            self.remember_analysis_request(if prepared.result_table {
                AnalysisRequest::AcTable {
                    frequency: frequency.clone(),
                }
            } else {
                AnalysisRequest::AcNodal {
                    frequency: frequency.clone(),
                }
            });
        } else if prepared.result_table {
            self.analysis_repeat_scope = Some(self.sheet.scope_path());
            self.remember_analysis_request(AnalysisRequest::DcTable);
        }
        if let (Some(run), Plan::Ac(_, settings)) = (&prepared.native_transfer, &prepared.plan) {
            if let Some(edit) = &run.edit {
                edit.apply(&mut self.sheet);
            }
            self.analysis_repeat_scope = Some(self.sheet.scope_path());
            self.remember_analysis_request(AnalysisRequest::AcTransfer {
                settings: settings.clone(),
            });
        }
        if self.native_file
            && let Plan::Noise(_, settings) = &prepared.plan
        {
            self.analysis_repeat_scope = Some(self.sheet.scope_path());
            self.remember_analysis_request(AnalysisRequest::Noise {
                settings: settings.clone(),
            });
        }
        if let Plan::Steady(run) = &prepared.plan {
            self.analysis_repeat_scope = Some(self.sheet.scope_path());
            self.remember_analysis_request(AnalysisRequest::SteadyState {
                settings: run.draft.clone(),
            });
        }
        if let Plan::Frequency(settings) = &prepared.plan {
            self.analysis_repeat_scope = Some(self.sheet.scope_path());
            self.remember_analysis_request(AnalysisRequest::Frequency {
                settings: settings.clone(),
            });
        }
        if let Plan::AcPhasor { cycles, .. } = prepared.plan {
            self.analysis_repeat_scope = Some(self.sheet.scope_path());
            self.remember_analysis_request(cycles.map_or(AnalysisRequest::AcPhasor, |cycles| {
                AnalysisRequest::AcTimeFunction { cycles }
            }));
        }
    }

    fn set_nodal_probe(&mut self, prepared: &PreparedAnalysis, id: &str) {
        use super::nodal_probe::{AcNodalProbe, NodalProbeSource, ProbeKind};

        let kind = match prepared.plan {
            Plan::Single(Analysis::OperatingPoint) => ProbeKind::Dc,
            Plan::AcNodal { .. } => ProbeKind::Ac(AcNodalProbe {
                basis: prepared.ac_base_function,
                reference: ac_solver::single_ac_reference(&prepared.netlist).map(
                    |(name, phase)| {
                        (
                            name.to_owned(),
                            phase + prepared.ac_base_function.cosine_offset(),
                        )
                    },
                ),
            }),
            _ => return,
        };
        self.nodal_probe = Some(NodalProbeSource::new(self, id, kind));
    }
}

fn native_setup(settings: &TransientSettings) -> Result<TransientSetup, String> {
    Ok(TransientSetup {
        start: schematic_value("Start display", &settings.start_display, true)?,
        stop: schematic_value("End display", &settings.end_display, true)?,
        initial_state: match settings.starting_point {
            StartingPoint::CalculateOperatingPoint => SavedTransientInitialState::OperatingPoint,
            StartingPoint::UseInitialConditions => SavedTransientInitialState::SavedConditions,
            StartingPoint::ZeroInitialValues => SavedTransientInitialState::Zero,
        },
        draw_excitation: settings.draw_excitation,
        integration: settings.integration,
    })
}

pub(super) fn display_exact_value(value: f64) -> String {
    let mut display = format_display_value(value, 12);
    if display.ends_with('M') {
        display.pop();
        display.push_str("meg");
    }
    if expression::evaluate(&display).is_ok_and(|parsed| parsed.to_bits() == value.to_bits()) {
        display
    } else {
        format!("{value:e}")
    }
}

pub(super) fn single_ac_point(frequency: f64) -> Analysis {
    let display = display_exact_value(frequency);
    Analysis::Ac {
        sweep: Sweep::Linear,
        points: 1,
        from: display.clone(),
        to: display,
    }
}

impl PreparedAnalysis {
    #[cfg(feature = "desktop")]
    pub(crate) const fn is_sweep(&self) -> bool {
        matches!(
            self.plan,
            Plan::Ac(..)
                | Plan::Dc(..)
                | Plan::DcCommand(_)
                | Plan::Single(Analysis::Ac { .. } | Analysis::DcSweep { .. })
        )
    }

    /// Captures the editor's presentation preference for this AC nodal run.
    #[must_use]
    pub const fn with_ac_base_function(mut self, basis: AcBaseFunction) -> Self {
        self.ac_base_function = basis;
        self
    }

    pub(super) fn source_is_current(&self, editor: &Editor) -> bool {
        self.source.is_current(editor)
    }
    /// Executes existing core solvers, then an installed external engine if needed.
    /// # Errors
    /// Refuses failed, partial, non-finite or excessive results by name.
    pub fn execute(&self) -> Result<AnalysisRun, String> {
        if self.native_cases.is_some() {
            return Err(
                "Collect Parameter stepping cases with the multi-page execution path.".into(),
            );
        }
        if let Some((transfer, steps, settings)) = self.parameter_steps() {
            if steps.separate {
                return Err(
                    "Collect separate Parameter stepping cases with the multi-page execution path."
                        .into(),
                );
            }
            return parameter_steps::execute(transfer, steps, settings, self.title)?
                .pop()
                .ok_or_else(|| "Saved Parameter stepping produced no cases.".to_owned());
        }
        let mut simulator: Option<Option<Simulator>> = None;
        self.execute_with_fallback(|netlist, why| {
            let found = simulator.get_or_insert_with(Simulator::found);
            external_table(netlist, why, found.as_ref())
        })
    }

    /// Executes the plan and returns all selected result pages in display order.
    ///
    /// # Errors
    /// Reports solver, data and projection errors before any page is published.
    pub fn execute_pages(&self) -> Result<Vec<AnalysisRun>, String> {
        if let Some(cases) = &self.native_cases {
            let mut simulator = None;
            return self.execute_cases(cases, |deck, why| {
                let found = simulator.get_or_insert_with(Simulator::found);
                external_table(deck, why, found.as_ref())
            });
        }
        if let Some((transfer, steps, settings)) = self.parameter_steps() {
            return parameter_steps::execute(transfer, steps, settings, self.title);
        }
        if let Plan::Noise(prepared, settings) = &self.plan {
            return super::noise_analysis::result_pages(prepared, settings);
        }
        self.execute().map(|run| self.process_curves(run))
    }

    fn process_curves(&self, mut run: AnalysisRun) -> Vec<AnalysisRun> {
        if !run.processing.absent() {
            return vec![run];
        }
        // Only a solver plan can establish the physical units of H(...) and
        // distinguish paired phasors from other frequency-domain tables.
        match &self.plan {
            Plan::Transient { .. } | Plan::Dc(..) => {}
            Plan::Ac(_, sweep) => run.processing.ac_source(
                &run.table,
                "frequency".into(),
                "",
                sweep.sweep_type == Spacing::Logarithmic,
            ),
            Plan::Frequency(request) => {
                let (key, unit, sweep) = match &**request {
                    FrequencyRequest::Multisine(settings) => {
                        ("multisine".into(), "", &settings.sweep)
                    }
                    FrequencyRequest::Network {
                        analyzer,
                        mode,
                        entry,
                        sweep,
                        smith: false,
                        ..
                    } => (
                        format!("network:{analyzer}:{mode:?}:{entry}"),
                        mode.unit(*entry),
                        sweep,
                    ),
                    FrequencyRequest::Network { smith: true, .. } => return vec![run],
                };
                run.processing.ac_source(
                    &run.table,
                    key,
                    unit,
                    sweep.sweep_type == Spacing::Logarithmic,
                );
            }
            _ => return vec![run],
        }
        if !super::post_processor::eligible(&run) {
            return vec![run];
        }
        let curves = self
            .source
            .document()
            .saved_curves(run.processing.key(run.domain));
        super::post_processor::replay(run, curves)
    }

    fn parameter_steps(
        &self,
    ) -> Option<(
        &NativeTransferRun,
        &parameter_steps::SteppedRun,
        &AcTransferSettings,
    )> {
        let Plan::Ac(_, settings) = &self.plan else {
            return None;
        };
        let transfer = self.native_transfer.as_ref()?;
        Some((transfer, transfer.stepped.as_ref()?, settings))
    }

    pub(super) fn execute_with_fallback(
        &self,
        fallback: impl FnMut(&Netlist, &str) -> Result<Table, String>,
    ) -> Result<AnalysisRun, String> {
        self.execute_deck(&self.netlist, fallback)
    }

    fn nodal_frequency(&self) -> Result<Option<f64>, String> {
        let frequency = match &self.plan {
            // `frequency` retains authored text for Repeat. The directive
            // already contains the resolved frequency in SPICE syntax.
            Plan::AcNodal {
                analysis: Analysis::Ac { from, .. },
                ..
            } => Some(value(from)?),
            Plan::AcPhasor { frequency, .. } => Some(*frequency),
            _ => None,
        };
        Ok(frequency)
    }

    fn normalize_solution(
        &self,
        deck: &Netlist,
        table: Table,
        nodal: &mut NodalSamples,
        frequency: Option<f64>,
        external: bool,
    ) -> Result<(Table, Option<String>), String> {
        validate_table(&table)?;
        let Some(hertz) = frequency else {
            return Ok((table, None));
        };
        let (mut voltages, mut currents) = split_ac_nodal_samples(table)?;
        if self.result_table {
            self.complete_currents(deck, &voltages, &mut currents, frequency, external)?;
        }
        let summary = present_ac_nodal(&mut voltages, &mut currents, hertz, self.ac_base_function)?;
        nodal.currents = currents;
        Ok((voltages, Some(summary)))
    }

    fn execute_deck(
        &self,
        deck: &Netlist,
        fallback: impl FnMut(&Netlist, &str) -> Result<Table, String>,
    ) -> Result<AnalysisRun, String> {
        if let Plan::Frequency(settings) = &self.plan {
            return self.frequency_result(settings);
        }
        let frequency = self.nodal_frequency()?;
        let mut nodal = self.measure_impedances(deck, frequency);
        let TableAttempt {
            result,
            dc_width,
            external,
            voltage_solution_unavailable,
        } = self.solve_table(deck, frequency, fallback);
        let result = result.and_then(|table| {
            self.normalize_solution(deck, table, &mut nodal, frequency, external)
        });
        let (mut table, nodal_summary) = match result {
            Ok(projected) => projected,
            Err(error)
                if voltage_solution_unavailable
                    && !self.result_table
                    && !matches!(
                        self.plan,
                        Plan::AcPhasor {
                            cycles: Some(_),
                            ..
                        }
                    )
                    && nodal.impedances.values().any(Result::is_ok) =>
            {
                return Ok(self.impedance_only(frequency, nodal, &error));
            }
            Err(error) => return Err(error),
        };
        let speaker_audio = self.add_transient_curves(deck, &mut table, external)?;
        let (plots, summary) = if let Some(summary) = nodal_summary {
            (Some(Vec::new()), summary)
        } else if let Plan::Ac(_, settings) = &self.plan {
            if let Some(probes) = &self.native_transfer {
                table = ac_solver::voltage_transfer(&table, &probes.input, &probes.outputs)?;
            }
            (
                Some(ac_response::plots(&table, settings)?),
                run_results::described(&table),
            )
        } else {
            if matches!(self.plan, Plan::Single(Analysis::OperatingPoint)) {
                nodal.record_dc_sources(self.source.document(), deck, &mut table, external)?;
            }
            (None, run_results::described(&table))
        };
        if self.result_table {
            if frequency.is_none() {
                self.complete_currents(deck, &table, &mut nodal.currents, None, external)?;
            }
            nodal.table = Some(self.nodal_report(deck, &table, &nodal.currents, frequency)?);
        }
        let run = AnalysisRun {
            curve_groups: self.curve_groups(&table.columns),
            output_groups: self.output_groups(dc_width, table.columns.len() - 1),
            id: next_result_id(),
            sample_revision: None,
            processing: crate::editor::post_processor::Page::default(),
            archive: None,
            fourier_series: None,
            noise: None,
            phasor_diagram: None,
            speaker_audio,
            nodal,
            curve_width: 0,
            title: self.title.into(),
            engine: if external {
                "External simulator"
            } else {
                "Built-in solver"
            },
            summary,
            domain: match &self.plan {
                Plan::Single(Analysis::OperatingPoint) => "point",
                Plan::Transient { .. }
                | Plan::Steady(_)
                | Plan::Single(Analysis::TransientConfigured { .. }) => "time",
                Plan::Ac(..) | Plan::AcNodal { .. } | Plan::AcPhasor { .. } => "frequency",
                _ => "sweep",
            },
            plots: if self.result_table {
                Some(Vec::new())
            } else {
                plots
            },
            table: RunTable {
                columns: table.columns,
                rows: table.rows,
            },
        };
        self.project_phasor(run, deck)
    }

    fn project_phasor(&self, run: AnalysisRun, deck: &Netlist) -> Result<AnalysisRun, String> {
        if let Plan::AcPhasor {
            frequency,
            meters,
            cycles,
            ..
        } = &self.plan
        {
            let projected = phasor_diagram::project(
                run,
                self.source.circuit(),
                deck,
                meters,
                *frequency,
                self.ac_base_function,
            )?;
            return match cycles {
                Some(n) => phasor_diagram::time_function(projected, *n),
                None => Ok(projected),
            };
        }
        Ok(run)
    }

    fn output_groups(&self, dc_width: usize, count: usize) -> Vec<Vec<usize>> {
        match &self.plan {
            Plan::Dc(_, outputs) => curve_groups::separate_outputs(outputs, dc_width, count),
            Plan::DcCommand(request) => {
                curve_groups::separate_outputs(&[], count / request.family_count(), count)
            }
            Plan::Ac(..) => self
                .native_transfer
                .as_ref()
                .map_or_else(Vec::new, |transfer| {
                    let width = transfer.outputs.len();
                    curve_groups::separate_outputs(&transfer.outputs, width, width)
                }),
            _ => Vec::new(),
        }
    }

    fn curve_groups(&self, columns: &[String]) -> Vec<Vec<usize>> {
        match &self.plan {
            Plan::Dc(_, outputs) => curve_groups::families(outputs, columns.len() - 1),
            Plan::Transient { outputs, .. } => curve_groups::transient(outputs, &columns[1..]),
            Plan::Steady(run) => curve_groups::transient(&run.outputs, &columns[1..]),
            Plan::Ac(..) => self
                .native_transfer
                .as_ref()
                .map_or_else(Vec::new, |transfer| {
                    curve_groups::families(&transfer.outputs, transfer.outputs.len())
                }),
            _ => Vec::new(),
        }
    }

    fn add_transient_curves(
        &self,
        deck: &Netlist,
        table: &mut Table,
        external: bool,
    ) -> Result<Option<SpeakerAudio>, String> {
        if let Plan::Steady(run) = &self.plan {
            output_voltages::measure(table, &run.outputs, output_voltages::Traces::KeepNodes)?;
        }
        if let Plan::Transient { outputs, .. } = &self.plan {
            output_voltages::measure(table, outputs, output_voltages::Traces::KeepNodes)?;
        }
        if let Plan::Transient {
            analysis: Analysis::TransientConfigured { initial_state, .. },
            draw_excitation: true,
            ..
        } = &self.plan
        {
            run_results::append_transient_excitation(
                deck,
                table,
                (!external).then_some(*initial_state),
            )?;
        }
        if let Some(native) = &self.native_transient
            && !native.speakers.is_empty()
        {
            let first = table.columns.len();
            append_speaker_voltages(table, &native.speakers)?;
            return Ok(Some(SpeakerAudio::transient(first, &native.speakers)));
        }
        Ok(None)
    }

    fn solve_table(
        &self,
        deck: &Netlist,
        frequency: Option<f64>,
        mut fallback: impl FnMut(&Netlist, &str) -> Result<Table, String>,
    ) -> TableAttempt {
        if let Some(grid) = self
            .native_transfer
            .as_ref()
            .and_then(|run| run.logarithmic_grid.as_deref())
        {
            return ac_grid::solve(deck, grid, &std::cell::OnceCell::new());
        }
        let mut external = false;
        let mut voltage_solution_unavailable = false;
        let mut solve = |netlist: &Netlist| {
            if tiara_simulation::parallel::cancelled() {
                return Err(tiara_simulation::parallel::Cancelled.into());
            }
            let nodal_result = match self.plan {
                Plan::AcNodal { .. } | Plan::AcPhasor { .. } => {
                    frequency.map(|f| ac_solver::ac_nodal(netlist, f))
                }
                Plan::Single(Analysis::OperatingPoint) if self.result_table => {
                    Some(dc_solver::operating_point_with_currents(netlist))
                }
                Plan::Single(Analysis::OperatingPoint) => Some(dc_solver::operating_point(netlist)),
                _ => None,
            };
            // A floating meter has a measurable impedance but no absolute
            // voltage reference. An external solver may choose an arbitrary one.
            if matches!(nodal_result, Some(Err(dc_solver::Error::NoGround)))
                && !self.impedance_ports.is_empty()
            {
                voltage_solution_unavailable = true;
                return Err(dc_solver::Error::NoGround.to_string());
            }
            if matches!(
                nodal_result,
                Some(Err(
                    dc_solver::Error::DoesNotSettle | dc_solver::Error::NoGround
                ))
            ) {
                voltage_solution_unavailable = true;
            }
            match nodal_result.unwrap_or_else(|| built_in(netlist)) {
                Ok(table) => Ok(table),
                Err(dc_solver::Error::Cancelled) => {
                    Err(tiara_simulation::parallel::Cancelled.into())
                }
                // A programmed generator has no external SPICE representation.
                // Preserve the actual error, including the failing time and line.
                Err(why) if netlist.programs.is_some() => Err(why.to_string()),
                Err(
                    dc_solver::Error::PwlDomain(reason)
                    | dc_solver::Error::ConflictingPresets(reason),
                ) => Err(reason),
                Err(why) => {
                    external = true;
                    fallback(netlist, &why.to_string())
                }
            }
        };
        let mut dc_width = 0;
        let result = match &self.plan {
            Plan::Single(analysis)
            | Plan::Transient { analysis, .. }
            | Plan::Ac(AcSweep::Directive(analysis), _)
            | Plan::AcNodal { analysis, .. }
            | Plan::AcPhasor { analysis, .. } => solve(&deck.clone().asking_for(analysis.clone())),
            // Resolve the original node columns before the sweep adds family
            // suffixes. Both built-in and external solutions take this path.
            Plan::Dc(request, outputs) => request.run_measured(deck, &mut solve, |table| {
                output_voltages::measure(table, outputs, output_voltages::Traces::OutputsOnly)?;
                // run_nested_grid verifies identical column identities for every family.
                dc_width = table.columns.len().saturating_sub(1);
                Ok(())
            }),
            Plan::DcCommand(request) if request.sweeps_temperature() || request.sweeps_models() => {
                external = true;
                let reason = if request.sweeps_models() {
                    "Model parameter sweeps require an external simulator"
                } else {
                    "Temperature sweeps require an external simulator"
                };
                request.run(deck, |netlist| fallback(netlist, reason))
            }
            Plan::DcCommand(request) => request.run(deck, &mut solve),
            Plan::Steady(run) => run.solver.solve(),
            Plan::Noise(..) | Plan::Frequency(..) => {
                Err("Collect Noise Analysis with the multi-page execution path.".into())
            }
            Plan::Ac(AcSweep::Grid(grid), _) => {
                return ac_grid::solve(deck, grid, &std::cell::OnceCell::new());
            }
        };
        TableAttempt {
            result,
            dc_width,
            external,
            voltage_solution_unavailable,
        }
    }

    fn measure_impedances(&self, deck: &Netlist, frequency: Option<f64>) -> NodalSamples {
        if self.impedance_ports.is_empty() {
            return NodalSamples::default();
        }
        let network = ImpedanceNetwork::from_netlist(deck, frequency);
        let impedances = self
            .impedance_ports
            .iter()
            .map(|(id, port)| {
                if frequency.is_none() && !port.supports_dc {
                    return (
                        *id,
                        Err(
                            "This impedance meter is open at DC. Use AC analysis or an ohmmeter."
                                .into(),
                        ),
                    );
                }
                let circuit = self.source.circuit();
                let result = network
                    .as_ref()
                    .map_err(ToString::to_string)
                    .and_then(|network| {
                        let connection = circuit.connect(
                            super::context::meter_channel(circuit, *id),
                            tiara_simulation::instrument::Port::Terminals(port.terminals.clone()),
                        )?;
                        circuit.nodal_impedance(network, &connection)
                    });
                (*id, result)
            })
            .collect();
        NodalSamples {
            impedances,
            ..NodalSamples::default()
        }
    }

    fn impedance_only(
        &self,
        frequency: Option<f64>,
        nodal: NodalSamples,
        why: &str,
    ) -> AnalysisRun {
        let table = RunTable {
            columns: frequency.iter().map(|_| "frequency".to_owned()).collect(),
            rows: frequency.iter().map(|hertz| vec![*hertz]).collect(),
        };
        let domain = if frequency.is_some() {
            "frequency"
        } else {
            "point"
        };
        AnalysisRun {
            curve_groups: Vec::new(),
            output_groups: Vec::new(),
            id: next_result_id(),
            sample_revision: None,
            processing: crate::editor::post_processor::Page::default(),
            curve_width: 0,
            title: self.title.into(),
            engine: "Built-in impedance solver",
            speaker_audio: None,
            summary: format!("Meter readings are available. Node voltages are unavailable: {why}"),
            domain,
            table,
            plots: None,
            archive: None,
            fourier_series: None,
            noise: None,
            phasor_diagram: None,
            nodal,
        }
    }
}

fn present_ac_nodal(
    table: &mut Table,
    currents: &mut NodalCurrents,
    expected: f64,
    basis: AcBaseFunction,
) -> Result<String, String> {
    let pairs = ac_response::column_pairs(&table.columns, &table.rows)?;
    let [row] = table.rows.as_mut_slice() else {
        return Err("AC nodal analysis requires exactly one frequency".into());
    };
    if (row[0] - expected).abs() > 8.0 * f64::EPSILON * expected {
        return Err("AC nodal analysis returned a different frequency than requested".into());
    }
    if basis == AcBaseFunction::Sine {
        for (magnitude, phase) in pairs {
            if row[magnitude] != 0.0 {
                row[phase] = super::nodal_probe::signed_phase(row[phase] + basis.cosine_offset());
            }
        }
        for (real, imaginary) in currents.values_mut() {
            (*real, *imaginary) = (-*imaginary, *real);
        }
    }
    Ok(format!(
        "{} Hz · Voltage [V RMS] · Phase [deg, {} basis]",
        display_exact_value(expected),
        basis.name(),
    ))
}

fn value(text: &str) -> Result<f64, String> {
    expression::evaluate(text).map_err(|_| format!("Invalid analysis value: {text}"))
}

pub(super) fn built_in(netlist: &Netlist) -> Result<Table, dc_solver::Error> {
    let parse = |text: &str| value(text).map_err(dc_solver::Error::Unreadable);
    match netlist.asking.as_ref() {
        Some(Analysis::OperatingPoint) => dc_solver::operating_point(netlist),
        Some(Analysis::Ac {
            sweep,
            points,
            from,
            to,
        }) => ac_solver::ac_sweep(netlist, *sweep, *points, parse(from)?, parse(to)?),
        Some(Analysis::DcSweep {
            source,
            from,
            to,
            step,
        }) => dc_solver::dc_sweep(netlist, source, parse(from)?, parse(to)?, parse(step)?),
        Some(Analysis::TransientConfigured {
            step,
            stop,
            start,
            max_step,
            initial_state,
            integration,
        }) => {
            let step = parse(step)?;
            let start = parse(start)?;
            if let Some(max_step) = max_step {
                return dc_solver::transient_with_ceiling(
                    netlist,
                    step,
                    start,
                    parse(stop)?,
                    parse(max_step)?,
                    *initial_state,
                    *integration,
                );
            }
            let mut table = dc_solver::transient_with_integration(
                netlist,
                step,
                parse(stop)?,
                *initial_state,
                *integration,
            )?;
            let first = step.mul_add(-1e-9, start);
            table
                .rows
                .retain(|row| row.first().is_some_and(|at| *at >= first));
            Ok(table)
        }
        _ => Err(dc_solver::Error::Beyond("This analysis".into())),
    }
}

pub(super) fn external_table(
    netlist: &Netlist,
    why: &str,
    simulator: Option<&Simulator>,
) -> Result<Table, String> {
    if tiara_simulation::parallel::cancelled() {
        return Err(tiara_simulation::parallel::Cancelled.into());
    }
    let Some(simulator) = simulator else {
        return Err(format!("{why}; no external simulator was found"));
    };
    let readiness = tiara_simulation::simulator::readiness(netlist, Some(simulator));
    if !readiness.can_run() {
        return Err(readiness.why_not().unwrap_or_default());
    }
    simulator.run(netlist).map_err(|error| error.to_string())
}

fn append_speaker_voltages(table: &mut Table, speakers: &[SpeakerOutput]) -> Result<(), String> {
    let column = |node: &str| {
        if node == spice_netlist::GROUND {
            return Ok(None);
        }
        let name = format!("V({node})");
        table
            .columns
            .iter()
            .position(|label| label.eq_ignore_ascii_case(&name))
            .map(Some)
            .ok_or_else(|| format!("Speaker output needs the missing voltage {name}."))
    };
    let terminals = speakers
        .iter()
        .map(|speaker| {
            let voltage = &speaker.voltage;
            Ok((column(&voltage.node)?, column(&voltage.reference)?))
        })
        .collect::<Result<Vec<_>, String>>()?;
    if table
        .columns
        .len()
        .saturating_add(speakers.len())
        .saturating_mul(table.rows.len())
        > run_results::MAX_TABLE_CELLS
    {
        return Err("The transient result has too many speaker samples.".into());
    }
    let mut names: BTreeSet<_> = table
        .columns
        .iter()
        .map(|name| name.to_ascii_uppercase())
        .collect();
    for speaker in speakers {
        let mut name = speaker.voltage.name.clone();
        let mut suffix = 2;
        while !names.insert(name.to_ascii_uppercase()) {
            name = format!("{} ({suffix})", speaker.voltage.name);
            suffix += 1;
        }
        table.columns.push(name);
    }
    for row in &mut table.rows {
        for &(node, reference) in &terminals {
            let volts = node.map_or(0.0, |col| row[col]) - reference.map_or(0.0, |col| row[col]);
            if !volts.is_finite() {
                return Err("The transient result contains a non-finite speaker voltage.".into());
            }
            row.push(volts);
        }
    }
    Ok(())
}

fn validate_table(table: &Table) -> Result<(), String> {
    if table.columns.is_empty()
        || table.rows.is_empty()
        || table
            .rows
            .len()
            .checked_mul(table.columns.len())
            .is_none_or(|cells| cells > run_results::MAX_TABLE_CELLS)
        || table
            .columns
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != table.columns.len()
        || table.rows.iter().any(|row| {
            row.len() != table.columns.len() || row.iter().any(|value| !value.is_finite())
        })
    {
        return Err(
            "The analysis returned an empty, incomplete, non-finite or excessive table".into(),
        );
    }
    Ok(())
}

#[cfg(test)]
#[path = "analysis_export_tests.rs"]
mod analysis_export_tests;
#[cfg(test)]
#[path = "analysis_tests.rs"]
mod analysis_tests;
