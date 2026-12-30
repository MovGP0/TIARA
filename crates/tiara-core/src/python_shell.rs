use std::fmt;
use std::fs;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const SHELL_PROMPT: &str = ">>>  ";
pub const HIDE_MARKER: &str = "# Hide from here";
pub const RESULT_IMAGE_NAME: &str = "PyImage.png";
pub const RUN_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PythonMode {
    #[default]
    Normal,
    NodalSolver,
    NodalResistance,
}

impl PythonMode {
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Normal => ".py",
            Self::NodalSolver | Self::NodalResistance => ".csv",
        }
    }

    #[must_use]
    pub const fn file_filter(self) -> (&'static str, &'static str) {
        match self {
            Self::Normal => ("Python file", "py"),
            Self::NodalSolver | Self::NodalResistance => ("CSV file", "csv"),
        }
    }

    #[must_use]
    pub const fn sample_path(self) -> &'static str {
        match self {
            Self::Normal => "programs/bubblesort.py",
            Self::NodalSolver | Self::NodalResistance => "nodal/test_1.csv",
        }
    }

    #[must_use]
    pub const fn application_controls_enabled(self) -> bool {
        !matches!(self, Self::Normal)
    }
}

impl fmt::Display for PythonMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Normal => formatter.write_str("Normal"),
            Self::NodalSolver => formatter.write_str("Nodal solver"),
            Self::NodalResistance => formatter.write_str("Nodal resistance"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub text: String,
    pub current_path: PathBuf,
    pub baseline_path: Option<PathBuf>,
    pub modified: bool,
}

impl Default for Document {
    fn default() -> Self {
        Self {
            text: String::new(),
            current_path: PathBuf::from("noname.py"),
            baseline_path: None,
            modified: false,
        }
    }
}

impl Document {
    #[must_use]
    pub fn title(&self) -> String {
        format!("Python Shell - <{}>", self.current_path.display())
    }

    pub fn replace_from_file(&mut self, path: PathBuf, text: String) {
        self.text = text;
        self.current_path.clone_from(&path);
        self.baseline_path = Some(path);
        self.modified = false;
    }

    pub fn create_blank(&mut self, mode: PythonMode) {
        self.text.clear();
        self.current_path = PathBuf::from(format!("noname{}", mode.extension()));
        self.baseline_path = None;
        self.modified = true;
    }

    pub fn set_text(&mut self, text: String) {
        self.text = text;
        self.modified = true;
    }

    pub const fn mark_saved(&mut self) {
        self.modified = false;
    }

    pub fn accept_save_as_path(&mut self, selected_path: &Path) -> PathBuf {
        let normalized = normalize_save_path(selected_path);
        self.current_path.clone_from(&normalized);
        normalized
    }

    pub fn insert_hide_marker(&mut self, current_row: usize) {
        let mut lines = self.text.split('\n').map(str::to_owned).collect::<Vec<_>>();
        let insertion_index = current_row.min(lines.len());
        lines.insert(insertion_index, HIDE_MARKER.to_owned());
        self.text = lines.join("\n");
        self.modified = true;
    }

