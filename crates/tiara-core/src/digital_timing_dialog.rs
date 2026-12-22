//! Digital Timing Analysis settings and dialog validation shared by both interfaces.
use std::fmt;

use crate::numeric_format::{format_display_value, parse_engineering_number};

pub const TITLE: &str = "Digital Timing Analysis";
pub const FORM_RESOURCE: &str = "DTranAnalDlg";
pub const HELP_CONTEXT: u32 = 0x454;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DigitalTimingSettings {
    pub end_time_seconds: f64,
    pub ideal_components: bool,
}

impl Default for DigitalTimingSettings {
    fn default() -> Self {
        Self {
            end_time_seconds: 0.001,
            ideal_components: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    InvalidEndTime,
    NonPositiveEndTime,
    Editor(String),
}

impl fmt::Display for ValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidEndTime => formatter.write_str("Enter a valid end time."),
            Self::NonPositiveEndTime => formatter.write_str("End time must be greater than zero."),
            Self::Editor(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for ValidationError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitOutcome {
    Committed,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalResult {
    Accept,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    EndTimeChanged(String),
    IdealComponentsToggled(bool),
    EndTimeEditorError(String),
    Accept,
    Cancel,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct CloseGuard {
    validation_error: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimingForm {
    committed: DigitalTimingSettings,
    pub end_time_text: String,
    ideal_components: bool,
    close_guard: CloseGuard,
    first_error: Option<ValidationError>,
    modal_result: Option<ModalResult>,
    help_context: u32,
}

impl TimingForm {
    #[must_use]
    pub fn new(settings: DigitalTimingSettings) -> Self {
        let mut window = Self {
            committed: settings,
            end_time_text: String::new(),
            ideal_components: false,
            close_guard: CloseGuard::default(),
            first_error: None,
            modal_result: None,
            help_context: 0,
        };
        window.initialize_form();
        window
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::EndTimeChanged(value) => self.end_time_text = value,
            Message::IdealComponentsToggled(checked) => self.ideal_components = checked,
            Message::EndTimeEditorError(message) => {
                self.report_end_time_editor_error(ValidationError::Editor(message));
            }
            Message::Accept => {
                self.modal_result = Some(ModalResult::Accept);
                self.validate_and_commit();
            }
            Message::Cancel => self.modal_result = Some(ModalResult::Cancel),
        }
    }

    /// Initializes the end-time editor and help context.
    ///
    /// Reimplements Ghidra function `FUN_014f7bc0` at `0x014F7BC0`. It loads
    /// the committed end time and assigns help context `0x454`. It deliberately
    /// leaves the Ideal components checkbox at its resource default instead of
    /// copying the previously shared ideal-mode value.
    pub fn initialize_form(&mut self) {
        self.end_time_text = format_display_value(self.committed.end_time_seconds, 6);
        self.help_context = HELP_CONTEXT;
    }

    /// Reports the first validation error and marks the one-shot close veto.
    ///
    /// Reimplements Ghidra function `FUN_014f7a10` at `0x014F7A10`. A second
    /// error before the close query does not replace the first displayed error.
    pub fn report_validation_error(&mut self, error: ValidationError) {
        if !self.close_guard.validation_error {
            self.first_error = Some(error);
        }
        self.close_guard.validation_error = true;
    }

    /// Ports Ghidra function `FUN_014f7c00` at `0x014F7C00`.
    ///
    /// `EditEndVal.OnError` forwards the float editor's own text to the same
    /// first-error coordinator used by application validation. The coordinator
    /// sets the one-close veto and does not replace an earlier message.
    pub fn report_end_time_editor_error(&mut self, error: ValidationError) {
        self.report_validation_error(error);
    }

    /// Validates and commits Digital Timing Analysis settings.
    ///
    /// Reimplements Ghidra function `FUN_014f7a70` at `0x014F7A70`. End time
    /// must parse as an engineering number in the float editor range and be
    /// greater than zero. A clear error flag commits both end time and ideal
    /// mode. An error preserves both earlier values and does not start analysis.
    pub fn validate_and_commit(&mut self) -> CommitOutcome {
        let parsed = parse_engineering_number(&self.end_time_text).ok();
        let Some(end_time_seconds) =
            parsed.filter(|value| value.is_finite() && value.abs() <= 1.0e50)
        else {
            self.report_end_time_editor_error(ValidationError::InvalidEndTime);
            return CommitOutcome::Rejected;
        };

        if end_time_seconds <= 0.0 {
            self.report_validation_error(ValidationError::NonPositiveEndTime);
        }
        if self.close_guard.validation_error {
            return CommitOutcome::Rejected;
        }

        self.committed.end_time_seconds = end_time_seconds;
        self.committed.ideal_components = self.ideal_components;
        self.first_error = None;
        CommitOutcome::Committed
    }

    /// Applies and clears the Digital Timing dialog close guard.
    ///
    /// Reimplements Ghidra function `FUN_014f7ba0` at `0x014F7BA0`. One close
    /// request is rejected after an error. Clearing the flag lets the next
    /// close request proceed, including a later Cancel request.
    #[must_use]
    pub fn query_close(&mut self) -> bool {
        let can_close = !self.close_guard.validation_error;
        self.close_guard.validation_error = false;
        if !can_close {
            self.first_error = None;
            self.modal_result = None;
        }
        can_close
    }

    #[must_use]
    pub const fn committed(&self) -> DigitalTimingSettings {
        self.committed
    }

    #[must_use]
    pub const fn ideal_components(&self) -> bool {
        self.ideal_components
    }

    #[must_use]
    pub const fn help_context(&self) -> u32 {
        self.help_context
    }

    #[must_use]
    pub const fn first_error(&self) -> Option<&ValidationError> {
        self.first_error.as_ref()
    }

    #[must_use]
    pub const fn modal_result(&self) -> Option<ModalResult> {
        self.modal_result
    }
}
