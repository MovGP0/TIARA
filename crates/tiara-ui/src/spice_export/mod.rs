//! Iced state and testable adapters for target-specific SPICE netlist export.
//!
//! `iced` owns the option-dialog state and messages. `rfd` supplies the native
//! save dialog. The standard library supplies path and file operations. The
//! application supplies circuit validation and conversion through
//! [`NetlistBackend`], because the recovered proprietary device converters do
//! not define a reusable public contract.

use std::path::{Path, PathBuf};

use iced::widget::{button, checkbox, column, pick_list, radio, row, text};
use iced::{Element, Task};
use rfd::FileDialog;

// Compatibility API for FUN_01bae0d0, FUN_01a1f1b0, and FUN_01bae540.
// The shared implementations now live in tiara_core::spice_export.
use tiara_core::spice_export::proposed_file_name;
pub use tiara_core::spice_export::{
    AnalysisDirectives, AnalysisKind, AnalysisSelection, AnalysisSettingsGroup,
    ChangedAnalysisGroups, DEFAULT_EXTENSION, EXTENDED_EXPORT_SETTING, EXTENDED_TARGET_INDEXES,
    ExportClickOutcome, ExportContext, ExportJob, ExportScope, FileWriter, GeneratedNetlist,
    MacroMode, NetlistBackend, PathProbe, ProgressReporter, SaveDialogAdapter, SaveDialogRequest,
    SpiceExportError, SpiceExporter, SpiceTarget, StdFileWriter, StdPathProbe,
    create_spice_export_dialog, map_target_filename_infix,
};

pub const TITLE: &str = "Spice export option dialog";
pub const SCREENSHOT: &str = "screenshots/Spice_Export_Options.png";
pub const ORIGINAL_FUNCTION: Option<&str> = Some("01bae540");
pub const FORM_RESOURCE: &str = "frmSpiceExportDlg";
pub const LIBRARY_EVALUATION: &str = "iced supplies state, messages, and widgets; rfd supplies the native save dialog; std supplies paths and final file writes; a TIARA NetlistBackend adapter owns circuit validation and device conversion.";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum ExportIntent {
    #[default]
    Idle,
    Requested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    TargetSelected(SpiceTarget),
    MacroModeSelected(MacroMode),
    AnalysisChanged(AnalysisKind, bool),
    ExportPressed,
    CancelPressed,
}

#[derive(Debug)]
pub struct Window {
    source_path: PathBuf,
    user_examples_directory: PathBuf,
    export_extension: String,
    target: SpiceTarget,
    macro_mode: MacroMode,
    analyses: AnalysisSelection,
    export_intent: ExportIntent,
}

impl Default for Window {
    fn default() -> Self {
        Self::new(PathBuf::new(), PathBuf::new(), DEFAULT_EXTENSION)
    }
}

impl Window {
    #[must_use]
    pub fn new(
        source_path: PathBuf,
        user_examples_directory: PathBuf,
        export_extension: impl Into<String>,
    ) -> Self {
        Self {
            source_path,
            user_examples_directory,
            export_extension: export_extension.into(),
            target: SpiceTarget::default(),
            macro_mode: MacroMode::default(),
            analyses: AnalysisSelection::transient_default(),
            export_intent: ExportIntent::Idle,
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::TargetSelected(target) => self.target = target,
            Message::MacroModeSelected(mode) => self.macro_mode = mode,
            Message::AnalysisChanged(kind, selected) => self.analyses.set(kind, selected),
            Message::ExportPressed => self.export_intent = ExportIntent::Requested,
            Message::CancelPressed => self.export_intent = ExportIntent::Idle,
        }
        Task::none()
    }

    #[must_use]
    pub fn take_export_request(&mut self) -> bool {
        std::mem::take(&mut self.export_intent) == ExportIntent::Requested
    }

    /// Ports Ghidra function `FUN_01bae230` at `0x01BAE230`.
    ///
    /// Save-dialog cancellation returns before validation, conversion, progress,
    /// or file output. Acceptance forwards the exact target, analysis mask, and
    /// macro mode to the exporter.
    ///
    /// # Errors
    ///
    /// Returns save-dialog, validation, generation, or final-write failures.
    pub fn export<Dialog, Probe, Backend, Writer, Progress>(
        &self,
        dialog: &mut Dialog,
        probe: &Probe,
        backend: &mut Backend,
        writer: &mut Writer,
        progress: &mut Progress,
        context: ExportContext<'_, Backend::Graph, Backend::AnalysisState, Backend::ExportObject>,
    ) -> Result<ExportClickOutcome, SpiceExportError>
    where
        Dialog: SaveDialogAdapter,
        Probe: PathProbe,
        Backend: NetlistBackend,
        Writer: FileWriter,
        Progress: ProgressReporter,
    {
        let request = self.save_dialog_request(probe);
        let Some(output_path) = dialog
            .select_path(&request)
            .map_err(SpiceExportError::Dialog)?
        else {
            return Ok(ExportClickOutcome::Cancelled);
        };
        SpiceExporter::export(
            &ExportJob {
                output_path: &output_path,
                target: self.target,
                analyses: self.analyses,
                macro_mode: self.macro_mode,
                context,
            },
            backend,
            writer,
            progress,
        )?;
        Ok(ExportClickOutcome::Written(output_path))
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        column![
            row![
                text("Target"),
                pick_list(SpiceTarget::ALL, Some(self.target), Message::TargetSelected)
            ],
            row![
                text("Spice macros exported by"),
                radio(
                    "reference",
                    MacroMode::Reference,
                    Some(self.macro_mode),
                    Message::MacroModeSelected
                ),
                radio(
                    "content",
                    MacroMode::Content,
                    Some(self.macro_mode),
                    Message::MacroModeSelected
                )
            ],
            checkbox("Transient", self.analyses.contains(AnalysisKind::Transient))
                .on_toggle(|selected| Message::AnalysisChanged(AnalysisKind::Transient, selected)),
            checkbox(
                "DC Transfer",
                self.analyses.contains(AnalysisKind::DcTransfer)
            )
            .on_toggle(|selected| Message::AnalysisChanged(AnalysisKind::DcTransfer, selected)),
            checkbox(
                "AC Transfer",
                self.analyses.contains(AnalysisKind::AcTransfer)
            )
            .on_toggle(|selected| Message::AnalysisChanged(AnalysisKind::AcTransfer, selected)),
            row![
                button("Export").on_press(Message::ExportPressed),
                button("Cancel").on_press(Message::CancelPressed)
            ]
        ]
        .spacing(10)
        .into()
    }

    fn save_dialog_request(&self, probe: &impl PathProbe) -> SaveDialogRequest {
        let source_directory = self.source_path.parent().unwrap_or_else(|| Path::new(""));
        let initial_directory = if probe.directory_exists(source_directory) {
            source_directory.to_path_buf()
        } else {
            self.user_examples_directory.clone()
        };
        SaveDialogRequest {
            suggested_file_name: proposed_file_name(
                &self.source_path,
                self.target,
                &self.export_extension,
            ),
            initial_directory,
        }
    }
}

#[derive(Debug, Default)]
pub struct RfdSaveDialog;

impl SaveDialogAdapter for RfdSaveDialog {
    fn select_path(&mut self, request: &SaveDialogRequest) -> Result<Option<PathBuf>, String> {
        Ok(FileDialog::new()
            .set_directory(&request.initial_directory)
            .set_file_name(&request.suggested_file_name)
            .save_file())
    }
}

#[cfg(test)]
mod spice_export_tests;
