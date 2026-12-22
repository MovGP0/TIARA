use std::fmt;
use std::fs::File;
use std::io::Read;
use std::path::Path;

#[cfg(test)]
use std::io::Write;

use iced::widget::{button, column, container, pick_list, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length, Task, window};
use rfd::FileDialog;
use tiara_core::numeric_format::parse_engineering_number;
use xmltree::Element as XmlElement;

use crate::shared::window_shell;

pub const TITLE: &str = "Filter Design";
pub const SCREENSHOT: &str = "screenshots/Filter_Design_Window.png";
pub const FORM_RESOURCE: &str = "FilterDesign";
pub const ORIGINAL_FUNCTION: Option<&str> = Some("019d53b0");
const STATUS: &str = "Filter response preview";
const MENUS: &[(&str, &[&str])] = &[
    ("File", &["New", "Open...", "Save", "Save As...", "Close"]),
    ("Design", &["Calculate", "Place", "Load Defaults"]),
    ("View", &["Zoom In", "Zoom Out", "Redraw", "Options..."]),
    ("Help", &["Contents", "Component Help", "About"]),
];
const FLOAT_EDIT_COUNT: usize = 6;
const MINIMUM_FLOAT_EDIT_VALUE: f64 = -1e50;
const MAXIMUM_FLOAT_EDIT_VALUE: f64 = 1e50;
const MINIMUM_ROLL_OFF_FREQUENCY: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterType {
    Lowpass,
    Highpass,
    Bandpass,
    Bandstop,
}

impl FilterType {
    const ALL: [Self; 4] = [
        Self::Lowpass,
        Self::Highpass,
        Self::Bandpass,
        Self::Bandstop,
    ];

    const fn index(self) -> usize {
        match self {
            Self::Lowpass => 0,
            Self::Highpass => 1,
            Self::Bandpass => 2,
            Self::Bandstop => 3,
        }
    }
}

impl TryFrom<usize> for FilterType {
    type Error = SettingsError;

    fn try_from(index: usize) -> Result<Self, Self::Error> {
        Self::ALL
            .get(index)
            .copied()
            .ok_or(SettingsError::InvalidSelection {
                attribute: "Type",
                index,
            })
    }
}

impl fmt::Display for FilterType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Lowpass => "Lowpass",
            Self::Highpass => "Highpass",
            Self::Bandpass => "Bandpass",
            Self::Bandstop => "Bandstop",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveMode {
    Active,
    Passive,
}

impl ActiveMode {
    const ALL: [Self; 2] = [Self::Active, Self::Passive];

    const fn index(self) -> usize {
        match self {
            Self::Active => 0,
            Self::Passive => 1,
        }
    }
}

impl TryFrom<usize> for ActiveMode {
    type Error = SettingsError;

    fn try_from(index: usize) -> Result<Self, Self::Error> {
        Self::ALL
            .get(index)
            .copied()
            .ok_or(SettingsError::InvalidSelection {
                attribute: "Active",
                index,
            })
    }
}

impl fmt::Display for ActiveMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Active => "Active",
            Self::Passive => "Passive",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpampType {
    Ideal,
    Standard,
}

impl OpampType {
    const ALL: [Self; 2] = [Self::Ideal, Self::Standard];

    const fn index(self) -> usize {
        match self {
            Self::Ideal => 0,
            Self::Standard => 1,
        }
    }
}

impl TryFrom<usize> for OpampType {
    type Error = SettingsError;

    fn try_from(index: usize) -> Result<Self, Self::Error> {
        Self::ALL
            .get(index)
            .copied()
            .ok_or(SettingsError::InvalidSelection {
                attribute: "Opamp",
                index,
            })
    }
}

