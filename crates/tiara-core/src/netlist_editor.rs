//! Recovered Netlist Editor domain state and typed host ports.
//!
//! The Rust standard library supplies file paths, recent-file ordering, and
//! owned state. Text editing, grouped undo, search, clipboard payloads, help,
//! and diagnostic navigation compose the existing `netlist_viewer` core.
//! Compilation uses the shared editable netlist compiler on the captured
//! text. Generation and source revision checks prevent stale requests from
//! binding to a different draft. Analysis publication uses `AnalysisResultManager`.

use std::path::{Path, PathBuf};

use crate::analysis_result_publishing::{AnalysisResultManager, AnalysisSeries};
use crate::netlist_viewer::{
    Diagnostic, DiagnosticNavigation, NetlistDocument, navigate_diagnostic,
};

mod analysis_run;
mod erc;
pub use analysis_run::AnalysisRun;
pub use erc::{EditorErcReport, EditorFinding};

pub const DEFAULT_FILE_NAME: &str = "noname.cir";
pub const HELP_CONTEXT_ID: u32 = 0x1195;
pub const PASTE_COMMAND_ID: u16 = 0x0302;
const RECENT_FILE_LIMIT: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetlistEditorDocument {
    pub editor: NetlistDocument,
    pub file_name: PathBuf,
    pub recent_files: Vec<PathBuf>,
    pub circuit_generation: u64,
    pub reset_generation: u64,
}

impl Default for NetlistEditorDocument {
    fn default() -> Self {
        Self {
            editor: NetlistDocument::default(),
            file_name: PathBuf::from(DEFAULT_FILE_NAME),
            recent_files: Vec::new(),
            circuit_generation: 0,
            reset_generation: 0,
        }
    }
}

impl NetlistEditorDocument {
    /// Shows a generated circuit netlist only when there is no unsaved draft.
    /// Generated text has no backing file. Its history and saved baseline must
    /// not refer to a document that was previously opened in this editor.
    /// Returns whether the generated source was adopted.
    pub fn show_netlist(&mut self, text: &str) -> bool {
        if self.editor.modified {
            return false;
        }
        self.editor.load(text.to_owned());
        self.editor.mark_saved();
        self.file_name = PathBuf::from(DEFAULT_FILE_NAME);
        self.reset_derived_state();
        true
    }

    pub fn create_new(&mut self) {
        self.editor.create_new();
        self.editor.mark_saved();
        self.file_name = PathBuf::from(DEFAULT_FILE_NAME);
        self.reset_derived_state();
    }

    pub fn load(&mut self, path: PathBuf, text: String) {
        self.editor.load(text);
        self.editor.mark_saved();
        path.clone_into(&mut self.file_name);
        self.touch_recent(path);
        self.reset_derived_state();
    }

    #[must_use]
    pub fn plan_save(&self) -> SavePlan {
        if !self.editor.modified {
            SavePlan::Noop
        } else if self.file_name == Path::new(DEFAULT_FILE_NAME) {
            SavePlan::SelectPath
        } else {
            SavePlan::Write(SaveFileRequest {
                path: self.file_name.clone(),
                text: self.editor.text.clone(),
                update_path: false,
            })
        }
    }

    #[must_use]
    pub fn begin_existing_save(&self) -> Option<SaveFileRequest> {
        let SavePlan::Write(request) = self.plan_save() else {
            return None;
        };
        Some(request)
    }

    #[must_use]
    pub fn plan_save_as(&self, path: PathBuf) -> SaveFileRequest {
        SaveFileRequest {
            path,
            text: self.editor.text.clone(),
            update_path: true,
        }
    }

    pub fn complete_save(&mut self, request: &SaveFileRequest) {
        if request.update_path {
            if self.file_name != request.path {
                self.editor.invalidate_source();
            }
            request.path.clone_into(&mut self.file_name);
            self.touch_recent(request.path.clone());
        }
        self.editor.record_saved_text(&request.text);
    }

