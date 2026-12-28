//! Netlist Editor host state. Circuit and file ownership stay separate.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_core::netlist_editor::{NetlistEditorDocument, WarningVisibility};
use tiara_core::netlist_viewer::SelectionMode;

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);
static NEXT_OPERATION: AtomicU64 = AtomicU64::new(1);

#[cfg(any(feature = "desktop", test))]
mod clipboard;
#[cfg(any(feature = "desktop", test))]
mod help;
mod options;
mod parameters;
#[cfg(any(feature = "desktop", test))]
pub use options::NetlistPrinterSetupRequest;
#[cfg(any(feature = "desktop", test))]
pub use options::NetlistPrinterSetupRequest as NetlistPrintRequest;
pub use options::{NetlistModalKind, NetlistModalRequest};
mod compilation;
#[cfg(any(feature = "desktop", test))]
mod digital;
#[cfg(any(feature = "desktop", test))]
mod harmonic;
#[cfg(any(feature = "desktop", test))]
mod periodic;
#[cfg(any(feature = "desktop", test))]
mod symbolic;

// Solvers that consume the bare deck cannot bind the editor's numerical
// overrides. The editable transient solver applies them directly.
#[cfg(any(feature = "desktop", test))]
fn unsupported_overrides(program: &tiara_core::editable_netlist::Program) -> bool {
    let options = program.analyses.numerical;
    let temperatures = program.analyses.temperatures;
    options.junction_shunt.is_some()
        || options.absolute_current.is_some()
        || options.absolute_voltage.is_some()
        || options.relative.is_some()
        || options.pivot_relative.is_some()
        || options.pivot_absolute.is_some()
        || options.iterations != tiara_core::spice_commands::strict::IterationLimits::default()
        || options.transient.configured()
        || temperatures.ambient().to_bits() != 27f64.to_bits()
        || temperatures.nominal().to_bits() != 27f64.to_bits()
}

#[cfg(any(feature = "desktop", test))]
#[derive(Debug, Deserialize)]
#[serde(
    tag = "family",
    content = "settings",
    rename_all = "camelCase",
    deny_unknown_fields
)]
pub enum AnalysisSettings {
    Harmonic(harmonic::Settings),
    Periodic(periodic::Settings),
    Symbolic(symbolic::Settings),
    Digital(digital::Settings),
}
#[cfg(any(feature = "desktop", test))]
mod paste;
#[cfg(any(feature = "desktop", test))]
mod run;
mod search;
pub use compilation::NetlistCompilation;
#[cfg(any(feature = "desktop", test))]
mod warnings;
pub use search::{NetlistFindInfo, NetlistFindOptions, NetlistReplaceMode, NetlistReplaceOptions};

