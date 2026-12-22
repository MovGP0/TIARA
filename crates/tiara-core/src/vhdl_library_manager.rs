//! Shared recovered HDL Library Manager state and host-service contracts.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub const DEFAULT_XILINX_HOME: &str = r"D:\Xilinx\14.7\ISE_DS\ISE";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

pub trait MemoPopupAdapter {
    fn memo_screen_origin(&mut self) -> Point;
    fn open_popup(&mut self, position: Point);
}

pub trait CompilePackageSettings {
    fn load_xilinx_home(&mut self) -> Option<PathBuf>;
    fn store_xilinx_home(&mut self, path: &Path);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompilerRequest {
    pub source: PathBuf,
    pub target_library: String,
    pub search_libraries: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompilerReport {
    pub success: bool,
    pub message: String,
}

pub trait VhdlDll2 {
    /// Returns the current VHDL library names.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError`] when the VHDL service cannot read its catalog.
    fn library_list(&mut self) -> Result<Vec<String>, ManagerError>;

    /// Creates a named VHDL library.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError`] when the VHDL service cannot create the library.
    fn create_library(&mut self, name: &str) -> Result<(), ManagerError>;

    /// Deletes a named VHDL library.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError`] when the VHDL service cannot delete the library.
    fn delete_library(&mut self, name: &str) -> Result<(), ManagerError>;

    /// Compiles one VHDL package.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError`] when the compiler service cannot complete the
    /// request.
    fn compile_package(
        &mut self,
        request: &CompilerRequest,
    ) -> Result<CompilerReport, ManagerError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrimitiveGenerationRequest {
    pub source_root: PathBuf,
    pub small_libraries: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GeneratedPrimitiveSources {
    pub packages: Vec<PathBuf>,
    pub ignored_components: Vec<String>,
}

pub trait PrimitiveGenerator {
    /// Generates the primitive-package source files.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError`] when source discovery, parsing, or generation
    /// fails.
    fn generate(
        &mut self,
        request: &PrimitiveGenerationRequest,
        cancellation: &AtomicBool,
        progress: &mut dyn FnMut(u8),
    ) -> Result<GeneratedPrimitiveSources, ManagerError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceSelection {
    Source(PathBuf),
    SourceList {
        list_path: PathBuf,
        lines: Vec<String>,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OperationStatus {
    #[default]
    Idle,
    Running,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManagerError {
    NoTargetLibrary,
    EmptyLibraryName,
    DuplicateLibrary(String),
    Service(String),
}

impl fmt::Display for ManagerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoTargetLibrary => formatter.write_str("Select a target VHDL library."),
            Self::EmptyLibraryName => formatter.write_str("Enter a VHDL library name."),
            Self::DuplicateLibrary(name) => {
                write!(formatter, "VHDL library {name} already exists.")
            }
            Self::Service(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for ManagerError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    LibrarySelected(String),
    SearchListChanged(String),
    SourceRootChanged(String),
    SmallLibrariesToggled(bool),
    ClearOutput,
    ToggleExpanded,
    Abort,
}

#[derive(Debug)]
pub struct Window {
    libraries: Vec<String>,
    selected_library: Option<String>,
    search_list: String,
    output: Vec<String>,
    expanded: bool,
    source_root: PathBuf,
    small_libraries: bool,
    cancellation: Arc<AtomicBool>,
    status: OperationStatus,
    progress: u8,
    advanced_panel_height: u32,
    source_dialog_filter_index: u32,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            libraries: Vec::new(),
            selected_library: None,
            search_list: String::new(),
            output: Vec::new(),
            expanded: false,
            source_root: PathBuf::new(),
            small_libraries: false,
            cancellation: Arc::new(AtomicBool::new(false)),
            status: OperationStatus::Idle,
            progress: 0,
            advanced_panel_height: 0,
            source_dialog_filter_index: 1,
        }
    }
}

impl Window {
    /// Loads persisted compiler settings and initializes form-local state.
    ///
    /// Reimplements Ghidra function `FUN_014ec080` at `0x014EC080`. A missing
    /// Xilinx home uses the recovered ISE 14.7 default. The caller supplies the
    /// measured advanced-panel height because the UI adapter does not expose VCL fields.
    pub fn form_create(
        &mut self,
        settings: &mut impl CompilePackageSettings,
        advanced_panel_height: u32,
    ) {
        self.source_root = settings
            .load_xilinx_home()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| PathBuf::from(DEFAULT_XILINX_HOME));
        self.advanced_panel_height = advanced_panel_height;
        self.expanded = true;
        self.source_dialog_filter_index = 1;
        self.cancellation.store(false, Ordering::Release);
    }

    /// Persists the current Xilinx home when the form closes.
    ///
    /// Reimplements Ghidra function `FUN_014ec070` at `0x014EC070` through a
    /// typed settings adapter instead of direct registry access.
    pub fn form_close(&self, settings: &mut impl CompilePackageSettings) {
        settings.store_xilinx_home(&self.source_root);
    }

    /// Opens the memo popup at the mouse position in screen coordinates.
    ///
    /// Reimplements Ghidra function `FUN_014ebfd0` at `0x014EBFD0`. Delphi's
    /// mouse-button value `1` is the right button. Other buttons are no-ops.
    pub fn memo_mouse_down(
        &self,
        button: MouseButton,
        memo_position: Point,
        host: &mut impl MemoPopupAdapter,
    ) {
        if button != MouseButton::Right {
            return;
        }
        let origin = host.memo_screen_origin();
        host.open_popup(Point {
            x: origin.x.saturating_add(memo_position.x),
            y: origin.y.saturating_add(memo_position.y),
        });
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::LibrarySelected(library) => self.selected_library = Some(library),
            Message::SearchListChanged(value) => self.search_list = value,
            Message::SourceRootChanged(value) => self.source_root = PathBuf::from(value),
            Message::SmallLibrariesToggled(value) => self.small_libraries = value,
            Message::ClearOutput => self.clear_output(),
            Message::ToggleExpanded => self.toggle_expanded(),
            Message::Abort => self.request_cancellation(),
        }
    }

    /// Generates VHDL primitive sources through a typed clean-room adapter.
    ///
    /// Reimplements Ghidra function `FUN_014e94d0` at `0x014E94D0`. Path
    /// validation, ordered source parsing, filtering, generated-file writes,
    /// ignored-component output, and package ordering belong to the adapter.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError`] when the primitive generator cannot complete
    /// the request.
    pub fn generate_primitive_sources(
        &mut self,
        generator: &mut impl PrimitiveGenerator,
    ) -> Result<GeneratedPrimitiveSources, ManagerError> {
        let request = PrimitiveGenerationRequest {
            source_root: self.source_root.clone(),
            small_libraries: self.small_libraries,
        };
        let mut latest_progress = self.progress;
        let result = generator.generate(&request, &self.cancellation, &mut |progress| {
            latest_progress = progress.min(100);
        });
        self.progress = latest_progress;
        result
    }

    /// Clears only the current compiler-output lines.
    ///
    /// Reimplements Ghidra function `FUN_014ec040` at `0x014EC040`.
    pub fn clear_output(&mut self) {
        self.output.clear();
    }

    /// Replaces the target-library list and selects its final item.
    ///
    /// Reimplements Ghidra function `FUN_014ec0d0` at `0x014EC0D0`.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError`] when the VHDL service cannot read its catalog.
    pub fn initialize(&mut self, service: &mut impl VhdlDll2) -> Result<(), ManagerError> {
        self.refresh_libraries(service)
    }

    /// Compiles one source into the selected library and records the result.
    ///
    /// Reimplements Ghidra function `FUN_014ec1f0` at `0x014EC1F0`.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError::NoTargetLibrary`] when no library is selected,
    /// or forwards a compiler-service error.
    pub fn compile_one(
        &mut self,
        service: &mut impl VhdlDll2,
        source: &Path,
    ) -> Result<bool, ManagerError> {
        if self.cancellation.load(Ordering::Acquire) {
            self.status = OperationStatus::Cancelled;
            return Ok(false);
        }
        let target_library = self
            .selected_library
            .clone()
            .ok_or(ManagerError::NoTargetLibrary)?;
        let mut search_libraries = self
            .search_list
            .split(';')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        if !search_libraries.contains(&target_library) {
            search_libraries.push(target_library.clone());
        }
        let report = service.compile_package(&CompilerRequest {
            source: source.to_owned(),
            target_library,
            search_libraries,
        })?;
        self.output
            .push(format!("{}: {}", source.display(), report.message));
        self.status = if report.success {
            OperationStatus::Completed
        } else {
            OperationStatus::Failed
        };
        Ok(report.success)
    }

    /// Compiles one selected source or the nonempty entries of a source list.
    ///
    /// Reimplements Ghidra function `FUN_014ec510` at `0x014EC510`. List
    /// entries are resolved relative to the list file and stop at the first
    /// failure or cooperative cancellation request.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError`] when no target is selected or a compiler call
    /// fails.
    pub fn compile_selection(
        &mut self,
        service: &mut impl VhdlDll2,
        selection: SourceSelection,
    ) -> Result<(), ManagerError> {
        self.cancellation.store(false, Ordering::Release);
        self.status = OperationStatus::Running;
        let sources = match selection {
            SourceSelection::Source(source) => vec![source],
            SourceSelection::SourceList { list_path, lines } => {
                let parent = list_path.parent().unwrap_or_else(|| Path::new(""));
                lines
                    .into_iter()
                    .filter(|line| !line.is_empty())
                    .map(|line| parent.join(line))
                    .collect()
            }
        };
        for source in sources {
            if !self.compile_one(service, &source)? {
                break;
            }
        }
        Ok(())
    }

    /// Toggles simple and expanded library-manager layout.
    ///
    /// Reimplements Ghidra function `FUN_014ec7a0` at `0x014EC7A0`.
    pub const fn toggle_expanded(&mut self) {
        self.expanded = !self.expanded;
    }

    /// Requests cooperative cancellation without terminating a worker.
    ///
    /// Reimplements Ghidra function `FUN_014ec7c0` at `0x014EC7C0`.
    pub fn request_cancellation(&self) {
        self.cancellation.store(true, Ordering::Release);
    }

    /// Deletes the selected library after caller confirmation and refreshes.
    ///
    /// Reimplements Ghidra function `FUN_014ec7d0` at `0x014EC7D0`.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError::NoTargetLibrary`] when no library is selected,
    /// or forwards a delete or refresh service error.
    pub fn delete_selected_library(
        &mut self,
        service: &mut impl VhdlDll2,
        confirmed: bool,
    ) -> Result<(), ManagerError> {
        if !confirmed {
            return Ok(());
        }
        let selected = self
            .selected_library
            .clone()
            .ok_or(ManagerError::NoTargetLibrary)?;
        service.delete_library(&selected)?;
        self.refresh_libraries(service)
    }

    /// Validates, creates, and refreshes a VHDL library.
    ///
    /// Reimplements Ghidra function `FUN_014ec9a0` at `0x014EC9A0`.
    ///
    /// # Errors
    ///
    /// Returns an error for an empty or duplicate name, or when the service
    /// cannot create or refresh the library.
    pub fn create_library(
        &mut self,
        service: &mut impl VhdlDll2,
        name: &str,
    ) -> Result<(), ManagerError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(ManagerError::EmptyLibraryName);
        }
        if self.libraries.iter().any(|item| item == name) {
            return Err(ManagerError::DuplicateLibrary(name.to_owned()));
        }
        service.create_library(name)?;
        self.refresh_libraries(service)
    }

    /// Generates and compiles Xilinx primitive packages.
    ///
    /// Reimplements Ghidra function `FUN_014ecbc0` at `0x014ECBC0`.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError`] when generation or compilation fails.
    pub fn generate_and_compile_primitives(
        &mut self,
        service: &mut impl VhdlDll2,
        generator: &mut impl PrimitiveGenerator,
    ) -> Result<(), ManagerError> {
        self.cancellation.store(false, Ordering::Release);
        self.status = OperationStatus::Running;
        let generated = self.generate_primitive_sources(generator)?;
        self.compile_generated_sources(service, &generated.packages)
    }

    /// Stages a selected Xilinx source root and leaves it unchanged on cancel.
    ///
    /// Reimplements Ghidra function `FUN_014ece80` at `0x014ECE80`.
    pub fn select_source_root(&mut self, selected: Option<PathBuf>) {
        if let Some(selected) = selected {
            self.source_root = selected;
        }
    }

    /// Compiles generated packages in order until failure or cancellation.
    ///
    /// Reimplements Ghidra function `FUN_014ecfb0` at `0x014ECFB0`.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError`] when no target is selected or a compiler call
    /// fails.
    pub fn compile_generated_sources(
        &mut self,
        service: &mut impl VhdlDll2,
        packages: &[PathBuf],
    ) -> Result<(), ManagerError> {
        for package in packages {
            if !self.compile_one(service, package)? {
                break;
            }
        }
        Ok(())
    }

    /// Applies the recovered collapsed or expanded layout state.
    ///
    /// Reimplements Ghidra function `FUN_014ed4b0` at `0x014ED4B0`.
    pub const fn apply_expanded_layout(&mut self, expanded: bool) {
        self.expanded = expanded;
    }

    fn refresh_libraries(&mut self, service: &mut impl VhdlDll2) -> Result<(), ManagerError> {
        self.libraries = service.library_list()?;
        self.selected_library = self.libraries.last().cloned();
        Ok(())
    }

    #[must_use]
    pub fn libraries(&self) -> &[String] {
        &self.libraries
    }

    #[must_use]
    pub fn xilinx_home(&self) -> &Path {
        &self.source_root
    }

    #[must_use]
    pub const fn advanced_panel_height(&self) -> u32 {
        self.advanced_panel_height
    }

    #[must_use]
    pub const fn source_dialog_filter_index(&self) -> u32 {
        self.source_dialog_filter_index
    }
    #[must_use]
    pub const fn selected_library(&self) -> Option<&String> {
        self.selected_library.as_ref()
    }
    #[must_use]
    pub fn output(&self) -> &[String] {
        &self.output
    }
    #[must_use]
    pub const fn expanded(&self) -> bool {
        self.expanded
    }
    #[must_use]
    pub const fn status(&self) -> OperationStatus {
        self.status
    }
    #[must_use]
    pub const fn progress(&self) -> u8 {
        self.progress
    }

    /// The staged search list, in the original semicolon-separated form.
    #[must_use]
    pub fn search_list(&self) -> &str {
        &self.search_list
    }

    /// A worker can keep this signal while it owns the compiling model.
    #[must_use]
    pub fn cancellation_signal(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancellation)
    }

    /// Starts an adapter-owned job before its cancellation signal is published.
    /// Run prepared sources with `compile_generated_sources`, or generate them
    /// with `generate_primitive_sources` first. Those calls keep an early Abort.
    /// The legacy synchronous `compile_selection` starts its own operation.
    pub fn begin_compilation(&mut self) {
        self.cancellation.store(false, Ordering::Release);
        self.status = OperationStatus::Running;
    }

    #[must_use]
    pub fn source_root(&self) -> &Path {
        &self.source_root
    }

    #[must_use]
    pub const fn small_libraries(&self) -> bool {
        self.small_libraries
    }
}

#[cfg(test)]
#[path = "vhdl_library_manager/tests.rs"]
mod tests;
