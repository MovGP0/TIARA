//! Discrete Harmonic Balance dialog state.

use std::fmt::{self, Display, Formatter};

use crate::harmonic_balance_options::{ModalResult as OptionsModalResult, Window as OptionsWindow};
use iced::widget::{column, container, pick_list, text};
use iced::{Element, Length};
use tiara_core::harmonic_balance_output::{
    HarmonicBalanceAnalysis, HarmonicBalanceDiagramHost, HarmonicBalanceMeter,
    HarmonicBalanceRunError, HarmonicBalanceRunOutcome, HarmonicBalanceRunRequest,
    HarmonicBalanceRuntime,
};
use tiara_core::numeric_format::format_display_value;

pub const TITLE: &str = "HB Analysis Dialog";
pub const LIBRARY_EVALUATION: &str = "iced supplies the Harmonic Balance dialog controls and state updates. Fixed arrays and plain Rust state preserve the recovered grid and lifecycle initialization, so no additional dependency is needed.";

const INITIAL_NUMBER_OF_HARMONICS: &str = "16";
const INITIAL_ANALYSIS_OPTION_VALUE: u32 = 1;
const RESULT_COLUMN_WIDTHS: [u32; 3] = [116, 105, 105];
const HELP_CONTEXT: u32 = 0x4B5;
const PROGRESS_CAPTION: &str = "Harmonic Balance Analysis is running...";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ResultFormat {
    #[default]
    AmplitudePhase,
    AmplitudeAAmplitudeB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAction {
    Free,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseQueryOutcome {
    Allowed,
    Vetoed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalculateOutcome {
    Completed,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalResult {
    Accepted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CalculateError {
    InvalidBaseFrequency(String),
    FrequencyNotPositive,
    HarmonicCountMismatch,
    InvalidHarmonicCount(String),
    HarmonicCountNotPositive,
    HarmonicCountAboveLimit,
    Run(HarmonicBalanceRunError),
}

impl Display for CalculateError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBaseFrequency(value) => {
                write!(formatter, "Invalid base frequency: {value}")
            }
            Self::FrequencyNotPositive => {
                formatter.write_str("Frequency must be a positive number!")
            }
            Self::HarmonicCountMismatch => formatter.write_str(
                "The Number of harmonics must be specified for each Base frequency, separated by commas (e.g., 3, 1, 1)!",
            ),
            Self::InvalidHarmonicCount(_) => {
                formatter.write_str("Number of harmonics must be an integer number!")
            }
            Self::HarmonicCountNotPositive => {
                formatter.write_str("Number of harmonics must be a positive number!")
            }
            Self::HarmonicCountAboveLimit => {
                formatter.write_str("Number of harmonics exceed a limit (64)")
            }
            Self::Run(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for CalculateError {}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowConstraints {
    pub min_height: u32,
    pub max_height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RememberedSettings {
    pub base_frequency_text: String,
    pub number_of_harmonics_text: String,
    pub format: ResultFormat,
    pub selected_output: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultLabels {
    pub frequency: String,
    pub amplitude: String,
    pub phase: String,
}

impl Default for ResultLabels {
    fn default() -> Self {
        Self {
            frequency: "f".to_owned(),
            amplitude: "Amplitude".to_owned(),
            phase: "Phase".to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultTable {
    pub headers: [String; 3],
    pub rows: Vec<[String; 3]>,
    pub grid_row_count: usize,
    pub clipboard_text: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct RecoveredCreationState {
    analysis_option_flag: bool,
    creation_flag: bool,
    analysis_attached: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct ResultDisplayState {
    calculate_enabled: bool,
    expanded: bool,
    draw_enabled: bool,
}

impl ResultFormat {
    pub const ALL: [Self; 2] = [Self::AmplitudePhase, Self::AmplitudeAAmplitudeB];

    #[must_use]
    pub const fn index(self) -> i32 {
        match self {
            Self::AmplitudePhase => 0,
            Self::AmplitudeAAmplitudeB => 1,
        }
    }
}

impl Display for ResultFormat {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::AmplitudePhase => formatter.write_str("D*cos(kwt + fi)"),
            Self::AmplitudeAAmplitudeB => formatter.write_str("A*cos(kwt) + B*sin(kwt)"),
        }
    }
}

pub trait HarmonicBalancePresentationHost {
    fn rebuild_result_grid_and_clipboard(&mut self, format: ResultFormat);
}

pub trait HarmonicBalanceCalculationHost: HarmonicBalancePresentationHost {
    fn show_progress(&mut self, caption: &str);
    fn hide_progress(&mut self);
    fn refresh_main_window(&mut self);
    fn expand_and_recenter_results(&mut self, result_panel_width: u32);
}

pub trait HarmonicBalanceOptionsHost {
    fn show_modal(&mut self, dialog: &mut OptionsWindow) -> OptionsModalResult;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    FormatSelected(ResultFormat),
}

#[derive(Debug, Default)]
pub struct Window {
    format: ResultFormat,
    close_veto: bool,
    base_frequency_text: String,
    number_of_harmonics_text: String,
    analysis_option_value: u32,
    creation_state: RecoveredCreationState,
    result_panel_width: u32,
    result_column_widths: [u32; 3],
    constraints: WindowConstraints,
    help_context: u32,
    base_frequencies: Vec<f64>,
    harmonic_counts: Vec<i32>,
    output_items: Vec<String>,
    selected_output_index: Option<usize>,
    display_state: ResultDisplayState,
    client_height: u32,
    result_row_count: usize,
    accepted_settings: Option<RememberedSettings>,
    modal_result: Option<ModalResult>,
    options_text: String,
}

impl Window {
    /// Implements Ghidra function `FUN_01b531e0` at `0x01B531E0`.
    ///
    /// Resets the recovered lifecycle and analysis fields, initializes the
    /// number-of-harmonics edit to `16`, configures the three result-grid
    /// columns, remembers the current result-panel width, locks the form to
    /// its current height, and assigns VCL help context `0x4B5`. The recovered
    /// call to `FUN_01b53330` has no effect because that helper is one `RET`.
    pub fn on_create(&mut self, current_height: u32, result_panel_width: u32) {
        self.close_veto = false;
        self.number_of_harmonics_text.clear();
        self.number_of_harmonics_text
            .push_str(INITIAL_NUMBER_OF_HARMONICS);
        self.analysis_option_value = INITIAL_ANALYSIS_OPTION_VALUE;
        self.creation_state = RecoveredCreationState::default();
        self.result_panel_width = result_panel_width;
        self.result_column_widths = RESULT_COLUMN_WIDTHS;
        self.constraints = WindowConstraints {
            min_height: current_height,
            max_height: current_height,
        };
        self.help_context = HELP_CONTEXT;
    }

    /// Implements Ghidra function `FUN_01b532f0` at `0x01B532F0`.
    ///
    /// Releases the two owned arrays that store parsed base frequencies and
    /// harmonic counts. Rust drops each previous vector allocation when it is
    /// replaced. The recovered destroy handler has no other effect.
    pub fn on_destroy(&mut self) {
        self.base_frequencies = Vec::new();
        self.harmonic_counts = Vec::new();
    }

    /// Implements Ghidra function `FUN_01b53340` at `0x01B53340`.
    ///
    /// Restores the saved input text and format, copies the caller-owned output
    /// names, restores an exact saved output when it exists, and otherwise
    /// selects the first output. Calculate is enabled only when an output is
    /// available. The client area is collapsed to the setup-panel height.
    pub fn on_show(
        &mut self,
        settings: &RememberedSettings,
        output_items: &[String],
        setup_panel_height: u32,
    ) {
        settings
            .base_frequency_text
            .clone_into(&mut self.base_frequency_text);
        settings
            .number_of_harmonics_text
            .clone_into(&mut self.number_of_harmonics_text);
        self.format = settings.format;
        self.output_items.clear();
        self.output_items.extend_from_slice(output_items);
        self.selected_output_index = settings
            .selected_output
            .as_deref()
            .filter(|saved| !saved.is_empty())
            .and_then(|saved| self.output_items.iter().position(|item| item == saved))
            .or_else(|| (!self.output_items.is_empty()).then_some(0));
        self.display_state.calculate_enabled = !self.output_items.is_empty();
        self.client_height = setup_panel_height;
    }

    pub fn replace_analysis_inputs(
        &mut self,
        base_frequencies: Vec<f64>,
        harmonic_counts: Vec<i32>,
    ) {
        self.base_frequencies = base_frequencies;
        self.harmonic_counts = harmonic_counts;
    }

    /// Implements Ghidra function `FUN_01b53580` at `0x01B53580`.
    ///
    /// Parses and validates the numeric comma lists, sizes the result grid,
    /// runs the dialog-owned Harmonic Balance analysis, and publishes a clean
    /// result. A clean first result expands the result area and enables Draw.
    /// Accepted settings are stored only after result publication. This method
    /// does not close the dialog.
    ///
    /// # Errors
    ///
    /// Returns the recovered input validation failures or a typed analysis-run
    /// failure. Local parsed arrays can be partially replaced before failure;
    /// accepted settings are not changed on an error or stopped run.
    pub fn calculate(
        &mut self,
        analysis: &mut HarmonicBalanceAnalysis,
        meters: &[HarmonicBalanceMeter],
        runtime: &mut impl HarmonicBalanceRuntime,
        host: &mut impl HarmonicBalanceCalculationHost,
    ) -> Result<CalculateOutcome, CalculateError> {
        let frequency_fields = comma_fields(&self.base_frequency_text);
        self.base_frequencies.resize(frequency_fields.len(), 0.0);
        for (index, field) in frequency_fields.iter().enumerate() {
            let frequency = field
                .parse::<f64>()
                .map_err(|_| CalculateError::InvalidBaseFrequency((*field).to_owned()))?;
            self.base_frequencies[index] = frequency;
            if frequency <= 0.0 {
                return Err(CalculateError::FrequencyNotPositive);
            }
        }

        let harmonic_fields = comma_fields(&self.number_of_harmonics_text);
        self.harmonic_counts.resize(harmonic_fields.len(), 0);
        if self.harmonic_counts.len() != self.base_frequencies.len() {
            return Err(CalculateError::HarmonicCountMismatch);
        }
        let mut largest_harmonic_count = 0_usize;
        for (index, field) in harmonic_fields.iter().enumerate() {
            let count = field
                .parse::<i32>()
                .map_err(|_| CalculateError::InvalidHarmonicCount((*field).to_owned()))?;
            self.harmonic_counts[index] = count;
            if count < 1 {
                return Err(CalculateError::HarmonicCountNotPositive);
            }
            if count > 64 {
                return Err(CalculateError::HarmonicCountAboveLimit);
            }
            let count =
                usize::try_from(count).map_err(|_| CalculateError::HarmonicCountNotPositive)?;
            largest_harmonic_count = largest_harmonic_count.max(count);
        }
        self.result_row_count = largest_harmonic_count + 4;

        let output_name = self
            .selected_output_index
            .and_then(|index| self.output_items.get(index))
            .cloned()
            .unwrap_or_default();
        host.show_progress(PROGRESS_CAPTION);
        let run_result = analysis.configure_and_run(
            HarmonicBalanceRunRequest {
                harmonic_counts: self.harmonic_counts.clone(),
                base_frequencies: self.base_frequencies.clone(),
                output_name: output_name.clone(),
                format_index: self.format.index(),
                initialization_option: None,
            },
            meters,
            runtime,
        );
        let outcome = match run_result {
            Ok(HarmonicBalanceRunOutcome::Completed) => {
                if !self.close_veto && !self.display_state.expanded {
                    host.expand_and_recenter_results(self.result_panel_width);
                    self.display_state.expanded = true;
                    self.display_state.draw_enabled = true;
                }
                self.close_veto = false;
                host.rebuild_result_grid_and_clipboard(self.format);
                self.accepted_settings = Some(RememberedSettings {
                    base_frequency_text: self.base_frequency_text.clone(),
                    number_of_harmonics_text: self.number_of_harmonics_text.clone(),
                    format: self.format,
                    selected_output: Some(output_name),
                });
                Ok(CalculateOutcome::Completed)
            }
            Ok(HarmonicBalanceRunOutcome::Cancelled) => Ok(CalculateOutcome::Stopped),
            Err(error) => Err(CalculateError::Run(error)),
        };
        host.hide_progress();
        host.refresh_main_window();
        outcome
    }

    /// Implements Ghidra function `FUN_01b54260` at `0x01B54260`.
    ///
    /// Builds and displays a plot from the already populated analysis, then
    /// accepts the modal dialog. It does not validate inputs, rerun analysis,
    /// rebuild the result grid, or save a file.
    pub fn draw_result(
        &mut self,
        analysis: &HarmonicBalanceAnalysis,
        host: &mut impl HarmonicBalanceDiagramHost,
    ) {
        analysis.build_and_display_diagram(host);
        self.modal_result = Some(ModalResult::Accepted);
    }

    /// Implements Ghidra function `FUN_01b546b0` at `0x01B546B0`.
    ///
    /// Creates a temporary Harmonic Balance options editor, preloads the
    /// complete raw options text, and shows it modally. Only `Ok` replaces the
    /// stored text. Cancel, close, and other results keep the previous value.
    /// Rust ownership destroys the temporary editor when this method returns.
    pub fn edit_options(&mut self, host: &mut impl HarmonicBalanceOptionsHost) {
        let mut dialog = OptionsWindow::default();
        dialog.load_text(&self.options_text);
        if host.show_modal(&mut dialog) == OptionsModalResult::Ok {
            self.options_text = dialog.export_text();
        }
    }

    pub fn replace_options_text(&mut self, value: impl Into<String>) {
        self.options_text = value.into();
    }

    /// Implements Ghidra function `FUN_01b531a0` at `0x01B531A0`.
    ///
    /// Stores the selected result format, rebuilds the grid from existing
    /// analysis results, and republishes the formatted table to the clipboard.
    /// It does not rerun the Harmonic Balance analysis.
    pub fn format_changed(
        &mut self,
        format: ResultFormat,
        host: &mut impl HarmonicBalancePresentationHost,
    ) {
        self.format = format;
        host.rebuild_result_grid_and_clipboard(format);
    }

    /// Implements Ghidra function `FUN_01b531b0` at `0x01B531B0`.
    ///
    /// Requests that the Harmonic Balance dialog be freed when it closes. The
    /// recovered handler has no other state change or external effect.
    #[must_use]
    pub const fn close_action(&self) -> CloseAction {
        CloseAction::Free
    }

    pub const fn request_close_veto(&mut self) {
        self.close_veto = true;
    }

    /// Implements Ghidra function `FUN_01b531c0` at `0x01B531C0`.
    ///
    /// Rejects a close only when the one-shot error marker is set. The marker
    /// is cleared after every query, so the next close is allowed unless a new
    /// error requests another veto.
    pub const fn query_close(&mut self) -> CloseQueryOutcome {
        let outcome = if self.close_veto {
            CloseQueryOutcome::Vetoed
        } else {
            CloseQueryOutcome::Allowed
        };
        self.close_veto = false;
        outcome
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        container(
            column![
                text(TITLE).size(24),
                pick_list(
                    ResultFormat::ALL,
                    Some(self.format),
                    Message::FormatSelected,
                ),
            ]
            .spacing(10),
        )
        .padding(16)
        .width(Length::Fill)
        .into()
    }

    #[must_use]
    pub const fn format(&self) -> ResultFormat {
        self.format
    }

    #[must_use]
    pub fn number_of_harmonics_text(&self) -> &str {
        &self.number_of_harmonics_text
    }

    #[must_use]
    pub fn base_frequency_text(&self) -> &str {
        &self.base_frequency_text
    }

    #[must_use]
    pub const fn analysis_options(&self) -> (bool, u32) {
        (
            self.creation_state.analysis_option_flag,
            self.analysis_option_value,
        )
    }

    #[must_use]
    pub const fn creation_flag(&self) -> bool {
        self.creation_state.creation_flag
    }

    #[must_use]
    pub const fn analysis_attached(&self) -> bool {
        self.creation_state.analysis_attached
    }

    #[must_use]
    pub const fn result_panel_width(&self) -> u32 {
        self.result_panel_width
    }

    #[must_use]
    pub const fn result_column_widths(&self) -> [u32; 3] {
        self.result_column_widths
    }

    #[must_use]
    pub const fn constraints(&self) -> WindowConstraints {
        self.constraints
    }

    #[must_use]
    pub const fn help_context(&self) -> u32 {
        self.help_context
    }

    #[must_use]
    pub fn base_frequencies(&self) -> &[f64] {
        &self.base_frequencies
    }

    #[must_use]
    pub fn harmonic_counts(&self) -> &[i32] {
        &self.harmonic_counts
    }

    #[must_use]
    pub fn output_items(&self) -> &[String] {
        &self.output_items
    }

    #[must_use]
    pub const fn selected_output_index(&self) -> Option<usize> {
        self.selected_output_index
    }

    #[must_use]
    pub const fn calculate_enabled(&self) -> bool {
        self.display_state.calculate_enabled
    }

    #[must_use]
    pub const fn client_height(&self) -> u32 {
        self.client_height
    }

    #[must_use]
    pub const fn result_row_count(&self) -> usize {
        self.result_row_count
    }

    #[must_use]
    pub const fn draw_enabled(&self) -> bool {
        self.display_state.draw_enabled
    }

    #[must_use]
    pub const fn accepted_settings(&self) -> Option<&RememberedSettings> {
        self.accepted_settings.as_ref()
    }

    #[must_use]
    pub const fn modal_result(&self) -> Option<ModalResult> {
        self.modal_result
    }

    #[must_use]
    pub fn options_text(&self) -> &str {
        &self.options_text
    }
}

fn comma_fields(source: &str) -> Vec<&str> {
    if source.trim().is_empty() {
        Vec::new()
    } else {
        source.split(',').map(str::trim).collect()
    }
}

/// Implements Ghidra function `FUN_01b53e60` at `0x01B53E60`.
///
/// Drops the recovered run-error context, removes the shared progress state,
/// and refreshes the main window. It does not restore analysis results or
/// accepted settings. The host owns the progress singleton, so hiding an
/// already absent progress view is a no-op.
pub fn cleanup_failed_run<T>(
    error_context: &mut Option<T>,
    host: &mut impl HarmonicBalanceCalculationHost,
) {
    error_context.take();
    host.hide_progress();
    host.refresh_main_window();
}

/// Implements Ghidra function `FUN_01b54290` at `0x01B54290`.
///
/// Builds the three-column Harmonic Balance result grid and the matching
/// Unicode clipboard text. Negative-frequency records are omitted. Polar mode
/// shows doubled magnitude and phase in degrees. Cartesian mode shows doubled
/// real and negated doubled imaginary coefficients. The recovered grid keeps
/// two spare rows beyond the parsed record count, including omitted records.
#[must_use]
pub fn format_result_table(
    analysis: &HarmonicBalanceAnalysis,
    format: ResultFormat,
    labels: &ResultLabels,
) -> ResultTable {
    let (first_value_header, second_value_header) = match format {
        ResultFormat::AmplitudePhase => (
            format!("{} (C)", labels.amplitude),
            format!("{} (ø)", labels.phase),
        ),
        ResultFormat::AmplitudeAAmplitudeB => (
            format!("{} (A)", labels.amplitude),
            format!("{} (B)", labels.amplitude),
        ),
    };
    let headers = [
        format!("{:>4}", labels.frequency),
        format!("{first_value_header:>17}"),
        format!("{second_value_header:>17}"),
    ];
    let rows = analysis
        .output
        .records
        .iter()
        .filter(|record| record.frequency >= 0.0)
        .filter_map(|record| {
            let value = record.values.first()?;
            let (first, second) = match format {
                ResultFormat::AmplitudePhase => (
                    value.first.hypot(value.second) * 2.0,
                    value.second.atan2(value.first).to_degrees(),
                ),
                ResultFormat::AmplitudeAAmplitudeB => (value.first * 2.0, value.second * -2.0),
            };
            Some([
                format_display_value(record.frequency, 4),
                format!("{:>15}", format_display_value(first, 4)),
                format!("{:>15}", format_display_value(second, 2)),
            ])
        })
        .collect::<Vec<_>>();
    let mut clipboard_text = "\r\n\r\n\r\n\r\n".to_owned();
    append_clipboard_row(&mut clipboard_text, &headers);
    for row in &rows {
        append_clipboard_row(&mut clipboard_text, row);
    }
    ResultTable {
        headers,
        rows,
        grid_row_count: analysis.output.records.len() + 2,
        clipboard_text,
    }
}

fn append_clipboard_row(target: &mut String, cells: &[String; 3]) {
    target.push_str(&cells[0]);
    target.push('\t');
    target.push_str(&cells[1]);
    target.push('\t');
    target.push_str(&cells[2]);
    target.push('\t');
    target.push_str("\r\n");
}

#[cfg(test)]
mod harmonic_balance_dialog_tests;