impl fmt::Display for OpampType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Ideal => "Ideal opamp",
            Self::Standard => "Standard opamp",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildTarget {
    Circuit,
    Macro,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpinDirection {
    Increase,
    Decrease,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PreviewActivation {
    Inactive,
    Pending,
    Active,
}

impl BuildTarget {
    const ALL: [Self; 2] = [Self::Circuit, Self::Macro];

    const fn index(self) -> usize {
        match self {
            Self::Circuit => 0,
            Self::Macro => 1,
        }
    }
}

impl TryFrom<usize> for BuildTarget {
    type Error = SettingsError;

    fn try_from(index: usize) -> Result<Self, Self::Error> {
        Self::ALL
            .get(index)
            .copied()
            .ok_or(SettingsError::InvalidSelection {
                attribute: "Build",
                index,
            })
    }
}

impl fmt::Display for BuildTarget {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Circuit => "Tina Circuit",
            Self::Macro => "Tina Macro",
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FilterParameters {
    Lowpass {
        passband_gain_db: f64,
        stopband_gain_db: f64,
        passband_frequency_hz: f64,
        stopband_frequency_hz: f64,
    },
    Highpass {
        passband_gain_db: f64,
        stopband_gain_db: f64,
        passband_frequency_hz: f64,
        stopband_frequency_hz: f64,
    },
    Bandpass {
        passband_gain_db: f64,
        stopband_gains_db: [f64; 2],
        passband_frequencies_hz: [f64; 2],
        stopband_frequencies_hz: [f64; 2],
    },
    Bandstop {
        passband_gains_db: [f64; 2],
        stopband_gain_db: f64,
        passband_frequencies_hz: [f64; 2],
        stopband_frequencies_hz: [f64; 2],
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilterSpecification {
    pub parameters: FilterParameters,
    pub opamp: OpampType,
    pub build_circuit: bool,
    pub build_macro: bool,
    pub active: bool,
}

#[derive(Debug)]
pub enum SettingsError {
    Io(std::io::Error),
    Xml(String),
    MissingFilterElement,
    InvalidNumber {
        attribute: String,
        value: String,
    },
    InvalidSelection {
        attribute: &'static str,
        index: usize,
    },
    InvalidControlValue {
        field: usize,
        value: String,
    },
}

impl fmt::Display for SettingsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => error.fmt(formatter),
            Self::Xml(error) => formatter.write_str(error),
            Self::MissingFilterElement => {
                formatter.write_str("The XML document has no filter element.")
            }
            Self::InvalidNumber { attribute, value } => {
                write!(formatter, "The {attribute} value {value:?} is not valid.")
            }
            Self::InvalidSelection { attribute, index } => write!(
                formatter,
                "The {attribute} selection {index} is not supported."
            ),
            Self::InvalidControlValue { field, value } => write!(
                formatter,
                "Filter value {} ({value:?}) is not valid.",
                field + 1
            ),
        }
    }
}

impl std::error::Error for SettingsError {}

impl From<std::io::Error> for SettingsError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct LoadedSettings {
    values: [f64; FLOAT_EDIT_COUNT],
    filter_type: usize,
    active: usize,
    opamp: usize,
    build: usize,
}

#[derive(Debug, Clone, PartialEq)]
struct FieldMetadata {
    label: &'static str,
    minimum: f64,
    maximum: f64,
    visible: bool,
}

impl FieldMetadata {
    const fn gain(label: &'static str, passband: bool) -> Self {
        Self {
            label,
            minimum: if passband { -30.0 } else { -300.0 },
            maximum: -3.0,
            visible: true,
        }
    }

    const fn frequency(label: &'static str, visible: bool) -> Self {
        Self {
            label,
            minimum: 100.0,
            maximum: 1_000_000.0,
            visible,
        }
    }
}

#[derive(Debug)]
pub struct Window {
    values: [String; FLOAT_EDIT_COUNT],
    spin_bases: [f64; FLOAT_EDIT_COUNT],
    filter_type: FilterType,
    active_mode: ActiveMode,
    opamp: OpampType,
    build_target: BuildTarget,
    fields: [FieldMetadata; FLOAT_EDIT_COUNT],
    roll_off_rates: [Option<f64>; 2],
    staged_specification: Option<FilterSpecification>,
    preview_refresh_count: usize,
    defaults_confirmation_pending: bool,
    close_blocked: bool,
    host_values_loaded: bool,
    preview_activation: PreviewActivation,
    status: String,
}

impl Default for Window {
    fn default() -> Self {
        let mut window = Self {
            values: std::array::from_fn(|_| String::new()),
            spin_bases: [0.0; FLOAT_EDIT_COUNT],
            filter_type: FilterType::Lowpass,
            active_mode: ActiveMode::Active,
            opamp: OpampType::Ideal,
            build_target: BuildTarget::Circuit,
            fields: lowpass_fields(),
            roll_off_rates: [None, None],
            staged_specification: None,
            preview_refresh_count: 0,
            defaults_confirmation_pending: false,
            close_blocked: false,
            host_values_loaded: false,
            preview_activation: PreviewActivation::Inactive,
            status: STATUS.to_owned(),
        };
        window.initialize_form();
        let _ = window.refresh_staged_preview();
        window
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    TextChanged(usize, String),
    FilterTypeSelected(FilterType),
    ApproximationChanged,
    ActiveModeSelected(ActiveMode),
    OpampSelected(OpampType),
    BuildTargetSelected(BuildTarget),
    Load,
    Save,
    LoadDefaults,
    DefaultsDecision(bool),
    FirstValueSpinDown,
    FirstValueSpinUp,
    FirstValueError(String),
    SecondValueError(String),
    ThirdValueError(String),
    FourthValueError(String),
    FifthValueError(String),
    SixthValueError(String),
    SpinValue(usize, SpinDirection),
    Accept,
    CloseRequested,
    NoOp,
}

impl Window {
    /// Initializes the Filter Design form and its owned support state.
    ///
    /// Implements Ghidra function `FUN_019d53b0` at `0x019D53B0`.
    /// Rust arrays and optional values replace the recovered owned lists and
    /// calculation object. The method clears transient confirmation and close
    /// guards, then applies the selected filter type with its default values.
    pub fn initialize_form(&mut self) {
        self.defaults_confirmation_pending = false;
        self.close_blocked = false;
        self.host_values_loaded = false;
        self.preview_activation = PreviewActivation::Inactive;
        self.staged_specification = None;
        self.apply_selected_type(true);
    }

    /// Releases all state owned by the Filter Design form.
    ///
    /// Implements Ghidra function `FUN_019d54a0` at `0x019D54A0`.
    /// Consuming the window lets Rust drop the control collection, formatting
    /// support, staged calculation state, and all other dialog-owned values in
    /// one ownership operation.
    pub fn on_destroy(self) {
        drop(self);
    }

    /// Prepares the Filter Design form when it becomes visible.
    ///
    /// Implements Ghidra function `FUN_019d54e0` at `0x019D54E0`.
    /// When no host specification was loaded, the method reapplies defaults
    /// for the selected filter type. Both paths then rebuild the staged
    /// preview from the current typed controls.
    ///
    /// # Errors
    ///
    /// Returns the first invalid required control value.
    pub fn on_show(&mut self) -> Result<(), SettingsError> {
        if !self.host_values_loaded {
            self.apply_selected_type(true);
        }
        self.refresh_staged_preview()
    }

    /// Requests preview activation on the next form-activation event.
    pub const fn defer_preview_activation(&mut self) {
        self.preview_activation = PreviewActivation::Pending;
    }

    /// Activates the preview control when a deferred refresh is pending.
    ///
    /// Implements Ghidra function `FUN_019d5580` at `0x019D5580`.
    /// With no pending activation, the method is a no-op. Otherwise it marks
    /// the preview active; iced redraws the view after the state update.
    pub const fn on_activate(&mut self) {
        if matches!(self.preview_activation, PreviewActivation::Pending) {
            self.preview_activation = PreviewActivation::Active;
        }
    }

    /// Handles the deferred Filter Design activation timer.
    ///
    /// Implements Ghidra function `FUN_019d55a0` at `0x019D55A0`.
    /// The timer deactivates the preview, clears any pending activation state,
    /// and asks iced to restore focus to the supplied window.
    pub fn on_activation_timer(&mut self, window_id: window::Id) -> Task<Message> {
        self.preview_activation = PreviewActivation::Inactive;
        window::gain_focus(window_id)
    }

    pub fn update(&mut self, message: Message) -> bool {
        match message {
            message @ (Message::TextChanged(..)
            | Message::FilterTypeSelected(_)
            | Message::ApproximationChanged
            | Message::ActiveModeSelected(_)
            | Message::OpampSelected(_)
            | Message::BuildTargetSelected(_)) => self.update_design_controls(message),
            message @ (Message::Load
            | Message::Save
            | Message::LoadDefaults
            | Message::DefaultsDecision(_)) => self.update_file_and_defaults(&message),
            message @ (Message::FirstValueSpinDown | Message::FirstValueSpinUp) => {
                self.update_first_value_spin(&message);
            }
            message @ (Message::FirstValueError(_)
            | Message::SecondValueError(_)
            | Message::ThirdValueError(_)
            | Message::FourthValueError(_)
            | Message::FifthValueError(_)
            | Message::SixthValueError(_)) => self.update_value_error(message),
            Message::SpinValue(index, direction) => self.update_spin_value(index, direction),
            Message::Accept => {
                let _ = self.accept_click();
            }
            Message::CloseRequested => return self.query_close(),
            Message::NoOp => {}
        }
        true
    }

    fn update_design_controls(&mut self, message: Message) {
        match message {
            Message::TextChanged(index, value) => {
                if let Some(field) = self.values.get_mut(index) {
                    *field = value;
                }
            }
            Message::FilterTypeSelected(filter_type) => {
                self.filter_type = filter_type;
                if let Err(error) = self.design_selection_changed() {
                    self.status = error.to_string();
                }
            }
            Message::ApproximationChanged => {
                if let Err(error) = self.design_selection_changed() {
                    self.status = error.to_string();
                }
            }
            Message::ActiveModeSelected(active_mode) => self.active_mode = active_mode,
            Message::OpampSelected(opamp) => self.opamp = opamp,
            Message::BuildTargetSelected(build_target) => self.build_target = build_target,
            _ => unreachable!("message is not a Filter Design control"),
        }
    }

    fn update_file_and_defaults(&mut self, message: &Message) {
        match message {
            Message::Load => self.load_click(),
            Message::Save => self.save_click(),
            Message::LoadDefaults => self.defaults_confirmation_pending = true,
            Message::DefaultsDecision(confirmed) => self.answer_defaults_confirmation(*confirmed),
            _ => unreachable!("message is not a Filter Design file or defaults action"),
        }
    }

    fn update_first_value_spin(&mut self, message: &Message) {
        match message {
            Message::FirstValueSpinDown => {
                if let Err(error) = self.spin_first_value_down() {
                    self.status = error.to_string();
                }
            }
            Message::FirstValueSpinUp => {
                if let Err(error) = self.spin_first_value_up() {
                    self.status = error.to_string();
                }
            }
            _ => unreachable!("message is not a first-value spin action"),
        }
    }

    fn update_value_error(&mut self, message: Message) {
        match message {
            Message::FirstValueError(message) => self.report_first_value_error(message),
            Message::SecondValueError(message) => self.report_second_value_error(message),
            Message::ThirdValueError(message) => self.report_third_value_error(message),
            Message::FourthValueError(message) => self.report_fourth_value_error(message),
            Message::FifthValueError(message) => self.report_fifth_value_error(message),
            Message::SixthValueError(message) => self.report_sixth_value_error(message),
            _ => unreachable!("message is not a Filter Design value error"),
        }
    }

    fn update_spin_value(&mut self, index: usize, direction: SpinDirection) {
        let result = match (index, direction) {
            (1, SpinDirection::Increase) => self.spin_second_value_down(),
            (1, SpinDirection::Decrease) => self.spin_second_value_up(),
            (2, SpinDirection::Decrease) => self.spin_third_value_down(),
            (2, SpinDirection::Increase) => self.spin_third_value_up(),
            (3, SpinDirection::Decrease) => self.spin_fourth_value_down(),
            (3, SpinDirection::Increase) => self.spin_fourth_value_up(),
            (4, SpinDirection::Decrease) => self.spin_fifth_value_down(),
            (4, SpinDirection::Increase) => self.spin_fifth_value_up(),
            (5, SpinDirection::Decrease) => self.spin_sixth_value_down(),
            (5, SpinDirection::Increase) => self.spin_sixth_value_up(),
            _ => self.spin_value(index, direction),
        };
        if let Err(error) = result {
            self.status = error.to_string();
        }
    }

    /// Decides whether the current close request can continue.
    ///
    /// Implements Ghidra function `FUN_019d5390` at `0x019D5390`.
    /// A pending validation block rejects one close request. The method then
    /// clears the block so a later request can run after the caller handles the
    /// validation result.
    #[must_use]
    pub const fn query_close(&mut self) -> bool {
        let can_close = !self.close_blocked;
        self.close_blocked = false;
        can_close
    }

    /// Recalculates derived values when the first numeric control gains focus.
    ///
    /// Implements Ghidra function `FUN_019d6140` at `0x019D6140`.
    /// Invalid or too-small frequency text leaves the last derived value
    /// unchanged, as defined by the shared roll-off calculator.
    pub fn first_value_entered(&mut self) {
        self.update_roll_off_rates();
    }

    /// Recalculates derived values when the second numeric control gains focus.
    ///
    /// Implements Ghidra function `FUN_019d6180` at `0x019D6180`.
    /// Invalid or too-small frequency text leaves the last derived value
    /// unchanged, as defined by the shared roll-off calculator.
    pub fn second_value_entered(&mut self) {
        self.update_roll_off_rates();
    }

    /// Recalculates derived values when the third numeric control gains focus.
    ///
    /// Implements Ghidra function `FUN_019d61c0` at `0x019D61C0`.
    /// Invalid or too-small frequency text leaves the last derived value
    /// unchanged, as defined by the shared roll-off calculator.
    pub fn third_value_entered(&mut self) {
        self.update_roll_off_rates();
    }

    /// Recalculates derived values when the fourth numeric control gains focus.
    ///
    /// Implements Ghidra function `FUN_019d6200` at `0x019D6200`.
    /// Invalid or too-small frequency text leaves the last derived value
    /// unchanged, as defined by the shared roll-off calculator.
    pub fn fourth_value_entered(&mut self) {
        self.update_roll_off_rates();
    }

    /// Recalculates derived values when the fifth numeric control gains focus.
    ///
    /// Implements Ghidra function `FUN_019d6210` at `0x019D6210`.
    /// Invalid or too-small frequency text leaves the last derived value
    /// unchanged, as defined by the shared roll-off calculator.
    pub fn fifth_value_entered(&mut self) {
        self.update_roll_off_rates();
    }

    /// Recalculates derived values when the sixth numeric control gains focus.
    ///
    /// Implements Ghidra function `FUN_019d6220` at `0x019D6220`.
    /// Invalid or too-small frequency text leaves the last derived value
    /// unchanged, as defined by the shared roll-off calculator.
    pub fn sixth_value_entered(&mut self) {
        self.update_roll_off_rates();
    }

    /// Reports the first error from the first numeric control in one frame.
    ///
    /// Implements Ghidra function `FUN_019d6150` at `0x019D6150`.
    /// The first message updates the dialog status and blocks one close
    /// request. Later messages are ignored until [`Self::query_close`] clears
    /// the latch.
    pub fn report_first_value_error(&mut self, message: impl Into<String>) {
        self.report_control_error(message);
    }

    /// Reports the second numeric control's error through the frame latch.
    ///
    /// Implements Ghidra function `FUN_019d6190` at `0x019D6190`.
    /// This control shares the first-error and one-close-block behavior with
    /// the other numeric controls.
    pub fn report_second_value_error(&mut self, message: impl Into<String>) {
        self.report_control_error(message);
    }

    /// Reports the third numeric control's error through the frame latch.
    ///
    /// Implements Ghidra function `FUN_019d61d0` at `0x019D61D0`.
    /// This control shares the first-error and one-close-block behavior with
    /// the other numeric controls.
    pub fn report_third_value_error(&mut self, message: impl Into<String>) {
        self.report_control_error(message);
    }

    /// Reports the fourth numeric control's error through the frame latch.
    ///
    /// Implements Ghidra function `FUN_019d6230` at `0x019D6230`.
    /// This control shares the first-error and one-close-block behavior with
    /// the other numeric controls.
    pub fn report_fourth_value_error(&mut self, message: impl Into<String>) {
        self.report_control_error(message);
    }

    /// Reports the fifth numeric control's error through the frame latch.
    ///
    /// Implements Ghidra function `FUN_019d6260` at `0x019D6260`.
    /// This control shares the first-error and one-close-block behavior with
    /// the other numeric controls.
    pub fn report_fifth_value_error(&mut self, message: impl Into<String>) {
        self.report_control_error(message);
    }

    /// Reports the sixth numeric control's error through the frame latch.
    ///
    /// Implements Ghidra function `FUN_019d6290` at `0x019D6290`.
    /// This control shares the first-error and one-close-block behavior with
    /// the other numeric controls.
    pub fn report_sixth_value_error(&mut self, message: impl Into<String>) {
        self.report_control_error(message);
    }

    fn report_control_error(&mut self, message: impl Into<String>) {
        if !self.close_blocked {
            self.status = message.into();
        }
        self.close_blocked = true;
    }

    /// Refreshes the staged preview when the first numeric control loses focus.
    ///
    /// Implements Ghidra function `FUN_019d6170` at `0x019D6170`.
    ///
    /// # Errors
    ///
    /// Returns the first invalid required control value.
    pub fn first_value_exited(&mut self) -> Result<(), SettingsError> {
        self.refresh_staged_preview()
    }

    /// Refreshes the staged preview when the second numeric control loses focus.
    ///
    /// Implements Ghidra function `FUN_019d61b0` at `0x019D61B0`.
    ///
    /// # Errors
    ///
    /// Returns the first invalid required control value.
    pub fn second_value_exited(&mut self) -> Result<(), SettingsError> {
        self.refresh_staged_preview()
    }

    /// Refreshes the staged preview when the third numeric control loses focus.
    ///
    /// Implements Ghidra function `FUN_019d61f0` at `0x019D61F0`.
    ///
    /// # Errors
    ///
    /// Returns the first invalid required control value.
    pub fn third_value_exited(&mut self) -> Result<(), SettingsError> {
        self.refresh_staged_preview()
    }

    /// Refreshes the staged preview when the fourth numeric control loses focus.
    ///
    /// Implements Ghidra function `FUN_019d6250` at `0x019D6250`.
    ///
    /// # Errors
    ///
    /// Returns the first invalid required control value.
    pub fn fourth_value_exited(&mut self) -> Result<(), SettingsError> {
        self.refresh_staged_preview()
    }

    /// Refreshes the staged preview when the fifth numeric control loses focus.
    ///
    /// Implements Ghidra function `FUN_019d6280` at `0x019D6280`.
    ///
    /// # Errors
    ///
    /// Returns the first invalid required control value.
    pub fn fifth_value_exited(&mut self) -> Result<(), SettingsError> {
        self.refresh_staged_preview()
    }

    /// Refreshes the staged preview when the sixth numeric control loses focus.
    ///
    /// Implements Ghidra function `FUN_019d62b0` at `0x019D62B0`.
    ///
    /// # Errors
    ///
    /// Returns the first invalid required control value.
    pub fn sixth_value_exited(&mut self) -> Result<(), SettingsError> {
        self.refresh_staged_preview()
    }

    /// Implements Ghidra function `FUN_019d45b0` at `0x019D45B0`.
    ///
    /// The maintained `xmltree` crate supplies the XML DOM adapter. All six
    /// iced text values are written unchanged, including hidden values. The
    /// file is written directly and errors are returned without local retry.
    ///
    /// # Errors
    ///
    /// Returns an I/O or XML serialization error.
    pub fn save_settings(&self, path: &Path) -> Result<(), SettingsError> {
        let filter = self.settings_element();
        let file = File::create(path)?;
        filter
            .write(file)
            .map_err(|error| SettingsError::Xml(error.to_string()))
    }

    /// Implements Ghidra function `FUN_019d4960` at `0x019D4960`.
    ///
    /// Parsed values are written to the six iced text controls before the four
    /// selector values. The shared type helper then changes labels and rates
    /// without loading defaults or refreshing the staged preview.
    fn apply_loaded_settings(&mut self, settings: &LoadedSettings) -> Result<(), SettingsError> {
        for (target, value) in self.values.iter_mut().zip(settings.values) {
            *target = value.to_string();
        }
        self.filter_type = FilterType::try_from(settings.filter_type)?;
        self.active_mode = ActiveMode::try_from(settings.active)?;
        self.opamp = OpampType::try_from(settings.opamp)?;
        self.build_target = BuildTarget::try_from(settings.build)?;
        self.apply_selected_type(false);
        Ok(())
    }

    /// Implements Ghidra function `FUN_019d4f40` at `0x019D4F40`.
    ///
    /// Iced owns the confirmation state. A negative answer changes no filter
    /// state. A positive answer selects Lowpass, loads its defaults, collects
    /// the staged specification, and refreshes the preview bookkeeping.
    pub fn answer_defaults_confirmation(&mut self, confirmed: bool) {
        self.defaults_confirmation_pending = false;
        if !confirmed {
            return;
        }
        self.filter_type = FilterType::Lowpass;
        self.apply_selected_type(true);
        let _ = self.refresh_staged_preview();
    }

    /// Implements Ghidra function `FUN_019d5000` at `0x019D5000`.
    ///
    /// The maintained `rfd::FileDialog` supplies an unconfigured native Open
    /// dialog. Cancellation is a no-op. An accepted path is passed unchanged
    /// to the shared load adapter.
    pub fn load_click(&mut self) {
        let selection = FileDialog::new().pick_file();
        self.handle_load_selection(selection.as_deref());
    }

    /// Implements Ghidra function `FUN_019d5090` at `0x019D5090`.
    ///
    /// The maintained `rfd::FileDialog` supplies an unconfigured native Save
    /// dialog. Cancellation does not read controls or write a file. The
    /// accepted path is passed unchanged to the shared XML writer.
    pub fn save_click(&mut self) {
        let selection = FileDialog::new().save_file();
        self.handle_save_selection(selection.as_deref());
    }

    /// Implements Ghidra function `FUN_019d5d90` at `0x019D5D90`.
    ///
    /// Rust enums select the type-specific labels, visibility, numeric
    /// metadata, and defaults. Passing `false` preserves all control values.
    pub fn apply_selected_type(&mut self, load_defaults: bool) {
        self.fields = match self.filter_type {
            FilterType::Lowpass => lowpass_fields(),
            FilterType::Highpass => highpass_fields(),
            FilterType::Bandpass => bandpass_fields(),
            FilterType::Bandstop => bandstop_fields(),
        };
        if load_defaults {
            let defaults = match self.filter_type {
                FilterType::Lowpass => [-3.0, -50.0, 10_000.0, 100_000.0, 0.0, 0.0],
                FilterType::Highpass => [-50.0, -3.0, 10_000.0, 100_000.0, 0.0, 0.0],
                FilterType::Bandpass => [-50.0, -3.0, 1_000.0, 20_000.0, 40_000.0, 100_000.0],
                FilterType::Bandstop => [-3.0, -50.0, 1_000.0, 20_000.0, 40_000.0, 100_000.0],
            };
            let visible_count = if matches!(
                self.filter_type,
                FilterType::Bandpass | FilterType::Bandstop
            ) {
                FLOAT_EDIT_COUNT
            } else {
                4
            };
            for (target, value) in self.values[..visible_count]
                .iter_mut()
                .zip(defaults[..visible_count].iter())
            {
                *target = value.to_string();
            }
            self.active_mode = ActiveMode::Active;
            self.opamp = OpampType::Ideal;
            self.build_target = BuildTarget::Circuit;
        }
        self.spin_bases = std::array::from_fn(|index| {
            parse_engineering_number(&self.values[index]).unwrap_or_default()
        });
        self.update_roll_off_rates();
    }

    /// Applies defaults and refreshes the preview after a design selection changes.
    ///
    /// Implements Ghidra function `FUN_019d6480` at `0x019D6480` for both the
    /// filter-type and approximation change events. The recovered approximation
    /// list has one Butterworth item, but selecting it still runs this path.
    ///
    /// # Errors
    ///
    /// Returns a validation error if the selected type has invalid defaults.
    pub fn design_selection_changed(&mut self) -> Result<(), SettingsError> {
        self.apply_selected_type(true);
        self.refresh_staged_preview()
    }

    /// Applies the first filter value's recovered spin-down event.
    ///
    /// Implements Ghidra function `FUN_019d5210` at `0x019D5210`.
    /// The event adds ten percent of the captured value magnitude. The value
    /// changes only when the candidate remains within its field limits. The
    /// staged preview refresh runs in both the changed and unchanged cases.
    ///
    /// # Errors
    ///
    /// Returns the shared preview validation error when a required control is
    /// invalid.
    pub fn spin_first_value_down(&mut self) -> Result<(), SettingsError> {
        self.spin_value(0, SpinDirection::Increase)
    }

    /// Applies the first filter value's recovered spin-up event.
    ///
    /// Implements Ghidra function `FUN_019d5230` at `0x019D5230`.
    /// The event subtracts ten percent of the captured value magnitude. The
    /// value changes only when the candidate remains within its field limits.
    /// The staged preview refresh runs in both cases.
    ///
    /// # Errors
    ///
    /// Returns the shared preview validation error when a required control is
    /// invalid.
    pub fn spin_first_value_up(&mut self) -> Result<(), SettingsError> {
        self.spin_value(0, SpinDirection::Decrease)
    }

    /// Applies the second filter value's recovered spin-down event.
    ///
    /// Implements Ghidra function `FUN_019d5250` at `0x019D5250`.
    /// The event adds ten percent of the captured value magnitude and always
    /// refreshes the staged preview after the bounded update attempt.
    ///
    /// # Errors
    ///
    /// Returns the shared preview validation error when a required control is
    /// invalid.
    pub fn spin_second_value_down(&mut self) -> Result<(), SettingsError> {
        self.spin_value(1, SpinDirection::Increase)
    }

    /// Applies the second filter value's recovered spin-up event.
    ///
    /// Implements Ghidra function `FUN_019d5270` at `0x019D5270`.
    /// The event subtracts ten percent of the captured value magnitude and
    /// always refreshes the staged preview after the bounded update attempt.
    ///
    /// # Errors
    ///
    /// Returns the shared preview validation error when a required control is
    /// invalid.
    pub fn spin_second_value_up(&mut self) -> Result<(), SettingsError> {
        self.spin_value(1, SpinDirection::Decrease)
    }

    /// Applies the third filter value's recovered spin-down event.
    ///
    /// Implements Ghidra function `FUN_019d5290` at `0x019D5290`.
    /// This control's down event uses the recovered decrease direction. It
    /// subtracts one tenth of the captured magnitude and always refreshes the
    /// staged preview after the bounded update attempt.
    ///
    /// # Errors
    ///
    /// Returns the shared preview validation error when a required control is
    /// invalid.
    pub fn spin_third_value_down(&mut self) -> Result<(), SettingsError> {
        self.spin_value(2, SpinDirection::Decrease)
    }

    /// Applies the third filter value's recovered spin-up event.
    ///
    /// Implements Ghidra function `FUN_019d52b0` at `0x019D52B0`.
    /// This control's up event uses the recovered increase direction. It adds
    /// one tenth of the captured magnitude and always refreshes the staged
    /// preview after the bounded update attempt.
    ///
    /// # Errors
    ///
    /// Returns the shared preview validation error when a required control is
    /// invalid.
    pub fn spin_third_value_up(&mut self) -> Result<(), SettingsError> {
        self.spin_value(2, SpinDirection::Increase)
    }

    /// Applies the fourth filter value's recovered spin-down event.
    ///
    /// Implements Ghidra function `FUN_019d52d0` at `0x019D52D0`.
    /// This control's down event uses the recovered decrease direction. It
    /// subtracts one tenth of the captured magnitude and always refreshes the
    /// staged preview after the bounded update attempt.
    ///
    /// # Errors
    ///
    /// Returns the shared preview validation error when a required control is
    /// invalid.
    pub fn spin_fourth_value_down(&mut self) -> Result<(), SettingsError> {
        self.spin_value(3, SpinDirection::Decrease)
    }

    /// Applies the fourth filter value's recovered spin-up event.
    ///
    /// Implements Ghidra function `FUN_019d52f0` at `0x019D52F0`.
    /// This control's up event uses the recovered increase direction. It adds
    /// one tenth of the captured magnitude and always refreshes the staged
    /// preview after the bounded update attempt.
    ///
    /// # Errors
    ///
    /// Returns the shared preview validation error when a required control is
    /// invalid.
    pub fn spin_fourth_value_up(&mut self) -> Result<(), SettingsError> {
        self.spin_value(3, SpinDirection::Increase)
    }

    /// Applies the fifth filter value's recovered spin-down event.
    ///
    /// Implements Ghidra function `FUN_019d5310` at `0x019D5310`.
    /// This band-filter control's down event uses the recovered decrease
    /// direction. It subtracts one tenth of the captured magnitude and always
    /// refreshes the staged preview after the bounded update attempt.
    ///
    /// # Errors
    ///
    /// Returns the shared preview validation error when a required control is
    /// invalid.
    pub fn spin_fifth_value_down(&mut self) -> Result<(), SettingsError> {
        self.spin_value(4, SpinDirection::Decrease)
    }

    /// Applies the fifth filter value's recovered spin-up event.
    ///
    /// Implements Ghidra function `FUN_019d5330` at `0x019D5330`.
    /// This band-filter control's up event uses the recovered increase
    /// direction. It adds one tenth of the captured magnitude and always
    /// refreshes the staged preview after the bounded update attempt.
    ///
    /// # Errors
    ///
    /// Returns the shared preview validation error when a required control is
    /// invalid.
    pub fn spin_fifth_value_up(&mut self) -> Result<(), SettingsError> {
        self.spin_value(4, SpinDirection::Increase)
    }

    /// Applies the sixth filter value's recovered spin-down event.
    ///
    /// Implements Ghidra function `FUN_019d5350` at `0x019D5350`.
    /// This band-filter control's down event uses the recovered decrease
    /// direction. It subtracts one tenth of the captured magnitude and always
    /// refreshes the staged preview after the bounded update attempt.
    ///
    /// # Errors
    ///
    /// Returns the shared preview validation error when a required control is
    /// invalid.
    pub fn spin_sixth_value_down(&mut self) -> Result<(), SettingsError> {
        self.spin_value(5, SpinDirection::Decrease)
    }

    /// Applies the sixth filter value's recovered spin-up event.
    ///
    /// Implements Ghidra function `FUN_019d5370` at `0x019D5370`.
    /// This band-filter control's up event uses the recovered increase
    /// direction. It adds one tenth of the captured magnitude and always
    /// refreshes the staged preview after the bounded update attempt.
    ///
    /// # Errors
    ///
    /// Returns the shared preview validation error when a required control is
    /// invalid.
    pub fn spin_sixth_value_up(&mut self) -> Result<(), SettingsError> {
        self.spin_value(5, SpinDirection::Increase)
    }

    fn spin_value(&mut self, index: usize, direction: SpinDirection) -> Result<(), SettingsError> {
        let current = parse_engineering_number(&self.values[index]).map_err(|_| {
            SettingsError::InvalidControlValue {
                field: index,
                value: self.values[index].clone(),
            }
        })?;
        let step = self.spin_bases[index].abs() / 10.0;
        let candidate = match direction {
            SpinDirection::Increase => current + step,
            SpinDirection::Decrease => current - step,
        };
        if (self.fields[index].minimum..=self.fields[index].maximum).contains(&candidate) {
            self.values[index] = candidate.to_string();
        }
        self.refresh_staged_preview()
    }

    /// Implements Ghidra function `FUN_019d62c0` at `0x019D62C0`.
    ///
    /// The method collects current iced controls into the dialog-owned staged
    /// specification, marks one synchronous preview refresh, and recalculates
    /// the derived roll-off display. It performs no persistence or synthesis.
    ///
    /// # Errors
    ///
    /// Returns the first invalid required control value.
    pub fn refresh_staged_preview(&mut self) -> Result<(), SettingsError> {
        let specification = self.collect_controls()?;
        self.staged_specification = Some(specification);
        self.preview_refresh_count += 1;
        self.update_roll_off_rates();
        STATUS.clone_into(&mut self.status);
        Ok(())
    }

    /// Implements Ghidra function `FUN_019d6360` at `0x019D6360`.
    ///
    /// The custom OK handler only delegates to the control collector and
    /// replaces the dialog-owned staged record. Modal acceptance remains the
    /// responsibility of the surrounding iced window shell.
    ///
    /// # Errors
    ///
    /// Returns the first invalid required control value.
    pub fn accept_click(&mut self) -> Result<(), SettingsError> {
        match self.collect_controls() {
            Ok(specification) => {
                self.staged_specification = Some(specification);
                STATUS.clone_into(&mut self.status);
                Ok(())
            }
            Err(error) => {
                self.status = error.to_string();
                Err(error)
            }
        }
    }

    /// Implements Ghidra function `FUN_019d6510` at `0x019D6510`.
    ///
    /// The existing `tiara-core` engineering-number parser supplies numeric
    /// input conversion. Rust enums then map the type-specific values and
    /// complementary build flags. Non-Lowpass types force active operation.
    ///
    /// # Errors
    ///
    /// Returns the first invalid or out-of-range visible numeric control.
    pub fn collect_controls(&self) -> Result<FilterSpecification, SettingsError> {
        let mut values = [0.0; FLOAT_EDIT_COUNT];
        for (index, field) in self
            .fields
            .iter()
            .enumerate()
            .filter(|(_, field)| field.visible)
        {
            let value = parse_engineering_number(&self.values[index]).map_err(|_| {
                SettingsError::InvalidControlValue {
                    field: index,
                    value: self.values[index].clone(),
                }
            })?;
            if !value.is_finite()
                || !(MINIMUM_FLOAT_EDIT_VALUE..=MAXIMUM_FLOAT_EDIT_VALUE).contains(&value)
                || !(field.minimum..=field.maximum).contains(&value)
            {
                return Err(SettingsError::InvalidControlValue {
                    field: index,
                    value: self.values[index].clone(),
                });
            }
            values[index] = value;
        }
        let parameters = match self.filter_type {
            FilterType::Lowpass => FilterParameters::Lowpass {
                passband_gain_db: values[0],
                stopband_gain_db: values[1],
                passband_frequency_hz: values[2],
                stopband_frequency_hz: values[3],
            },
            FilterType::Highpass => FilterParameters::Highpass {
                passband_gain_db: values[1],
                stopband_gain_db: values[0],
                passband_frequency_hz: values[3],
                stopband_frequency_hz: values[2],
            },
            FilterType::Bandpass => FilterParameters::Bandpass {
                passband_gain_db: values[1],
                stopband_gains_db: [values[0], values[0]],
                passband_frequencies_hz: [values[3], values[4]],
                stopband_frequencies_hz: [values[2], values[5]],
            },
            FilterType::Bandstop => FilterParameters::Bandstop {
                passband_gains_db: [values[0], values[0]],
                stopband_gain_db: values[1],
                passband_frequencies_hz: [values[2], values[5]],
                stopband_frequencies_hz: [values[3], values[4]],
            },
        };
        Ok(FilterSpecification {
            parameters,
            opamp: self.opamp,
            build_circuit: self.build_target == BuildTarget::Circuit,
            build_macro: self.build_target == BuildTarget::Macro,
            active: self.filter_type != FilterType::Lowpass
                || self.active_mode == ActiveMode::Active,
        })
    }

    fn handle_load_selection(&mut self, selection: Option<&Path>) {
        let Some(path) = selection else {
            return;
        };
        match Self::read_settings(path).and_then(|settings| self.apply_loaded_settings(&settings)) {
            Ok(()) => STATUS.clone_into(&mut self.status),
            Err(error) => self.status = error.to_string(),
        }
    }

    fn handle_save_selection(&mut self, selection: Option<&Path>) {
        let Some(path) = selection else {
            return;
        };
        match self.save_settings(path) {
            Ok(()) => STATUS.clone_into(&mut self.status),
            Err(error) => self.status = error.to_string(),
        }
    }

    fn read_settings(path: &Path) -> Result<LoadedSettings, SettingsError> {
        Self::parse_settings(File::open(path)?)
    }

    fn parse_settings(reader: impl Read) -> Result<LoadedSettings, SettingsError> {
        let document =
            XmlElement::parse(reader).map_err(|error| SettingsError::Xml(error.to_string()))?;
        let filter = if document.name == "filter" {
            &document
        } else {
            document
                .get_child("filter")
                .ok_or(SettingsError::MissingFilterElement)?
        };
        let mut values = [0.0; FLOAT_EDIT_COUNT];
        for (index, value) in values.iter_mut().enumerate() {
            let attribute = format!("FloatEdit{index}");
            let source = filter.attributes.get(&attribute).map_or("", String::as_str);
            *value = if source.is_empty() {
                0.0
            } else {
                parse_engineering_number(source).map_err(|_| SettingsError::InvalidNumber {
                    attribute,
                    value: source.to_owned(),
                })?
            };
        }
        Ok(LoadedSettings {
            values,
            filter_type: parse_index_attribute(filter, "Type"),
            active: parse_index_attribute(filter, "Active"),
            opamp: parse_index_attribute(filter, "Opamp"),
            build: parse_index_attribute(filter, "Build"),
        })
    }

    #[cfg(test)]
    fn write_settings(&self, writer: impl Write) -> Result<(), SettingsError> {
        self.settings_element()
            .write(writer)
            .map_err(|error| SettingsError::Xml(error.to_string()))
    }

    fn settings_element(&self) -> XmlElement {
        let mut filter = XmlElement::new("filter");
        for (index, value) in self.values.iter().enumerate() {
            filter
                .attributes
                .insert(format!("FloatEdit{index}"), value.clone());
        }
        filter
            .attributes
            .insert("Type".to_owned(), self.filter_type.index().to_string());
        filter
            .attributes
            .insert("Active".to_owned(), self.active_mode.index().to_string());
        filter
            .attributes
            .insert("Opamp".to_owned(), self.opamp.index().to_string());
        filter
            .attributes
            .insert("Build".to_owned(), self.build_target.index().to_string());
        filter
    }

    fn update_roll_off_rates(&mut self) {
        let parsed = std::array::from_fn::<_, FLOAT_EDIT_COUNT, _>(|index| {
            parse_engineering_number(&self.values[index]).ok()
        });
        let required = match self.filter_type {
            FilterType::Lowpass | FilterType::Highpass => 4,
            FilterType::Bandpass | FilterType::Bandstop => FLOAT_EDIT_COUNT,
        };
        if parsed[..required].iter().any(Option::is_none) {
            return;
        }
        let values = parsed.map(Option::unwrap_or_default);
        let result = match self.filter_type {
            FilterType::Lowpass | FilterType::Highpass => {
                [roll_off(values[1] - values[0], values[3], values[2]), None]
            }
            FilterType::Bandpass => [
                roll_off(values[1] - values[0], values[3], values[2]),
                roll_off(values[1] - values[0], values[5], values[3]),
            ],
            FilterType::Bandstop => [
                roll_off(values[0] - values[1], values[3], values[2]),
                roll_off(values[0] - values[1], values[5], values[3]),
            ],
        };
        if let Some(rate) = result[0] {
            self.roll_off_rates[0] = Some(rate);
        }
        if matches!(
            self.filter_type,
            FilterType::Bandpass | FilterType::Bandstop
        ) {
            if let Some(rate) = result[1] {
                self.roll_off_rates[1] = Some(rate);
            }
        }
    }

    /// Builds the controls associated with `SCREENSHOT` and `FORM_RESOURCE`.
    /// `ORIGINAL_FUNCTION` preserves the recovered function connection when available.
    pub fn view(&self) -> Element<'_, Message> {
        let menu = window_shell::menu_bar(MENUS, Message::NoOp);
        let toolbar = filter_toolbar();
        let mut controls = column![
            labeled_pick_list(
                "Type",
                &FilterType::ALL,
                self.filter_type,
                Message::FilterTypeSelected
            ),
            labeled_pick_list(
                "Active/passive filter",
                &ActiveMode::ALL,
                self.active_mode,
                Message::ActiveModeSelected
            ),
            row![
                text("Approximation").width(Length::FillPortion(2)),
                text("Butterworth").width(Length::FillPortion(3))
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            labeled_pick_list(
                "OPAMP type",
                &OpampType::ALL,
                self.opamp,
                Message::OpampSelected
            ),
            labeled_pick_list(
                "Build target",
                &BuildTarget::ALL,
                self.build_target,
                Message::BuildTargetSelected
            ),
        ]
        .spacing(8);
        for (index, field) in self
            .fields
            .iter()
            .enumerate()
            .filter(|(_, field)| field.visible)
        {
            controls = controls.push(filter_value_row(index, field, &self.values[index]));
        }
        controls = controls.push(derived_value_row("Roll-off rate", self.roll_off_rates[0]));
        if matches!(
            self.filter_type,
            FilterType::Bandpass | FilterType::Bandstop
        ) {
            controls = controls.push(derived_value_row("Roll-off rate 2", self.roll_off_rates[1]));
        }
        controls = controls.push(
            row![
                button("OK").on_press(Message::Accept),
                button("Cancel").on_press(Message::CloseRequested)
            ]
            .spacing(8),
        );
        if self.defaults_confirmation_pending {
            controls = controls.push(
                column![
                    text("The defaults will be loaded. Are you sure?"),
                    row![
                        button("Yes").on_press(Message::DefaultsDecision(true)),
                        button("No").on_press(Message::DefaultsDecision(false))
                    ]
                    .spacing(8),
                ]
                .spacing(4),
            );
        }
        let preview = container(
            column![
                text("Filter response preview"),
                text(format!("Refresh {}", self.preview_refresh_count))
            ]
            .spacing(8),
        )
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .width(Length::Fill)
        .height(Length::Fill);
        let body: Element<'_, Message> = row![
            container(scrollable(controls))
                .padding(8)
                .width(Length::Fixed(340.0))
                .height(Length::Fill),
            preview,
        ]
        .spacing(6)
        .padding(6)
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
        window_shell::frame(TITLE, menu, toolbar, body, &self.status)
    }
}

fn parse_index_attribute(element: &XmlElement, name: &str) -> usize {
    element
        .attributes
        .get(name)
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0)
}

fn roll_off(gain_difference: f64, outer_frequency: f64, inner_frequency: f64) -> Option<f64> {
    if outer_frequency < MINIMUM_ROLL_OFF_FREQUENCY || inner_frequency < MINIMUM_ROLL_OFF_FREQUENCY
    {
        return None;
    }
    Some(gain_difference / (outer_frequency / inner_frequency).log10())
}

const fn lowpass_fields() -> [FieldMetadata; FLOAT_EDIT_COUNT] {
    [
        FieldMetadata::gain("Passband gain [dB]", true),
        FieldMetadata::gain("Stopband gain [dB]", false),
        FieldMetadata::frequency("Passband frequency [Hz]", true),
        FieldMetadata::frequency("Stopband frequency [Hz]", true),
        FieldMetadata::frequency("Hidden frequency 1 [Hz]", false),
        FieldMetadata::frequency("Hidden frequency 2 [Hz]", false),
    ]
}

const fn highpass_fields() -> [FieldMetadata; FLOAT_EDIT_COUNT] {
    [
        FieldMetadata::gain("Stopband gain [dB]", false),
        FieldMetadata::gain("Passband gain [dB]", true),
        FieldMetadata::frequency("Stopband frequency [Hz]", true),
        FieldMetadata::frequency("Passband frequency [Hz]", true),
        FieldMetadata::frequency("Hidden frequency 1 [Hz]", false),
        FieldMetadata::frequency("Hidden frequency 2 [Hz]", false),
    ]
}

const fn bandpass_fields() -> [FieldMetadata; FLOAT_EDIT_COUNT] {
    [
        FieldMetadata::gain("Stopband gain [dB]", false),
        FieldMetadata::gain("Passband gain [dB]", true),
        FieldMetadata::frequency("Stopband frequency 1 [Hz]", true),
        FieldMetadata::frequency("Passband frequency 1 [Hz]", true),
        FieldMetadata::frequency("Passband frequency 2 [Hz]", true),
        FieldMetadata::frequency("Stopband frequency 2 [Hz]", true),
    ]
}

const fn bandstop_fields() -> [FieldMetadata; FLOAT_EDIT_COUNT] {
    [
        FieldMetadata::gain("Passband gain [dB]", true),
        FieldMetadata::gain("Stopband gain [dB]", false),
        FieldMetadata::frequency("Passband frequency 1 [Hz]", true),
        FieldMetadata::frequency("Stopband frequency 1 [Hz]", true),
        FieldMetadata::frequency("Stopband frequency 2 [Hz]", true),
        FieldMetadata::frequency("Passband frequency 2 [Hz]", true),
    ]
}

fn filter_toolbar<'a>() -> Element<'a, Message> {
    container(
        row![
            button("Load defaults").on_press(Message::LoadDefaults),
            button("Load...").on_press(Message::Load),
            button("Save...").on_press(Message::Save),
            button("Calculate").on_press(Message::NoOp),
            button("Place").on_press(Message::NoOp),
        ]
        .spacing(4),
    )
    .padding([3, 6])
    .width(Length::Fill)
    .into()
}

fn labeled_pick_list<'a, T>(
    label: &'a str,
    options: &'a [T],
    selected: T,
    on_selected: impl Fn(T) -> Message + 'a,
) -> Element<'a, Message>
where
    T: ToString + PartialEq + Clone + 'a,
{
    row![
        text(label).width(Length::FillPortion(2)),
        pick_list(options, Some(selected), on_selected).width(Length::FillPortion(3)),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn derived_value_row(label: &str, value: Option<f64>) -> Element<'_, Message> {
    row![
        text(label).width(Length::FillPortion(2)),
        text(value.map_or_else(String::new, |value| format!("{value:.2} dB/d")))
            .width(Length::FillPortion(3)),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn filter_value_row<'a>(
    index: usize,
    field: &'a FieldMetadata,
    value: &'a str,
) -> Element<'a, Message> {
    let value_input = text_input("", value)
        .on_input(move |value| Message::TextChanged(index, value))
        .width(Length::FillPortion(3));
    if index == 0 {
        row![
            text(field.label).width(Length::FillPortion(2)),
            value_input,
            button("Down").on_press(Message::FirstValueSpinDown),
            button("Up").on_press(Message::FirstValueSpinUp),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    } else {
        let (down_direction, up_direction) = spin_button_directions(index);
        row![
            text(field.label).width(Length::FillPortion(2)),
            value_input,
            button("Down").on_press(Message::SpinValue(index, down_direction)),
            button("Up").on_press(Message::SpinValue(index, up_direction)),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    }
}

const fn spin_button_directions(index: usize) -> (SpinDirection, SpinDirection) {
    match index {
        2..=5 => (SpinDirection::Decrease, SpinDirection::Increase),
        _ => (SpinDirection::Increase, SpinDirection::Decrease),
    }
}

#[cfg(test)]
#[path = "filter_design_tests.rs"]
mod filter_design_tests;