    #[must_use]
    pub fn save_disposition(&self) -> SaveDisposition {
        if self.current_path == Path::new("noname.py") {
            SaveDisposition::SelectPath
        } else {
            SaveDisposition::Write(self.current_path.clone())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveDisposition {
    SelectPath,
    Write(PathBuf),
}

#[must_use]
pub fn normalize_save_path(path: &Path) -> PathBuf {
    PathBuf::from(path.as_os_str().to_string_lossy().to_ascii_lowercase())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalDocument {
    pub text: String,
    pub selection: Range<usize>,
    pub prompt_position: usize,
    pub input_ready: bool,
}

impl Default for TerminalDocument {
    fn default() -> Self {
        let mut terminal = Self {
            text: String::new(),
            selection: 0..0,
            prompt_position: 0,
            input_ready: false,
        };
        terminal.clear_and_restore_prompt();
        terminal
    }
}

impl TerminalDocument {
    pub fn clear_for_execution(&mut self) {
        self.text.clear();
        self.selection = 0..0;
        self.prompt_position = 0;
        self.input_ready = false;
    }

    pub fn clear_and_restore_prompt(&mut self) {
        self.text.clear();
        self.text.push_str(SHELL_PROMPT);
        self.selection = 0..0;
        self.prompt_position = self.text.len();
        self.input_ready = true;
    }

    pub const fn select_all(&mut self) {
        self.selection = 0..self.text.len();
    }

    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        if self.selection.is_empty() {
            return None;
        }

        self.text.get(self.selection.clone())
    }

    pub fn finish_execution(&mut self, outcome: &ExecutionOutcome) {
        match outcome {
            ExecutionOutcome::Completed { output, .. } => self.append_output(output),
            ExecutionOutcome::TimedOut => self.append_output("Timeout received"),
        }
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            self.text.push('\n');
        }
        self.text.push_str(SHELL_PROMPT);
        self.prompt_position = self.text.len();
        self.input_ready = true;
        self.selection = 0..0;
    }

    fn append_output(&mut self, output: &str) {
        if !output.is_empty() {
            self.text.push_str(output);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaretPosition {
    pub row: usize,
    pub column: usize,
}

impl Default for CaretPosition {
    fn default() -> Self {
        Self { row: 1, column: 1 }
    }
}

impl CaretPosition {
    #[must_use]
    pub fn panel_text(self) -> String {
        format!("Line:{} Col:{}", self.row, self.column)
    }
}

#[derive(Debug, Clone, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct FontSettings {
    pub family: String,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
}

impl Default for FontSettings {
    fn default() -> Self {
        Self {
            family: "Monospace".to_owned(),
            size: 16.0,
            bold: false,
            italic: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeTransition {
    pub target: PythonMode,
    pub changed: bool,
    pub application_controls_enabled: bool,
    pub file_filter: (&'static str, &'static str),
    pub sample_path: &'static str,
}

#[must_use]
pub const fn plan_mode_transition(current: PythonMode, target: PythonMode) -> ModeTransition {
    ModeTransition {
        target,
        changed: current as u8 != target as u8,
        application_controls_enabled: target.application_controls_enabled(),
        file_filter: target.file_filter(),
        sample_path: target.sample_path(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunProgram {
    Python,
    Executable(&'static str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRequest {
    pub mode: PythonMode,
    pub source: String,
    pub input_name: &'static str,
    pub program: RunProgram,
    pub timeout: Duration,
    pub result_image_name: &'static str,
    pub remove_prior_result: bool,
    pub reset_execution_model: bool,
}

#[must_use]
pub const fn prepare_run(mode: PythonMode, source: String) -> RunRequest {
    let (input_name, program) = match mode {
        PythonMode::Normal => ("temp.py", RunProgram::Python),
        PythonMode::NodalSolver => ("temp.csv", RunProgram::Executable("nodal-solver.exe")),
        PythonMode::NodalResistance => ("temp.csv", RunProgram::Executable("nodal-resistance.exe")),
    };
    RunRequest {
        mode,
        source,
        input_name,
        program,
        timeout: RUN_TIMEOUT,
        result_image_name: RESULT_IMAGE_NAME,
        remove_prior_result: true,
        reset_execution_model: true,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecutionOutcome {
    Completed {
        output: String,
        result_image: Option<PathBuf>,
    },
    TimedOut,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlaceRequest {
    SchematicText {
        text: String,
        subtype: u8,
        font: FontSettings,
    },
    ApplicationModel {
        lines: Vec<String>,
        text: String,
        initialize_context: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaceAction {
    pub request: PlaceRequest,
    pub request_close: bool,
}

#[must_use]
pub fn prepare_place(
    mode: PythonMode,
    text: &str,
    font: &FontSettings,
    application_context_initialized: bool,
) -> PlaceAction {
    let request = if mode == PythonMode::Normal {
        PlaceRequest::SchematicText {
            text: text.to_owned(),
            subtype: 7,
            font: font.clone(),
        }
    } else {
        PlaceRequest::ApplicationModel {
            lines: text.split('\n').map(str::to_owned).collect(),
            text: text.to_owned(),
            initialize_context: !application_context_initialized,
        }
    };
    PlaceAction {
        request,
        request_close: true,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CircuitElement {
    pub kind: u16,
    pub first: String,
    pub second: String,
    pub value: f64,
    pub fourth: String,
    pub fifth: String,
}

#[must_use]
pub fn convert_circuit_elements(elements: &[CircuitElement]) -> Vec<String> {
    elements
        .iter()
        .filter(|element| matches!(element.kind, 9 | 13 | 14))
        .map(|element| {
            format!(
                "{},{},{:.4},{},{}",
                element.first, element.second, element.value, element.fourth, element.fifth
            )
        })
        .collect()
}

/// Reads one Python Shell document through the Rust standard library.
///
/// # Errors
///
/// Returns the underlying file or UTF-8 decoding error.
pub fn read_document(path: &Path) -> io::Result<String> {
    fs::read_to_string(path)
}

/// Writes one Python Shell document through the Rust standard library.
///
/// # Errors
///
/// Returns the underlying file-system error.
pub fn write_document(path: &Path, text: &str) -> io::Result<()> {
    fs::write(path, text)
}

#[cfg(test)]
#[path = "python_shell_tests.rs"]
mod python_shell_tests;