    fn touch_recent(&mut self, path: PathBuf) {
        self.recent_files.retain(|recent| recent != &path);
        self.recent_files.insert(0, path);
        self.recent_files.truncate(RECENT_FILE_LIMIT);
    }

    const fn reset_derived_state(&mut self) {
        self.circuit_generation = self.circuit_generation.saturating_add(1);
        self.reset_generation = self.reset_generation.saturating_add(1);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveFileRequest {
    pub path: PathBuf,
    pub text: String,
    pub update_path: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavePlan {
    Noop,
    SelectPath,
    Write(SaveFileRequest),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintJobRequest {
    pub title: String,
    pub lines: Vec<String>,
}

#[must_use]
pub fn print_job(document: &NetlistEditorDocument) -> PrintJobRequest {
    PrintJobRequest {
        title: document.file_name.to_string_lossy().into_owned(),
        lines: document
            .editor
            .text
            .split('\n')
            .map(str::to_owned)
            .collect(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorCompileKind {
    Compile,
    ElectricalRulesCheck,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorContextPolicy {
    CaptureAndRestore,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorCompileRequest {
    pub kind: EditorCompileKind,
    pub compile_mode: u8,
    pub source_revision: u64,
    pub generation: u64,
    pub source: String,
    pub context: EditorContextPolicy,
    pub bind_message_locations: bool,
}

impl EditorCompileRequest {
    #[must_use]
    pub fn is_current(&self, current: &NetlistEditorDocument) -> bool {
        self.generation == current.reset_generation
            && self.source_revision == current.editor.source_revision()
            && self.source == current.editor.text
    }

    /// Compile only the unchanged source captured in this editor generation.
    ///
    /// # Errors
    /// Return a source diagnostic or reject a stale or unsupported request.
    pub fn compile(
        &self,
        current: &NetlistEditorDocument,
    ) -> Result<crate::editable_netlist::Program, crate::editable_netlist::Diagnostic> {
        let reject = |message: &str| crate::editable_netlist::Diagnostic {
            bytes: 0..0,
            message: message.into(),
        };
        if self.kind != EditorCompileKind::Compile || self.compile_mode != 0 {
            return Err(reject("Unsupported netlist compile mode."));
        }
        if !self.is_current(current) {
            return Err(reject("This netlist source is no longer current."));
        }
        crate::editable_netlist::compile(&self.source)
    }
}

#[must_use]
pub fn compile_request(
    document: &NetlistEditorDocument,
    kind: EditorCompileKind,
) -> EditorCompileRequest {
    EditorCompileRequest {
        kind,
        compile_mode: 0,
        source_revision: document.editor.source_revision(),
        generation: document.reset_generation,
        source: document.editor.text.clone(),
        context: EditorContextPolicy::CaptureAndRestore,
        bind_message_locations: kind == EditorCompileKind::ElectricalRulesCheck,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalysisContextMode {
    Mode0,
    Mode2,
    Preserve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolicFamily {
    DcResult,
    AcResult,
    AcTransfer,
    Transient,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolicMode {
    Numeric,
    SemiSymbolic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalysisCommand {
    DcNodalVoltages,
    DcTransferCharacteristic,
    Temperature,
    AcNodalVoltages,
    AcTransferCharacteristic,
    AcMultisine,
    AcVectorDiagram,
    AcTimeFunction,
    Transient,
    SteadyState,
    FourierSeries,
    FourierSpectrum,
    DigitalTransient,
    DcSymbolicResult,
    DcSemiSymbolicResult,
    AcSymbolicResult,
    AcSemiSymbolicResult,
    AcTransfer,
    AcSemiSymbolicTransfer,
    PolesAndZeros,
    SemiSymbolicTransient,
    Noise,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalysisResultRoute {
    ShowResultForm,
    DcTransfer,
    Temperature,
    AcResults,
    VectorDiagram,
    AcTimeFunction,
    Transient,
    SteadyStateInternal,
    FourierSeriesDialog,
    FourierSpectrum,
    DigitalTransient,
    Symbolic {
        family: SymbolicFamily,
        mode: SymbolicMode,
    },
    PolesAndZeros,
    Noise,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalysisRequest {
    pub command: AnalysisCommand,
    pub context_mode: AnalysisContextMode,
    pub compile_mode: Option<u8>,
    pub setup_selector: Option<u8>,
    pub result_route: AnalysisResultRoute,
    pub source: String,
}

impl AnalysisRequest {
    #[must_use]
    pub const fn new(command: AnalysisCommand, source: String) -> Self {
        let (context_mode, compile_mode, setup_selector, result_route) = analysis_plan(command);
        Self {
            command,
            context_mode,
            compile_mode,
            setup_selector,
            result_route,
            source,
        }
    }
}

const fn analysis_plan(
    command: AnalysisCommand,
) -> (
    AnalysisContextMode,
    Option<u8>,
    Option<u8>,
    AnalysisResultRoute,
) {
    match command {
        AnalysisCommand::DcNodalVoltages
        | AnalysisCommand::DcTransferCharacteristic
        | AnalysisCommand::Temperature
        | AnalysisCommand::DcSymbolicResult
        | AnalysisCommand::DcSemiSymbolicResult => dc_analysis_plan(command),
        AnalysisCommand::AcNodalVoltages
        | AnalysisCommand::AcTransferCharacteristic
        | AnalysisCommand::AcMultisine
        | AnalysisCommand::AcVectorDiagram
        | AnalysisCommand::AcTimeFunction
        | AnalysisCommand::AcSymbolicResult
        | AnalysisCommand::AcSemiSymbolicResult
        | AnalysisCommand::AcTransfer
        | AnalysisCommand::AcSemiSymbolicTransfer => ac_analysis_plan(command),
        AnalysisCommand::Transient
        | AnalysisCommand::SteadyState
        | AnalysisCommand::FourierSeries
        | AnalysisCommand::FourierSpectrum
        | AnalysisCommand::DigitalTransient
        | AnalysisCommand::PolesAndZeros
        | AnalysisCommand::SemiSymbolicTransient
        | AnalysisCommand::Noise => other_analysis_plan(command),
    }
}

const fn dc_analysis_plan(
    command: AnalysisCommand,
) -> (
    AnalysisContextMode,
    Option<u8>,
    Option<u8>,
    AnalysisResultRoute,
) {
    match command {
        AnalysisCommand::DcNodalVoltages => simple_analysis_plan(
            AnalysisContextMode::Mode2,
            None,
            AnalysisResultRoute::ShowResultForm,
        ),
        AnalysisCommand::DcTransferCharacteristic => simple_analysis_plan(
            AnalysisContextMode::Mode2,
            None,
            AnalysisResultRoute::DcTransfer,
        ),
        AnalysisCommand::Temperature => simple_analysis_plan(
            AnalysisContextMode::Mode0,
            None,
            AnalysisResultRoute::Temperature,
        ),
        AnalysisCommand::DcSymbolicResult => {
            symbolic_route(SymbolicFamily::DcResult, SymbolicMode::Numeric)
        }
        AnalysisCommand::DcSemiSymbolicResult => {
            symbolic_route(SymbolicFamily::DcResult, SymbolicMode::SemiSymbolic)
        }
        _ => unreachable!(),
    }
}

const fn ac_analysis_plan(
    command: AnalysisCommand,
) -> (
    AnalysisContextMode,
    Option<u8>,
    Option<u8>,
    AnalysisResultRoute,
) {
    match command {
        AnalysisCommand::AcNodalVoltages => simple_analysis_plan(
            AnalysisContextMode::Mode0,
            None,
            AnalysisResultRoute::ShowResultForm,
        ),
        AnalysisCommand::AcTransferCharacteristic => simple_analysis_plan(
            AnalysisContextMode::Mode2,
            None,
            AnalysisResultRoute::AcResults,
        ),
        AnalysisCommand::AcMultisine => simple_analysis_plan(
            AnalysisContextMode::Mode2,
            Some(3),
            AnalysisResultRoute::AcResults,
        ),
        AnalysisCommand::AcVectorDiagram => simple_analysis_plan(
            AnalysisContextMode::Mode0,
            None,
            AnalysisResultRoute::VectorDiagram,
        ),
        AnalysisCommand::AcTimeFunction => simple_analysis_plan(
            AnalysisContextMode::Mode0,
            None,
            AnalysisResultRoute::AcTimeFunction,
        ),
        AnalysisCommand::AcSymbolicResult => {
            symbolic_route(SymbolicFamily::AcResult, SymbolicMode::Numeric)
        }
        AnalysisCommand::AcSemiSymbolicResult => {
            symbolic_route(SymbolicFamily::AcResult, SymbolicMode::SemiSymbolic)
        }
        AnalysisCommand::AcTransfer => {
            symbolic_route(SymbolicFamily::AcTransfer, SymbolicMode::Numeric)
        }
        AnalysisCommand::AcSemiSymbolicTransfer => {
            symbolic_route(SymbolicFamily::AcTransfer, SymbolicMode::SemiSymbolic)
        }
        _ => unreachable!(),
    }
}

const fn other_analysis_plan(
    command: AnalysisCommand,
) -> (
    AnalysisContextMode,
    Option<u8>,
    Option<u8>,
    AnalysisResultRoute,
) {
    match command {
        AnalysisCommand::Transient => simple_analysis_plan(
            AnalysisContextMode::Mode2,
            Some(0),
            AnalysisResultRoute::Transient,
        ),
        AnalysisCommand::SteadyState => simple_analysis_plan(
            AnalysisContextMode::Mode0,
            None,
            AnalysisResultRoute::SteadyStateInternal,
        ),
        AnalysisCommand::FourierSeries => (
            AnalysisContextMode::Mode0,
            Some(6),
            None,
            AnalysisResultRoute::FourierSeriesDialog,
        ),
        AnalysisCommand::FourierSpectrum => simple_analysis_plan(
            AnalysisContextMode::Mode0,
            Some(2),
            AnalysisResultRoute::FourierSpectrum,
        ),
        AnalysisCommand::DigitalTransient => simple_analysis_plan(
            AnalysisContextMode::Mode0,
            Some(0),
            AnalysisResultRoute::DigitalTransient,
        ),
        AnalysisCommand::PolesAndZeros => simple_analysis_plan(
            AnalysisContextMode::Mode0,
            None,
            AnalysisResultRoute::PolesAndZeros,
        ),
        AnalysisCommand::SemiSymbolicTransient => {
            symbolic_route(SymbolicFamily::Transient, SymbolicMode::SemiSymbolic)
        }
        AnalysisCommand::Noise => {
            simple_analysis_plan(AnalysisContextMode::Mode0, None, AnalysisResultRoute::Noise)
        }
        _ => unreachable!(),
    }
}

const fn simple_analysis_plan(
    context_mode: AnalysisContextMode,
    setup_selector: Option<u8>,
    result_route: AnalysisResultRoute,
) -> (
    AnalysisContextMode,
    Option<u8>,
    Option<u8>,
    AnalysisResultRoute,
) {
    (context_mode, None, setup_selector, result_route)
}

const fn symbolic_route(
    family: SymbolicFamily,
    mode: SymbolicMode,
) -> (
    AnalysisContextMode,
    Option<u8>,
    Option<u8>,
    AnalysisResultRoute,
) {
    (
        AnalysisContextMode::Mode0,
        None,
        None,
        AnalysisResultRoute::Symbolic { family, mode },
    )
}

#[derive(Debug, Clone, PartialEq)]
pub enum AnalysisPayload {
    None,
    Series(AnalysisSeries),
    MixedTransient {
        primary: Option<AnalysisSeries>,
        secondary: Option<AnalysisSeries>,
    },
    SymbolicText(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum AnalysisCompletion {
    SetupFailed,
    Cancelled,
    Succeeded(Box<AnalysisPayload>),
}

impl AnalysisCompletion {
    #[must_use]
    pub fn succeeded(payload: AnalysisPayload) -> Self {
        Self::Succeeded(Box::new(payload))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolicResultRequest {
    pub family: SymbolicFamily,
    pub mode: SymbolicMode,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalysisPublication {
    Noop,
    PublishedByManager,
    ShowResultForm,
    Host(AnalysisResultRoute),
    Symbolic(SymbolicResultRequest),
}

pub fn complete_analysis(
    manager: &mut AnalysisResultManager,
    request: &AnalysisRequest,
    completion: AnalysisCompletion,
) -> AnalysisPublication {
    let AnalysisCompletion::Succeeded(payload) = completion else {
        return AnalysisPublication::Noop;
    };
    let payload = *payload;
    match request.result_route {
        AnalysisResultRoute::ShowResultForm => AnalysisPublication::ShowResultForm,
        AnalysisResultRoute::DcTransfer => {
            let AnalysisPayload::Series(series) = payload else {
                return AnalysisPublication::Noop;
            };
            let published = manager
                .publish_dc_transfer(Some(&series), |series| Ok::<_, ()>(series.clone()))
                .unwrap_or(false);
            if published {
                AnalysisPublication::PublishedByManager
            } else {
                AnalysisPublication::Noop
            }
        }
        AnalysisResultRoute::Transient => {
            let published = match payload {
                AnalysisPayload::Series(series) => manager.publish_transient(Some(series)),
                AnalysisPayload::MixedTransient { primary, secondary } => {
                    manager.publish_mixed_transient(primary, secondary)
                }
                AnalysisPayload::None | AnalysisPayload::SymbolicText(_) => false,
            };
            if published {
                AnalysisPublication::PublishedByManager
            } else {
                AnalysisPublication::Noop
            }
        }
        AnalysisResultRoute::Symbolic { family, mode } => {
            let AnalysisPayload::SymbolicText(text) = payload else {
                return AnalysisPublication::Noop;
            };
            AnalysisPublication::Symbolic(SymbolicResultRequest { family, mode, text })
        }
        route => AnalysisPublication::Host(route),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WarningVisibility {
    Hidden,
    #[default]
    Visible,
}

impl WarningVisibility {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Hidden => Self::Visible,
            Self::Visible => Self::Hidden,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SimulationParameterSnapshot {
    pub values: Box<[f64; 50]>,
    pub text: String,
}

impl Default for SimulationParameterSnapshot {
    fn default() -> Self {
        Self {
            values: Box::new([0.0; 50]),
            text: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterDirective {
    Tnom,
    Abstol,
    Vntol,
    Reltol,
    Pivrel,
    Pivtol,
    Itl1,
    Itl2,
    Itl4,
    Chgtol,
    Gmin,
    Trtol,
    Tran,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterDirectiveWrite {
    pub directive: ParameterDirective,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterDialogCommit {
    pub snapshot: SimulationParameterSnapshot,
    pub first_changed_directive: Option<ParameterDirectiveWrite>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpRequest {
    pub base_file: PathBuf,
    pub context_id: u32,
}

#[must_use]
pub fn help_request(help_root: &Path) -> HelpRequest {
    HelpRequest {
        base_file: help_root.join("TINA.CHM"),
        context_id: HELP_CONTEXT_ID,
    }
}

#[must_use]
pub const fn diagnostic_navigation(diagnostic: &Diagnostic) -> Option<DiagnosticNavigation> {
    navigate_diagnostic(diagnostic)
}

#[cfg(test)]
#[path = "netlist_editor_tests.rs"]
mod netlist_editor_tests;

#[cfg(test)]
#[path = "netlist_saved_state_tests.rs"]
mod saved_state_tests;
