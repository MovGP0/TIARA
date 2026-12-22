use std::path::{Path, PathBuf};

use iced::Task;

pub const TITLE: &str = "MCU Source Code Editor";
pub const FORM_RESOURCE: &str = "EditMCUInput";
pub const LIBRARY_EVALUATION: &str = "iced 0.13 supplies typed editor messages and tasks; std Vec and PathBuf supply source and diagnostic state; editor initialization, native message-hook installation, activation, and localized cursor formatting remain a typed host adapter because they are application RichEdit services";
const COMPILE_SUCCESS: &str = "Successfully compiled";
const TEMPORARY_ASSEMBLY_FILE: &str = "flash_rom.asm";
const LINE_LABEL_RESOURCE: u16 = 0x03e5;
const COLUMN_LABEL_RESOURCE: u16 = 0x03e6;

pub trait SourceTextStore {
    /// Loads source lines without selecting an encoding in the editor layer.
    ///
    /// # Errors
    ///
    /// Returns a caller-defined file, decoding, or format error.
    fn load_lines(&mut self, path: &Path) -> Result<Vec<String>, String>;

    /// Saves source lines with the encoding policy owned by the adapter.
    ///
    /// # Errors
    ///
    /// Returns a caller-defined file, encoding, or format error.
    fn save_lines(&mut self, path: &Path, lines: &[String]) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssemblyCompileRequest {
    pub use_external_toolchain: bool,
    pub mcu_identifier: String,
    pub source_path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssemblyCompileReport {
    Success,
    Failure { message: String, line: i32 },
}

pub trait AssemblyCompiler {
    /// Compiles one staged assembly source.
    ///
    /// # Errors
    ///
    /// Returns a native-library, toolchain, or invocation error.
    fn compile(
        &mut self,
        request: &AssemblyCompileRequest,
    ) -> Result<AssemblyCompileReport, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorStatus {
    pub line: i32,
    pub column: i32,
    pub display_text: String,
}

pub trait EditorLifecycleHost {
    fn initialize_editor_services(&mut self);
    fn install_editor_message_hook(&mut self);
    fn activate_editor(&mut self);
    fn cursor_status(
        &mut self,
        line_label_resource: u16,
        column_label_resource: u16,
    ) -> CursorStatus;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleState {
    Constructed,
    Created,
    Visible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestedAction {
    Compile,
    Export,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    EditorChanged(Vec<String>),
    SaveToMacro,
    CompileRequested,
    ExportRequested,
    CloseRequested,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    editor_lines: Vec<String>,
    target_lines: Vec<String>,
    mcu_identifier: String,
    temporary_directory: PathBuf,
    messages: Vec<String>,
    accepted: bool,
    closed: bool,
    error_line: Option<i32>,
    centered_error_line: Option<i32>,
    editor_focused: bool,
    requested_action: Option<RequestedAction>,
    lifecycle: LifecycleState,
    cursor_status: Option<CursorStatus>,
}

impl Window {
    #[must_use]
    pub fn new(
        editor_lines: Vec<String>,
        target_lines: Vec<String>,
        mcu_identifier: impl Into<String>,
        temporary_directory: impl Into<PathBuf>,
    ) -> Self {
        Self {
            editor_lines,
            target_lines,
            mcu_identifier: mcu_identifier.into(),
            temporary_directory: temporary_directory.into(),
            messages: Vec::new(),
            accepted: false,
            closed: false,
            error_line: None,
            centered_error_line: None,
            editor_focused: false,
            requested_action: None,
            lifecycle: LifecycleState::Constructed,
            cursor_status: None,
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::EditorChanged(lines) => self.editor_lines = lines,
            Message::SaveToMacro => self.save_to_macro(),
            Message::CompileRequested => self.requested_action = Some(RequestedAction::Compile),
            Message::ExportRequested => self.requested_action = Some(RequestedAction::Export),
            Message::CloseRequested => self.closed = true,
        }

        Task::none()
    }

    /// Initializes the MCU source editor and its native editor hook.
    ///
    /// Reimplements Ghidra function `FUN_01413100` at `0x01413100`. The host
    /// owns `RichEdit` syntax services and native message-hook installation. The
    /// Rust window resets its compile-error line and records created state.
    pub fn create(&mut self, host: &mut impl EditorLifecycleHost) {
        host.initialize_editor_services();
        self.error_line = None;
        host.install_editor_message_hook();
        self.lifecycle = LifecycleState::Created;
    }

    /// Activates the editor and refreshes its localized line/column status.
    ///
    /// Reimplements Ghidra function `FUN_014131a0` at `0x014131A0`.
    pub fn show(&mut self, host: &mut impl EditorLifecycleHost) {
        host.activate_editor();
        self.refresh_cursor_status(host);
        self.lifecycle = LifecycleState::Visible;
    }

    /// Refreshes cursor status after an editor mouse-down event.
    ///
    /// Reimplements Ghidra function `FUN_014131c0` at `0x014131C0`.
    pub fn editor_mouse_down(&mut self, host: &mut impl EditorLifecycleHost) {
        self.refresh_cursor_status(host);
    }

    /// Refreshes cursor status after an editor key-up event.
    ///
    /// Reimplements Ghidra function `FUN_01413880` at `0x01413880`.
    pub fn editor_key_up(&mut self, host: &mut impl EditorLifecycleHost) {
        self.refresh_cursor_status(host);
    }

    fn refresh_cursor_status(&mut self, host: &mut impl EditorLifecycleHost) {
        self.cursor_status = Some(host.cursor_status(LINE_LABEL_RESOURCE, COLUMN_LABEL_RESOURCE));
    }

    /// Ports Ghidra function `FUN_014131e0` at `0x014131E0`.
    ///
    /// Replaces the macro staging list with every editor line, marks the
    /// private result as accepted, and closes the modal editor. This operation
    /// performs no file output and does not require a successful compile.
    pub fn save_to_macro(&mut self) {
        self.target_lines.clear();
        self.target_lines.clone_from(&self.editor_lines);
        self.accepted = true;
        self.closed = true;
    }

    /// Ports Ghidra function `FUN_01413470` at `0x01413470`.
    ///
    /// Saves the current source to `flash_rom.asm`, invokes the injected
    /// compiler, and replaces the diagnostic message after a normal compiler
    /// return. Compile failure focuses and centers the reported source line.
    /// It does not accept or close the editor.
    ///
    /// # Errors
    ///
    /// Returns a source-store or compiler-adapter error. A store error occurs
    /// after the previous error line was reset. A compiler-adapter error keeps
    /// the previous message list because the recovered handler clears it only
    /// after the native call returns.
    pub fn compile_current_source(
        &mut self,
        store: &mut impl SourceTextStore,
        compiler: &mut impl AssemblyCompiler,
        use_external_toolchain: bool,
    ) -> Result<AssemblyCompileReport, String> {
        self.error_line = None;
        let source_path = self.temporary_directory.join(TEMPORARY_ASSEMBLY_FILE);
        store.save_lines(&source_path, &self.editor_lines)?;
        let report = compiler.compile(&AssemblyCompileRequest {
            use_external_toolchain,
            mcu_identifier: self.mcu_identifier.clone(),
            source_path,
        })?;

        self.messages.clear();
        match &report {
            AssemblyCompileReport::Success => {
                self.messages.push(COMPILE_SUCCESS.to_owned());
            }
            AssemblyCompileReport::Failure { message, line } => {
                self.error_line = Some(*line);
                self.centered_error_line = Some(*line);
                self.editor_focused = true;
                self.messages
                    .push(format!("Error: {message} in line {line}"));
            }
        }
        self.requested_action = None;
        Ok(report)
    }

    /// Ports Ghidra function `FUN_014137c0` at `0x014137C0`.
    ///
    /// Writes every editor line only when the caller supplies a path accepted
    /// by the save dialog. It does not remember the path, compile, update the
    /// macro staging list, accept the edit, or close the editor.
    ///
    /// # Errors
    ///
    /// Returns the source-store error from an accepted export. Dialog cancel
    /// performs no adapter call and succeeds.
    pub fn export_current_source(
        &mut self,
        selected_path: Option<&Path>,
        store: &mut impl SourceTextStore,
    ) -> Result<(), String> {
        let Some(path) = selected_path else {
            self.requested_action = None;
            return Ok(());
        };
        store.save_lines(path, &self.editor_lines)?;
        self.requested_action = None;
        Ok(())
    }

    #[must_use]
    pub fn editor_lines(&self) -> &[String] {
        &self.editor_lines
    }

    #[must_use]
    pub fn target_lines(&self) -> &[String] {
        &self.target_lines
    }

    #[must_use]
    pub fn messages(&self) -> &[String] {
        &self.messages
    }

    #[must_use]
    pub const fn accepted(&self) -> bool {
        self.accepted
    }

    #[must_use]
    pub const fn closed(&self) -> bool {
        self.closed
    }

    #[must_use]
    pub const fn error_line(&self) -> Option<i32> {
        self.error_line
    }

    #[must_use]
    pub const fn centered_error_line(&self) -> Option<i32> {
        self.centered_error_line
    }

    #[must_use]
    pub const fn editor_focused(&self) -> bool {
        self.editor_focused
    }

    #[must_use]
    pub const fn requested_action(&self) -> Option<RequestedAction> {
        self.requested_action
    }

    #[must_use]
    pub const fn lifecycle(&self) -> LifecycleState {
        self.lifecycle
    }

    #[must_use]
    pub const fn cursor_status(&self) -> Option<&CursorStatus> {
        self.cursor_status.as_ref()
    }
}

#[cfg(test)]
mod mcu_source_editor_tests;