#[cfg(any(feature = "desktop", test))]
mod files;
#[cfg(any(feature = "desktop", test))]
pub use files::NetlistSavePlan;

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FileOutcome {
    Saved,
    Opened,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PendingAction {
    Close,
    New,
    Open,
}

/// UTF-8 byte offsets into the associated source, as used by core.
#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NetlistSelection {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetlistSelectionSource {
    pub text: String,
    pub generation: u64,
    pub selection: NetlistSelection,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "IPC exposes independent saved-state, access, history and continuation facts."
)]
pub struct NetlistEditorInfo {
    pub session: String,
    pub revision: u64,
    pub text: String,
    pub file_name: String,
    pub modified: bool,
    pub read_only: bool,
    pub can_undo: bool,
    pub paste_available: Option<bool>,
    pub selection: NetlistSelection,
    pub selection_mode: &'static str,
    pub pending_action: Option<PendingAction>,
    pub open_ready: bool,
    pub generation: u64,
    pub file_outcome: Option<FileOutcome>,
    pub file_error: Option<String>,
    pub search: NetlistFindInfo,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parameters: Option<Box<crate::AnalysisParametersInfo>>,
    pub options_request: Option<String>,
    pub modal_request: Option<Box<NetlistModalRequest>>,
    pub help_available: bool,
    pub printer_setup_available: bool,
    pub print_available: bool,
    pub warnings_visible: bool,
    pub compilation: Option<Box<NetlistCompilation>>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum NetlistEditorCommand {
    Text {
        text: String,
        #[serde(default)]
        selection: Option<NetlistSelection>,
    },
    Undo,
    Cut {
        source: NetlistSelectionSource,
    },
    Copy {
        source: NetlistSelectionSource,
    },
    Paste {
        source: NetlistSelectionSource,
    },
    Delete {
        source: NetlistSelectionSource,
    },
    #[cfg(any(feature = "desktop", test))]
    Analyze {
        text: String,
        generation: u64,
        request: Box<AnalysisSettings>,
    },
    Erc {
        text: String,
        generation: u64,
    },
    Transient {
        text: String,
        generation: u64,
        settings: Option<Box<tiara_core::analysis_request::TransientSettings>>,
    },
    Noise {
        text: String,
        generation: u64,
    },
    AcTransfer {
        text: String,
        generation: u64,
        settings: Option<Box<tiara_core::analysis_request::AcTransferSettings>>,
    },
    Temperature {
        text: String,
        generation: u64,
        settings: Option<Box<tiara_core::analysis_request::TemperatureSettings>>,
    },
    DcTransfer {
        text: String,
        generation: u64,
        settings: Option<Box<tiara_core::analysis_request::DcTransferSettings>>,
    },
    AcNodalVoltages {
        text: String,
        generation: u64,
        frequency: String,
    },
    DcNodalVoltages {
        text: String,
        generation: u64,
    },
    Compile {
        text: String,
        generation: u64,
    },
    SelectAll {
        text: String,
        generation: u64,
    },
    OpenFind,
    OpenReplace,
    BeginParameters {
        source: NetlistSelectionSource,
    },
    BeginOptions,
    BeginMode,
    BeginPrinterSetup,
    BeginPrint,
    Help,
    ToggleWarnings,
    CloseFind,
    Find {
        source: NetlistSelectionSource,
        options: NetlistFindOptions,
    },
    SearchAgain {
        source: NetlistSelectionSource,
    },
    FindReplacement {
        source: NetlistSelectionSource,
        options: NetlistReplaceOptions,
    },
    Replace {
        source: NetlistSelectionSource,
        options: NetlistReplaceOptions,
        mode: NetlistReplaceMode,
    },
    RequestClose,
    CancelQuestion,
    DiscardQuestion,
    SaveAs,
    Save,
    New,
    OpenFile,
    ReadOpen,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum NetlistEditorAction {
    Open,
    FinishParameters {
        session: String,
        revision: u64,
        generation: u64,
        request: String,
        action: crate::AnalysisParameterAction,
    },
    FinishOptions {
        session: String,
        revision: u64,
        request: String,
    },
    FinishModal {
        session: String,
        revision: u64,
        generation: u64,
        kind: NetlistModalKind,
        request: String,
    },
    ClipboardStatus {
        session: String,
        revision: u64,
    },
    Change {
        session: String,
        revision: u64,
        command: NetlistEditorCommand,
    },
}

#[derive(Debug, Default)]
pub struct NetlistEditorState {
    document: NetlistEditorDocument,
    session: Option<String>,
    revision: u64,
    pending_action: Option<PendingAction>,
    pending_operation: Option<u64>,
    #[cfg(any(feature = "desktop", test))]
    active_run: Option<u64>,
    open_ready: bool,
    file_outcome: Option<FileOutcome>,
    file_error: Option<String>,
    paste_available: Option<bool>,
    search: NetlistFindInfo,
    last_find: Option<NetlistFindOptions>,
    parameters: parameters::Parameters,
    modal_operation: Option<options::ModalReservation>,
    help_available: bool,
    printers: options::PrinterCapabilities,
    warnings: WarningVisibility,
}

impl NetlistEditorState {
    /// Docking can coincide with a queued text edit. Check the window
    /// identity, without reading the buffer or advancing its revision.
    #[cfg(feature = "desktop")]
    pub(crate) fn check_dock_session(&self, session: Option<&str>) -> Result<(), String> {
        if self.session.as_deref() != session {
            return Err("The Netlist Editor session changed.".into());
        }
        if self.pending_action.is_some() || self.modal_operation.is_some() || self.open_ready {
            return Err("Finish the current Netlist Editor question first.".into());
        }
        Ok(())
    }

    #[cfg(any(feature = "desktop", test))]
    fn validate_operation_session(&self, session: &str, revision: u64) -> Result<(), String> {
        if self.session.as_deref() != Some(session) || self.revision != revision {
            return Err("This Netlist Editor request is no longer current.".into());
        }
        if self.pending_operation.is_some() || self.open_ready {
            return Err("Finish the current Netlist Editor operation first.".into());
        }
        Ok(())
    }

    /// An open editor must settle its queued text and close question before exit.
    /// This includes a clean backend whose frontend may still have pending edits.
    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn exit_info(&self) -> Option<NetlistEditorInfo> {
        self.info()
    }

    /// # Errors
    /// Rejects stale edits, unresolved close prompts and missing circuit source.
    pub fn handle(
        &mut self,
        action: NetlistEditorAction,
        circuit_source: Option<&str>,
    ) -> Result<Option<NetlistEditorInfo>, String> {
        if let NetlistEditorAction::FinishParameters {
            session,
            revision,
            generation,
            request,
            action,
        } = action
        {
            return self.finish_parameters(&session, revision, generation, &request, action);
        }
        if let NetlistEditorAction::FinishOptions {
            session,
            revision,
            request,
        } = action
        {
            return self.finish_options(&session, revision, &request);
        }
        if let NetlistEditorAction::FinishModal {
            session,
            revision,
            generation,
            kind,
            request,
        } = action
        {
            return self.finish_modal(&session, revision, generation, kind, &request);
        }
        if self.pending_operation.is_some() {
            return Err("Finish the current Netlist Editor operation first.".into());
        }
        if self.open_ready
            && !matches!(
                action,
                NetlistEditorAction::Change {
                    command: NetlistEditorCommand::RequestClose,
                    ..
                }
            )
        {
            return Err("Finish opening the netlist file first.".into());
        }
        let mut compilation = None;
        match action {
            NetlistEditorAction::Open => {
                let source = circuit_source.ok_or("No circuit netlist was supplied.")?;
                self.document.show_netlist(source);
                self.session = Some(format!(
                    "netlist-editor-{}",
                    NEXT_SESSION.fetch_add(1, Ordering::Relaxed)
                ));
                self.pending_action = None;
                self.paste_available = None;
                self.close_search();
            }
            NetlistEditorAction::ClipboardStatus { .. } => {
                return Err("Use the Netlist Editor clipboard status service.".into());
            }
            NetlistEditorAction::FinishParameters { .. }
            | NetlistEditorAction::FinishOptions { .. }
            | NetlistEditorAction::FinishModal { .. } => {
                return Err("Use the Netlist Editor Options completion service.".into());
            }
            NetlistEditorAction::Change {
                session,
                revision,
                command,
            } => {
                if self.session.as_deref() != Some(session.as_str()) {
                    return Err("This Netlist Editor session is no longer current.".into());
                }
                if self.revision != revision {
                    return Err("The netlist changed. Use the current editor revision.".into());
                }
                compilation = self.change(command)?;
            }
        }
        self.file_outcome = None;
        self.file_error = None;
        self.revision = self.revision.saturating_add(1);
        let mut info = self.info();
        if let Some(reply) = &mut info {
            reply.compilation = compilation.map(Box::new);
        }
        Ok(info)
    }

    fn record_text(&mut self, text: String, selection: Option<NetlistSelection>) {
        if let Some(selection) = selection {
            self.document
                .editor
                .set_selection(selection.start..selection.end, SelectionMode::Normal);
        }
        self.document.editor.record_editor_text(text);
    }

    fn change(
        &mut self,
        command: NetlistEditorCommand,
    ) -> Result<Option<NetlistCompilation>, String> {
        if let Some(action) = self.pending_action {
            self.answer_question(action, &command)?;
        } else {
            match command {
                NetlistEditorCommand::Text { text, selection } => {
                    self.record_text(text, selection);
                }
                NetlistEditorCommand::Undo => {
                    self.document.editor.undo();
                }
                NetlistEditorCommand::OpenFind => {
                    self.close_search();
                    self.search.open = true;
                    self.search.again_enabled = true;
                }
                NetlistEditorCommand::OpenReplace => {
                    self.close_search();
                    self.search.replace_open = true;
                }
                NetlistEditorCommand::BeginParameters { source } => {
                    self.begin_parameters(&source)?;
                }
                NetlistEditorCommand::BeginOptions => self.begin_modal(NetlistModalKind::Options),
                NetlistEditorCommand::BeginMode => self.begin_modal(NetlistModalKind::Mode),
                NetlistEditorCommand::BeginPrinterSetup => {
                    if !self.printers.setup {
                        return Err("Printer Setup requires Windows.".into());
                    }
                    self.begin_modal(NetlistModalKind::PrinterSetup);
                }
                NetlistEditorCommand::BeginPrint => {
                    if !self.printers.printing {
                        return Err("Netlist printing requires Windows.".into());
                    }
                    self.begin_modal(NetlistModalKind::Print);
                }
                NetlistEditorCommand::CloseFind => self.close_search(),
                NetlistEditorCommand::Find { source, options } => {
                    self.find_source(&source, options)?;
                }
                NetlistEditorCommand::SearchAgain { source } => self.search_again(&source)?,
                NetlistEditorCommand::FindReplacement { source, options } => {
                    self.find_replacement_source(&source, options)?;
                }
                NetlistEditorCommand::Replace {
                    source,
                    options,
                    mode,
                } => {
                    self.replace_source(&source, options, mode)?;
                }
                NetlistEditorCommand::Delete { source } => self.delete_source(&source)?,
                NetlistEditorCommand::Compile { text, generation } => {
                    return self.compile_source(&text, generation).map(Some);
                }
                NetlistEditorCommand::SelectAll { text, generation } => {
                    if text != self.document.editor.text
                        || generation != self.document.reset_generation
                    {
                        return Err("This netlist source is no longer current.".into());
                    }
                    // Main FUN_01532530 changes selection only, also for read-only source.
                    self.document.editor.select_all();
                }
                NetlistEditorCommand::RequestClose => {
                    self.request_action(PendingAction::Close);
                }
                NetlistEditorCommand::New => self.request_action(PendingAction::New),
                NetlistEditorCommand::OpenFile => self.request_action(PendingAction::Open),
                NetlistEditorCommand::CancelQuestion | NetlistEditorCommand::DiscardQuestion => {
                    return Err("There is no unsaved netlist question to resolve.".into());
                }
                #[cfg(any(feature = "desktop", test))]
                NetlistEditorCommand::Analyze { .. } => {
                    return Err("Use the Netlist Editor host service.".into());
                }
                NetlistEditorCommand::Erc { .. }
                | NetlistEditorCommand::Transient { .. }
                | NetlistEditorCommand::Noise { .. }
                | NetlistEditorCommand::AcTransfer { .. }
                | NetlistEditorCommand::Temperature { .. }
                | NetlistEditorCommand::DcTransfer { .. }
                | NetlistEditorCommand::AcNodalVoltages { .. }
                | NetlistEditorCommand::DcNodalVoltages { .. }
                | NetlistEditorCommand::SaveAs
                | NetlistEditorCommand::Save
                | NetlistEditorCommand::ReadOpen
                | NetlistEditorCommand::Cut { .. }
                | NetlistEditorCommand::Copy { .. }
                | NetlistEditorCommand::Help
                | NetlistEditorCommand::ToggleWarnings
                | NetlistEditorCommand::Paste { .. } => {
                    return Err("Use the Netlist Editor host service.".into());
                }
            }
        }
        Ok(None)
    }

    fn answer_question(
        &mut self,
        action: PendingAction,
        command: &NetlistEditorCommand,
    ) -> Result<(), String> {
        match command {
            NetlistEditorCommand::CancelQuestion => self.pending_action = None,
            NetlistEditorCommand::DiscardQuestion => self.perform_action(action),
            NetlistEditorCommand::RequestClose => {
                self.pending_action = Some(PendingAction::Close);
            }
            _ => return Err("Resolve the unsaved netlist question first.".into()),
        }
        Ok(())
    }

    fn request_action(&mut self, action: PendingAction) {
        self.open_ready = false;
        if self.document.editor.modified {
            self.pending_action = Some(action);
        } else {
            self.perform_action(action);
        }
    }

    /// Reimplements main `FUN_01532510` using the source selected by the client.
    fn delete_source(&mut self, source: &NetlistSelectionSource) -> Result<(), String> {
        if self.document.editor.read_only {
            return Err("This netlist source is read-only.".into());
        }
        if source.generation != self.document.reset_generation
            || source.text != self.document.editor.text
        {
            return Err("This netlist selection is no longer current.".into());
        }
        let range = source.selection.start..source.selection.end;
        if self.document.editor.text.get(range.clone()).is_none() {
            return Err("Select a valid netlist source range.".into());
        }
        if !range.is_empty() {
            let mode = self.document.editor.selection_mode;
            self.document.editor.set_selection(range, mode);
            self.document.editor.delete_selection();
        }
        Ok(())
    }

    /// New and Close reset through core. Open preserves the complete document
    /// until a separately acknowledged selection/read succeeds.
    fn perform_action(&mut self, action: PendingAction) {
        self.pending_action = None;
        self.file_outcome = None;
        self.open_ready = action == PendingAction::Open;
        if !self.open_ready {
            self.close_search();
            self.document.create_new();
            if action == PendingAction::Close {
                self.session = None;
                self.search = NetlistFindInfo::default();
                self.last_find = None;
            }
        }
    }

    fn info(&self) -> Option<NetlistEditorInfo> {
        Some(NetlistEditorInfo {
            session: self.session.clone()?,
            revision: self.revision,
            text: self.document.editor.text.clone(),
            file_name: self.document.file_name.to_string_lossy().into_owned(),
            modified: self.document.editor.modified,
            read_only: self.document.editor.read_only,
            can_undo: self.document.editor.can_undo(),
            paste_available: self.paste_available,
            selection: NetlistSelection {
                start: self.document.editor.selection.start,
                end: self.document.editor.selection.end,
            },
            selection_mode: match self.document.editor.selection_mode {
                SelectionMode::Normal => "normal",
                SelectionMode::Line => "line",
                SelectionMode::Column => "column",
            },
            pending_action: self.pending_action,
            open_ready: self.open_ready,
            generation: self.document.reset_generation,
            file_outcome: self.file_outcome,
            file_error: self.file_error.clone(),
            search: self.search.clone(),
            parameters: self.parameters.info.clone(),
            options_request: self
                .modal_request()
                .filter(|modal| modal.kind == NetlistModalKind::Options)
                .map(|modal| modal.request),
            modal_request: self.modal_request().map(Box::new),
            help_available: self.help_available,
            printer_setup_available: self.printers.setup,
            print_available: self.printers.printing,
            warnings_visible: self.warnings == WarningVisibility::Visible,
            compilation: None,
        })
    }
}

#[cfg(test)]
mod delete_tests;
#[cfg(test)]
mod new_tests;
#[cfg(test)]
mod parameters_tests;
#[cfg(test)]
mod select_all_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod undo_tests;
