use std::path::PathBuf;

use iced::keyboard::{Key, Modifiers};
use iced::widget::{
    button, checkbox, column, container, pick_list, row, scrollable, text, text_input,
};
use iced::{Alignment, Element, Length};
use tiara_core::digital_signal_generator::{
    CoordinateEditorAdapter, DisplayControlModel, DisplayScroll, GenerationMode,
    HardwareGeneratorModel, LocalGeneratorModel, SignalDisplayAdapter,
};
use tiara_core::digital_signal_generator_control::{
    AxisMode, ChannelComboAdapter, ChannelEndpointModel, PeriodEditOperation, WaveformEditOperation,
};

use crate::shared::window_shell;

mod dialogs;

pub use dialogs::{DialogAction, LoadDialogState, SaveDialogState};

pub const TITLE: &str = "Digital Signal Generator";
pub const SCREENSHOT: &str = "screenshots/Digital_Signal_Generator_Window.png";
pub const FORM_RESOURCE: &str = "DigitalSignalGeneratorWin";
pub const ORIGINAL_FUNCTION: Option<&str> = Some("0150f690");
const STATUS: &str = "Digital output";
const SAVE_TARGETS: [&str; 3] = ["Definition file", "Sample data", "Tina"];
const LOAD_TARGETS: [&str; 2] = ["Definition file", "Tina"];
const VIRTUAL_THRESHOLD_MODES: [&str; 2] = ["TTL", "CMOS"];
const DEFAULT_PERIOD: f64 = 0.01;
const DEFAULT_OUTPUT_STEPS: u32 = 100;
const PATTERN_GROUPS: [&str; 4] = ["A", "B", "C", "D"];
const DEFAULT_PATTERN: &str = "[01-00000]";
const CLOSE_WARNING: &str = "Please close all measurement\r\ninstruments before exiting TINA.";

#[derive(Debug, Clone, PartialEq)]
pub struct HardwareConfiguration {
    pub trigger_sources: Vec<String>,
    pub clock_sources: Vec<String>,
    pub threshold_modes: Vec<String>,
    pub period: f64,
    pub output_steps: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GeneratorRuntime {
    Virtual,
    Hardware(HardwareConfiguration),
}

#[derive(Debug)]
enum GeneratorBackend {
    Virtual(LocalGeneratorModel),
    Hardware(HardwareGeneratorModel),
}

impl GeneratorBackend {
    const fn mode(&self) -> GenerationMode {
        match self {
            Self::Virtual(model) => model.mode(),
            Self::Hardware(model) => model.mode(),
        }
    }

    const fn set_mode(&mut self, mode: GenerationMode) {
        match self {
            Self::Virtual(model) => model.set_mode(mode),
            Self::Hardware(model) => model.set_mode(mode),
        }
    }
}

#[derive(Debug)]
pub struct Window {
    values: Vec<String>,
    selections: Vec<Option<&'static str>>,
    checks: Vec<bool>,
    display_controls: DisplayControlModel,
    selected_coordinate: Option<CoordinateBound>,
    coordinate_text: String,
    endpoints: ChannelEndpointModel,
    period_editor_visible: bool,
    length_editor_visible: bool,
    accepted_measurement_length: u32,
    coordinate_commit_pending: bool,
    selected_pattern_group: Option<&'static str>,
    selected_channel_group: Option<usize>,
    pattern_cursor: usize,
    repeat_text: String,
    accepted_repeat_count: u32,
    save_dialog: Option<SaveDialogState>,
    load_dialog: Option<LoadDialogState>,
    generator: GeneratorBackend,
}

impl Default for Window {
    fn default() -> Self {
        Self::new(GeneratorRuntime::Virtual)
    }
}

impl Window {
    /// Reimplements Ghidra function `FUN_0150f690` at `0x0150F690`.
    ///
    /// This creates the selected virtual or hardware model, starts it in Burst
    /// mode, fills the mode selector, selects the Time-axis presentation, and
    /// builds the initial display range from the period and output-step count.
    /// Rust ownership, the existing core model adapters, and iced state replace
    /// the recovered object and control allocations; no new crate is required.
    #[must_use]
    pub fn new(runtime: GeneratorRuntime) -> Self {
        let (generator, period, output_steps) = match runtime {
            GeneratorRuntime::Virtual => (
                GeneratorBackend::Virtual(LocalGeneratorModel::new(
                    VIRTUAL_THRESHOLD_MODES.map(str::to_owned).to_vec(),
                )),
                DEFAULT_PERIOD,
                DEFAULT_OUTPUT_STEPS,
            ),
            GeneratorRuntime::Hardware(configuration) => (
                GeneratorBackend::Hardware(HardwareGeneratorModel::new(
                    configuration.trigger_sources,
                    configuration.clock_sources,
                    configuration.threshold_modes,
                    configuration.period,
                    configuration.output_steps,
                )),
                configuration.period,
                configuration.output_steps,
            ),
        };
        let mode = match generator.mode() {
            GenerationMode::Step => "Step",
            GenerationMode::Burst => "Burst",
        };
        let mut values = vec![String::new(); 6];
        values[3] = period.to_string();
        DEFAULT_PATTERN.clone_into(&mut values[4]);
        values[5] = output_steps.to_string();

        Self {
            values,
            selections: vec![None, Some(mode), None, None],
            checks: vec![false; 1],
            display_controls: DisplayControlModel::new(0.0, period * f64::from(output_steps)),
            selected_coordinate: None,
            coordinate_text: String::new(),
            endpoints: ChannelEndpointModel { from: 0, to: 0 },
            period_editor_visible: true,
            length_editor_visible: false,
            accepted_measurement_length: output_steps,
            coordinate_commit_pending: false,
            selected_pattern_group: None,
            selected_channel_group: None,
            pattern_cursor: 1,
            repeat_text: String::from("1"),
            accepted_repeat_count: 1,
            save_dialog: None,
            load_dialog: None,
            generator,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordinateBound {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorMarker {
    A,
    B,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorMoveDirection {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorMoveStartBound {
    Visible(CoordinateBound),
    CursorAPlusOnePeriod,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorOrderConstraint {
    CursorBAfterAByOnePeriod,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloseQueryResult {
    pub can_close: bool,
    pub warning: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloseQueryRequest {
    pub application_exit_active: bool,
    pub instrument_close_blocked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelLabelKeyRequest {
    pub key: char,
    pub edited_channel_index: usize,
    pub active_channel_index: usize,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GeneratorResizePolicy {
    pub run_base_layout: bool,
    pub scroll_scale_factor: u8,
    pub default_display_inset: u16,
    pub preserve_panel_height_in_compact_mode: bool,
    pub panel_height_scale_tenths: u8,
    pub reference_height_scale_tenths: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplaySurfaceEvent {
    DoubleClick,
    MouseDown,
    MouseMove,
    MouseUp {
        constrained_mode: u8,
        order_constraint: CursorOrderConstraint,
        synchronize_cursors: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlAction {
    ApplyChannelEnabled(bool),
    Scroll(DisplayScroll),
    SubmitGroupLabel(String),
    CommitGroupLabel {
        label: String,
        follow_up: [GroupLabelCommitStep; 5],
    },
    Dialog(DialogAction),
    SelectChannelIndex(i32),
    SynchronizeChannelSelection(usize),
    BeginCursorMove {
        cursor: CursorMarker,
        direction: CursorMoveDirection,
        start_bound: CursorMoveStartBound,
    },
    EndCursorMove {
        cursor: CursorMarker,
        direction: CursorMoveDirection,
        order_constraint: Option<CursorOrderConstraint>,
    },
    CloseQuery(CloseQueryResult),
    HandleChannelLabelKey {
        consumed: bool,
        committed_label: Option<String>,
    },
    ResizeLayout(GeneratorResizePolicy),
    ApplySharedResizeConstraints,
    SetInstrumentVisible(bool),
    DisplaySurface(DisplaySurfaceEvent),
    Start,
    Stop,
    Waveform(WaveformEditOperation),
    SelectAxisMode(AxisMode),
    ShowPeriodEditor,
    ShowLengthEditor,
    StepClockValue {
        target: ClockValueTarget,
        direction: ClockStepDirection,
    },
    ApplyTraceTypeSelection {
        trace_type_code: u8,
        display_mode_code: u8,
    },
    ApplyPeriodEdit(PeriodEditOperation),
    ApplyMeasurementLengthEdit,
    RestorePeriodEditorValue,
    ShowWindow([ShowStep; 2]),
    StepCoordinate(CoordinateStepDirection),
    ApplyTypedCoordinateEdit {
        commit: bool,
    },
    SelectPatternGroup {
        index: usize,
        refresh_pattern: bool,
    },
    CommitPatternText(String),
    ConstrainPatternEditor {
        key: Key,
        modifiers: Modifiers,
        editable_region: PatternEditableRegion,
    },
    SelectChannelGroup {
        index: usize,
        synchronize: [ChannelGroupSelectionStep; 5],
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockValueTarget {
    Period,
    MeasurementLength,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockStepDirection {
    Decrease,
    Increase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShowStep {
    ReloadGenerator,
    RestoreWindowState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordinateStepDirection {
    Decrease,
    Increase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupLabelCommitStep {
    ReindexEnabledChannels,
    ApplyEnabledChannels,
    CopyPatternGroups,
    SelectFirstPatternGroup,
    RefreshPatternView,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatternEditableRegion {
    pub protected_prefix: usize,
    pub protected_suffix: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelGroupSelectionStep {
    LoadEndpointRange,
    SelectEndpointChannel,
    RefreshEndpointSummary,
    LoadEnabledState,
    LoadGroupLabel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseDisposition {
    Free,
    VetoAndStop {
        action: ControlAction,
        retry_after_stop: bool,
    },
}

#[derive(Debug, Clone)]
pub enum Message {
    TextChanged(usize, String),
    OptionSelected(usize, &'static str),
    Toggle(usize, bool),
    ScrollUp,
    ScrollDown,
    ScrollRight,
    ScrollLeft,
    CoordinateSelected(CoordinateBound),
    DeleteGroupPressed,
    DataSavePressed,
    DataLoadPressed,
    SaveTargetSelected(i32),
    LoadTargetSelected(i32),
    SaveAccepted,
    SaveCancelled,
    SavePickerCompleted(Option<PathBuf>),
    LoadAccepted,
    LoadCancelled,
    LoadPickerCompleted(Option<PathBuf>),
    StartPressed,
    StopPressed,
    DeleteIntervalPressed,
    SetIntervalPressed,
    RepeatIntervalPressed,
    RepeatTextChanged(String),
    RepeatError,
    RepeatSubmitted,
    InsertIntervalPressed,
    PeriodEditorSelected,
    LengthEditorSelected,
    MeasurementLengthError,
    MeasurementLengthSubmitted,
    MeasurementLengthExited,
    ClockStepDown,
    ClockStepUp,
    TraceTypeSelected(usize),
    ClockPeriodSubmitted,
    ClockPeriodExited,
    ClockPeriodError,
    Shown,
    CoordinateStepDown,
    CoordinateStepUp,
    CoordinateSubmitted,
    CoordinateExited,
    CoordinateTextChanged(String),
    CoordinateError,
    CoordinateStepEnded,
    PatternGroupSelected(usize),
    PatternTextChanged(String),
    PatternKeyPressed(char),
    PatternKeyDown(Key, Modifiers),
    PatternSubmitted,
    GroupLabelSubmitted,
    GroupLabelExited,
    ChannelGroupSelected(Option<usize>),
    ChannelSelected(Option<usize>),
    CursorAMoveLeftStarted,
    CursorAMoveLeftEnded,
    CursorAMoveRightStarted,
    CursorAMoveRightEnded,
    CursorBMoveLeftStarted,
    CursorBMoveLeftEnded,
    CursorBMoveRightStarted,
    CursorBMoveRightEnded,
    CloseQueried(CloseQueryRequest),
    ChannelLabelKeyPressed(ChannelLabelKeyRequest),
    Resized,
    CanResize,
    Hidden,
    ScreenDoubleClicked,
    ScreenMousePressed,
    ScreenMouseMoved,
    ScreenMouseReleased,
    FromEndpointSelected,
    ToEndpointSelected,
    TimeAxisSelected,
    ClickAxisSelected,
    NoOp,
}

#[derive(Default)]
struct ActionDisplayAdapter(Option<ControlAction>);

impl SignalDisplayAdapter for ActionDisplayAdapter {
    fn scroll(&mut self, direction: DisplayScroll) {
        self.0 = Some(ControlAction::Scroll(direction));
    }
}

struct CoordinateTextAdapter<'a>(&'a mut String);

impl CoordinateEditorAdapter for CoordinateTextAdapter<'_> {
    fn set_value(&mut self, value: f64) {
        self.0.clear();
        self.0.push_str(&value.to_string());
    }
}

#[derive(Default)]
struct ComboActionAdapter(Option<ControlAction>);

impl ChannelComboAdapter for ComboActionAdapter {
    fn set_item_index(&mut self, index: i32) {
        self.0 = Some(ControlAction::SelectChannelIndex(index));
    }
}

impl Window {
    /// Reimplements Ghidra function `FUN_0150fa50` at `0x0150FA50`.
    ///
    /// An idle generator can be released. An active generator vetoes the
    /// current close, requests Stop, and records that the host must retry the
    /// close after Stop completes. The typed result replaces the mutable VCL
    /// close-action parameter and requires no additional crate.
    #[must_use]
    pub const fn request_close(running: bool) -> CloseDisposition {
        if running {
            CloseDisposition::VetoAndStop {
                action: ControlAction::Stop,
                retry_after_stop: true,
            }
        } else {
            CloseDisposition::Free
        }
    }

    /// Reimplements Ghidra function `FUN_01510120` at `0x01510120`.
    ///
    /// Consuming the iced window releases its optional dialogs, generator,
    /// editor state, and owned collections in one lifecycle boundary. Rust
    /// ownership replaces the recovered explicit object and list-item cleanup;
    /// no backend action or additional crate is required.
    pub fn destroy(self) {}

    #[must_use]
    pub fn update(&mut self, message: Message) -> Option<ControlAction> {
        match message {
            message @ (Message::TextChanged(..)
            | Message::OptionSelected(..)
            | Message::Toggle(..)) => self.update_basic_fields(message),
            message @ (Message::RepeatTextChanged(..)
            | Message::RepeatError
            | Message::RepeatSubmitted
            | Message::MeasurementLengthError
            | Message::MeasurementLengthSubmitted
            | Message::MeasurementLengthExited
            | Message::TraceTypeSelected(..)
            | Message::ClockPeriodSubmitted
            | Message::ClockPeriodExited
            | Message::ClockPeriodError) => self.update_numeric_editors(message),
            message @ (Message::ScrollUp
            | Message::ScrollDown
            | Message::ScrollRight
            | Message::ScrollLeft) => self.update_scroll(&message),
            message @ (Message::CoordinateSelected(..)
            | Message::CoordinateStepDown
            | Message::CoordinateStepUp
            | Message::CoordinateSubmitted
            | Message::CoordinateExited
            | Message::CoordinateTextChanged(..)
            | Message::CoordinateError
            | Message::CoordinateStepEnded) => self.update_coordinate_editor(message),
            message @ (Message::DataSavePressed
            | Message::DataLoadPressed
            | Message::SaveTargetSelected(..)
            | Message::LoadTargetSelected(..)
            | Message::SaveAccepted
            | Message::SaveCancelled
            | Message::SavePickerCompleted(..)
            | Message::LoadAccepted
            | Message::LoadCancelled
            | Message::LoadPickerCompleted(..)) => self.update_data_dialogs(message),
            message @ (Message::DeleteGroupPressed
            | Message::StartPressed
            | Message::StopPressed
            | Message::DeleteIntervalPressed
            | Message::SetIntervalPressed
            | Message::RepeatIntervalPressed
            | Message::InsertIntervalPressed) => self.update_waveform_controls(&message),
            message @ (Message::PeriodEditorSelected
            | Message::LengthEditorSelected
            | Message::ClockStepDown
            | Message::ClockStepUp
            | Message::Shown
            | Message::FromEndpointSelected) => self.update_timing_controls(&message),
            message @ (Message::PatternGroupSelected(..)
            | Message::PatternTextChanged(..)
            | Message::PatternKeyPressed(..)
            | Message::PatternKeyDown(..)
            | Message::PatternSubmitted
            | Message::GroupLabelSubmitted
            | Message::GroupLabelExited
            | Message::ChannelGroupSelected(..)
            | Message::ChannelSelected(..)
            | Message::ChannelLabelKeyPressed(..)) => self.update_pattern_editors(message),
            message @ (Message::CursorAMoveLeftStarted
            | Message::CursorAMoveLeftEnded
            | Message::CursorAMoveRightStarted
            | Message::CursorAMoveRightEnded
            | Message::CursorBMoveLeftStarted
            | Message::CursorBMoveLeftEnded
            | Message::CursorBMoveRightStarted
            | Message::CursorBMoveRightEnded
            | Message::CloseQueried(..)
            | Message::Resized
            | Message::CanResize
            | Message::Hidden) => Self::update_cursor_and_lifecycle(&message),
            message @ (Message::ScreenDoubleClicked
            | Message::ScreenMousePressed
            | Message::ScreenMouseMoved
            | Message::ScreenMouseReleased
            | Message::ToEndpointSelected
            | Message::TimeAxisSelected
            | Message::ClickAxisSelected
            | Message::NoOp) => self.update_screen_and_axis(&message),
        }
    }

    fn update_basic_fields(&mut self, message: Message) -> Option<ControlAction> {
        match message {
            Message::TextChanged(index, value) => {
                if let Some(field) = self.values.get_mut(index) {
                    *field = value;
                }
                None
            }
            Message::OptionSelected(index, value) => self.option_selected(index, value),
            Message::Toggle(index, value) => self.toggle_changed(index, value),
            _ => unreachable!(),
        }
    }

    fn update_numeric_editors(&mut self, message: Message) -> Option<ControlAction> {
        match message {
            Message::RepeatTextChanged(value) => self.repeat_text_changed(value),
            Message::RepeatError => self.repeating_edit_error(),
            Message::RepeatSubmitted => self.repeating_edit_key_pressed('\r'),
            Message::MeasurementLengthError => self.measurement_length_error(),
            Message::MeasurementLengthSubmitted => Self::measurement_length_key_pressed('\r'),
            Message::MeasurementLengthExited => Self::measurement_length_exited(),
            Message::TraceTypeSelected(index) => Self::trace_type_changed(Some(index)),
            Message::ClockPeriodSubmitted => Self::clock_period_key_pressed('\r'),
            Message::ClockPeriodExited => Self::clock_period_exited(),
            Message::ClockPeriodError => Some(Self::clock_period_error()),
            _ => unreachable!(),
        }
    }

    fn update_scroll(&self, message: &Message) -> Option<ControlAction> {
        match message {
            Message::ScrollUp => self.scroll_up_clicked(),
            Message::ScrollDown => self.scroll_down_clicked(),
            Message::ScrollRight => self.scroll_right_clicked(),
            Message::ScrollLeft => self.scroll_left_clicked(),
            _ => unreachable!(),
        }
    }

    fn update_coordinate_editor(&mut self, message: Message) -> Option<ControlAction> {
        match message {
            Message::CoordinateSelected(CoordinateBound::Left) => self.left_coordinate_clicked(),
            Message::CoordinateSelected(CoordinateBound::Right) => self.right_coordinate_clicked(),
            Message::CoordinateStepDown => Some(Self::coordinate_step_down()),
            Message::CoordinateStepUp => Some(Self::coordinate_step_up()),
            Message::CoordinateSubmitted => Self::coordinate_key_pressed('\r'),
            Message::CoordinateExited => Self::coordinate_exited(),
            Message::CoordinateTextChanged(value) => self.coordinate_text_changed(value),
            Message::CoordinateError => self.coordinate_error(),
            Message::CoordinateStepEnded => self.coordinate_step_ended(),
            _ => unreachable!(),
        }
    }

    fn update_data_dialogs(&mut self, message: Message) -> Option<ControlAction> {
        match message {
            Message::DataSavePressed => Some(self.open_save_dialog()),
            Message::DataLoadPressed => Some(self.open_load_dialog()),
            Message::SaveTargetSelected(index) => {
                if let Some(dialog) = self.save_dialog.as_mut() {
                    dialog.selected_index = index;
                }
                None
            }
            Message::LoadTargetSelected(index) => {
                if let Some(dialog) = self.load_dialog.as_mut() {
                    dialog.selected_index = index;
                }
                None
            }
            Message::SaveAccepted => self.accept_save_dialog(),
            Message::SaveCancelled => self.cancel_save_dialog(),
            Message::SavePickerCompleted(path) => self.complete_save_picker(path),
            Message::LoadAccepted => self.accept_load_dialog(),
            Message::LoadCancelled => self.cancel_load_dialog(),
            Message::LoadPickerCompleted(path) => self.complete_load_picker(path),
            _ => unreachable!(),
        }
    }

    fn update_waveform_controls(&mut self, message: &Message) -> Option<ControlAction> {
        match message {
            Message::DeleteGroupPressed => Some(self.delete_group_clicked()),
            Message::StartPressed => Some(Self::start_clicked()),
            Message::StopPressed => Some(ControlAction::Stop),
            Message::DeleteIntervalPressed => Some(Self::delete_interval_action()),
            Message::SetIntervalPressed => Some(Self::waveform_action(WaveformEditOperation::Set)),
            Message::RepeatIntervalPressed => Some(Self::repeat_interval_clicked()),
            Message::InsertIntervalPressed => Some(Self::insert_interval_clicked()),
            _ => unreachable!(),
        }
    }

    fn update_timing_controls(&mut self, message: &Message) -> Option<ControlAction> {
        match message {
            Message::PeriodEditorSelected => Some(self.select_period_editor()),
            Message::LengthEditorSelected => Some(self.select_length_editor()),
            Message::ClockStepDown => Some(self.clock_step_down()),
            Message::ClockStepUp => Some(self.clock_step_up()),
            Message::Shown => Some(Self::on_show()),
            Message::FromEndpointSelected => Some(self.select_from_endpoint()),
            _ => unreachable!(),
        }
    }

    fn update_pattern_editors(&mut self, message: Message) -> Option<ControlAction> {
        match message {
            Message::PatternGroupSelected(index) => self.pattern_group_changed(Some(index)),
            Message::PatternTextChanged(value) => self.pattern_text_changed(value),
            Message::PatternKeyPressed(key) => self.pattern_key_pressed(key),
            Message::PatternKeyDown(key, modifiers) => Some(Self::pattern_key_down(key, modifiers)),
            Message::PatternSubmitted => self.pattern_key_pressed('\r'),
            Message::GroupLabelSubmitted => self.group_label_key_pressed('\r'),
            Message::GroupLabelExited => self.group_label_exited(),
            Message::ChannelGroupSelected(index) => self.group_label_box_changed(index),
            Message::ChannelSelected(index) => Self::channel_box_changed(index),
            Message::ChannelLabelKeyPressed(request) => Self::channel_edit_key_pressed(request),
            _ => unreachable!(),
        }
    }

    fn update_cursor_and_lifecycle(message: &Message) -> Option<ControlAction> {
        match message {
            Message::CursorAMoveLeftStarted => Some(Self::move_a_cursor_left_started()),
            Message::CursorAMoveLeftEnded => Some(Self::move_a_cursor_left_ended()),
            Message::CursorAMoveRightStarted => Some(Self::move_a_cursor_right_started()),
            Message::CursorAMoveRightEnded => Some(Self::move_a_cursor_right_ended()),
            Message::CursorBMoveLeftStarted => Some(Self::move_b_cursor_left_started()),
            Message::CursorBMoveLeftEnded => Some(Self::move_b_cursor_left_ended()),
            Message::CursorBMoveRightStarted => Some(Self::move_b_cursor_right_started()),
            Message::CursorBMoveRightEnded => Some(Self::move_b_cursor_right_ended()),
            Message::CloseQueried(request) => Some(Self::close_query_action(*request)),
            Message::Resized => Some(Self::form_resized()),
            Message::CanResize => Some(Self::form_can_resize()),
            Message::Hidden => Some(Self::form_hidden()),
            _ => unreachable!(),
        }
    }

    fn update_screen_and_axis(&self, message: &Message) -> Option<ControlAction> {
        match message {
            Message::ScreenDoubleClicked => Some(Self::screen_double_clicked()),
            Message::ScreenMousePressed => Some(Self::screen_mouse_pressed()),
            Message::ScreenMouseMoved => Some(Self::screen_mouse_moved()),
            Message::ScreenMouseReleased => Some(Self::screen_mouse_released()),
            Message::ToEndpointSelected => Some(self.select_to_endpoint()),
            Message::TimeAxisSelected => Some(ControlAction::SelectAxisMode(AxisMode::Time)),
            Message::ClickAxisSelected => Some(ControlAction::SelectAxisMode(AxisMode::Click)),
            Message::NoOp => None,
            _ => unreachable!(),
        }
    }

    fn option_selected(&mut self, index: usize, value: &'static str) -> Option<ControlAction> {
        if let Some(selection) = self.selections.get_mut(index) {
            *selection = Some(value);
            if index == 1 {
                match value {
                    "Step" => self.generator.set_mode(GenerationMode::Step),
                    "Burst" => self.generator.set_mode(GenerationMode::Burst),
                    _ => {}
                }
            }
        }
        None
    }

    const fn delete_interval_action() -> ControlAction {
        Self::waveform_action(WaveformEditOperation::Delete)
    }

    fn toggle_changed(&mut self, index: usize, value: bool) -> Option<ControlAction> {
        if let Some(check) = self.checks.get_mut(index) {
            *check = value;
            if index == 0 {
                return Some(Self::channel_on_clicked(value));
            }
        }
        None
    }

    fn accept_save_dialog(&mut self) -> Option<ControlAction> {
        let action = self.save_dialog.as_mut().map(SaveDialogState::accept);
        if matches!(action, Some(DialogAction::TransferToTina)) {
            self.save_dialog = None;
        }
        action.map(ControlAction::Dialog)
    }

    fn cancel_save_dialog(&mut self) -> Option<ControlAction> {
        let action = self
            .save_dialog
            .is_some()
            .then_some(SaveDialogState::cancel());
        self.save_dialog = None;
        action.map(ControlAction::Dialog)
    }

    fn complete_save_picker(&mut self, path: Option<PathBuf>) -> Option<ControlAction> {
        let action = self
            .save_dialog
            .as_mut()
            .map(|dialog| dialog.picker_completed(path));
        self.save_dialog = None;
        action.map(ControlAction::Dialog)
    }

    fn accept_load_dialog(&mut self) -> Option<ControlAction> {
        let action = self.load_dialog.as_mut().map(LoadDialogState::accept);
        if matches!(action, Some(DialogAction::ReloadFromTina)) {
            self.load_dialog = None;
        }
        action.map(ControlAction::Dialog)
    }

    fn cancel_load_dialog(&mut self) -> Option<ControlAction> {
        let action = self
            .load_dialog
            .is_some()
            .then_some(LoadDialogState::cancel());
        self.load_dialog = None;
        action.map(ControlAction::Dialog)
    }

    fn complete_load_picker(&mut self, path: Option<PathBuf>) -> Option<ControlAction> {
        let action = self
            .load_dialog
            .as_mut()
            .map(|dialog| dialog.picker_completed(path));
        self.load_dialog = None;
        action.map(ControlAction::Dialog)
    }

    fn scroll_action(
        &self,
        dispatch: impl FnOnce(&DisplayControlModel, &mut dyn SignalDisplayAdapter),
    ) -> Option<ControlAction> {
        let mut display = ActionDisplayAdapter::default();
        dispatch(&self.display_controls, &mut display);
        display.0
    }

    /// Reimplements Ghidra function `FUN_01510330` at `0x01510330`.
    fn scroll_up_clicked(&self) -> Option<ControlAction> {
        self.scroll_action(|model, display| model.scroll_up(display))
    }

    /// Reimplements Ghidra function `FUN_01510340` at `0x01510340`.
    fn scroll_down_clicked(&self) -> Option<ControlAction> {
        self.scroll_action(|model, display| model.scroll_down(display))
    }

    /// Reimplements Ghidra function `FUN_01510350` at `0x01510350`.
    fn scroll_right_clicked(&self) -> Option<ControlAction> {
        self.scroll_action(|model, display| model.scroll_right(display))
    }

    /// Reimplements Ghidra function `FUN_01510360` at `0x01510360`.
    fn scroll_left_clicked(&self) -> Option<ControlAction> {
        self.scroll_action(|model, display| model.scroll_left(display))
    }

    /// Reimplements Ghidra function `FUN_01510630` at `0x01510630`.
    fn left_coordinate_clicked(&mut self) -> Option<ControlAction> {
        self.selected_coordinate = Some(CoordinateBound::Left);
        let mut editor = CoordinateTextAdapter(&mut self.coordinate_text);
        self.display_controls.show_left_bound(&mut editor);
        None
    }

    /// Reimplements Ghidra function `FUN_015109e0` at `0x015109E0`.
    fn right_coordinate_clicked(&mut self) -> Option<ControlAction> {
        self.selected_coordinate = Some(CoordinateBound::Right);
        let mut editor = CoordinateTextAdapter(&mut self.coordinate_text);
        self.display_controls.show_right_bound(&mut editor);
        None
    }

    /// Reimplements Ghidra function `FUN_01508a30` at `0x01508A30`.
    ///
    /// The delete button clears the group-label editor and returns the same
    /// empty-label submission action as the shared Enter path. The caller owns
    /// the guarded group removal and subsequent refresh.
    #[must_use]
    fn trigger_group_delete(&mut self) -> ControlAction {
        self.values[0].clear();
        ControlAction::SubmitGroupLabel(String::new())
    }

    /// Reimplements Ghidra function `FUN_0150f680` at `0x0150F680`.
    ///
    /// Iced applies the new checkbox state before this wrapper returns the
    /// typed model action.
    #[must_use]
    const fn channel_on_clicked(enabled: bool) -> ControlAction {
        ControlAction::ApplyChannelEnabled(enabled)
    }

    /// Reimplements Ghidra function `FUN_01511f60` at `0x01511F60`.
    #[must_use]
    fn open_save_dialog(&mut self) -> ControlAction {
        let mut dialog = SaveDialogState::on_create();
        dialog.attach_generator_window();
        self.save_dialog = Some(dialog);
        ControlAction::Dialog(DialogAction::OpenSave)
    }

    /// Reimplements Ghidra function `FUN_01511fa0` at `0x01511FA0`.
    #[must_use]
    fn open_load_dialog(&mut self) -> ControlAction {
        let mut dialog = LoadDialogState::on_create();
        dialog.attach_generator_window();
        self.load_dialog = Some(dialog);
        ControlAction::Dialog(DialogAction::OpenLoad)
    }

    /// Reimplements Ghidra function `FUN_015120f0` at `0x015120F0`.
    #[must_use]
    fn delete_group_clicked(&mut self) -> ControlAction {
        self.trigger_group_delete()
    }

    /// Returns the typed Start command for the core run coordinator.
    #[must_use]
    const fn start_clicked() -> ControlAction {
        ControlAction::Start
    }

    /// Reimplements Ghidra function `FUN_01512870` at `0x01512870`.
    #[must_use]
    const fn select_period_editor(&mut self) -> ControlAction {
        self.period_editor_visible = true;
        self.length_editor_visible = false;
        ControlAction::ShowPeriodEditor
    }

    /// Reimplements Ghidra function `FUN_015128a0` at `0x015128A0`.
    #[must_use]
    const fn select_length_editor(&mut self) -> ControlAction {
        self.period_editor_visible = false;
        self.length_editor_visible = true;
        ControlAction::ShowLengthEditor
    }

    /// Reimplements Ghidra function `FUN_01510020` at `0x01510020`.
    ///
    /// The visible clock editor selects whether the Down step is applied to
    /// period or measurement length. The host performs numeric validation and
    /// model normalization through the existing core adapters.
    #[must_use]
    const fn clock_step_down(&self) -> ControlAction {
        self.clock_step(ClockStepDirection::Decrease)
    }

    /// Reimplements Ghidra function `FUN_01510050` at `0x01510050`.
    ///
    /// The visible clock editor selects whether the Up step is applied to
    /// period or measurement length. Iced messages and the existing core
    /// adapters are sufficient, so no new crate is required.
    #[must_use]
    const fn clock_step_up(&self) -> ControlAction {
        self.clock_step(ClockStepDirection::Increase)
    }

    const fn clock_step(&self, direction: ClockStepDirection) -> ControlAction {
        let target = if self.length_editor_visible {
            ClockValueTarget::MeasurementLength
        } else {
            ClockValueTarget::Period
        };
        ControlAction::StepClockValue { target, direction }
    }

    /// Reimplements Ghidra function `FUN_01510080` at `0x01510080`.
    ///
    /// The recovered combo-box handler delegates to the shared trace selector.
    /// A missing selection and indexes other than one do not change state.
    /// Index one applies the two recovered presentation codes. The second
    /// option label is not recovered, so the typed action preserves the codes
    /// without assigning unsupported semantics. Iced selection messages are
    /// sufficient, so no additional crate is required.
    #[must_use]
    const fn trace_type_changed(index: Option<usize>) -> Option<ControlAction> {
        if matches!(index, Some(1)) {
            Some(ControlAction::ApplyTraceTypeSelection {
                trace_type_code: 10,
                display_mode_code: 2,
            })
        } else {
            None
        }
    }

    /// Reimplements Ghidra function `FUN_01510090` at `0x01510090`.
    ///
    /// Enter is consumed by iced's submit message and requests the existing
    /// typed period-edit operation. Other keys stay with the text editor and
    /// do not submit a model change. The established core coordinator owns
    /// parsing, normalization, scaling, refresh, and error propagation, so no
    /// new crate or duplicate numeric infrastructure is required.
    #[must_use]
    const fn clock_period_key_pressed(key: char) -> Option<ControlAction> {
        if key == '\r' {
            Some(ControlAction::ApplyPeriodEdit(PeriodEditOperation::Typed))
        } else {
            None
        }
    }

    /// Reimplements Ghidra function `FUN_015100b0` at `0x015100B0`.
    ///
    /// Focus loss forces the same Enter path as a direct submit. The host focus
    /// subscription sends `ClockPeriodExited`; this adapter reuses the iced
    /// key handler so validation and model updates cannot diverge.
    #[must_use]
    const fn clock_period_exited() -> Option<ControlAction> {
        Self::clock_period_key_pressed('\r')
    }

    /// Reimplements Ghidra function `FUN_015128d0` at `0x015128D0`.
    ///
    /// An invalid measurement-length edit restores the iced integer editor
    /// from the generator's last accepted output-step count. The error path
    /// changes no generator or display state and needs no additional crate.
    fn measurement_length_error(&mut self) -> Option<ControlAction> {
        self.values[5] = self.accepted_measurement_length.to_string();
        None
    }

    /// Reimplements Ghidra function `FUN_01512900` at `0x01512900`.
    ///
    /// Focus loss synthesizes Enter and reuses the measurement-length
    /// key-press path. The iced host focus subscription can dispatch this
    /// message without duplicating validation or display refresh behavior.
    const fn measurement_length_exited() -> Option<ControlAction> {
        Self::measurement_length_key_pressed('\r')
    }

    /// Reimplements Ghidra function `FUN_01512930` at `0x01512930`.
    ///
    /// Enter is consumed and requests the shared typed measurement-length
    /// operation. Other keys stay with the iced integer editor. The established
    /// coordinator owns validation, range updates, channel updates, and redraw.
    const fn measurement_length_key_pressed(key: char) -> Option<ControlAction> {
        if key == '\r' {
            Some(ControlAction::ApplyMeasurementLengthEdit)
        } else {
            None
        }
    }

    /// Reimplements Ghidra function `FUN_015100e0` at `0x015100E0`.
    ///
    /// A rejected edit restores the visible period field from the accepted
    /// numeric-editor value. The host adapter owns the current value and the
    /// established formatter. This handler does not report another error or
    /// change the generator model. Iced messages and the existing period
    /// adapter are sufficient, so no new crate is required.
    #[must_use]
    const fn clock_period_error() -> ControlAction {
        ControlAction::RestorePeriodEditorValue
    }

    /// Reimplements Ghidra function `FUN_01510370` at `0x01510370`.
    ///
    /// Showing the window first reloads and synchronizes the current generator
    /// through the existing core coordinator. It then restores shared window
    /// state. The ordered typed action lets the iced host run both established
    /// adapters without duplicating their implementation or adding a crate.
    #[must_use]
    const fn on_show() -> ControlAction {
        ControlAction::ShowWindow([ShowStep::ReloadGenerator, ShowStep::RestoreWindowState])
    }

    /// Reimplements Ghidra function `FUN_01510640` at `0x01510640`.
    ///
    /// The spin-control Down callback selects the recovered decrease operation
    /// in the shared coordinate editor. That established adapter owns
    /// span-based stepping, bound validation, cursor clamping, display refresh,
    /// and commit gating. The iced message only preserves the direction, so no
    /// additional crate is required.
    #[must_use]
    const fn coordinate_step_down() -> ControlAction {
        ControlAction::StepCoordinate(CoordinateStepDirection::Decrease)
    }

    /// Reimplements Ghidra function `FUN_01510650` at `0x01510650`.
    ///
    /// The spin-control Up callback selects the recovered increase operation in
    /// the shared coordinate editor. The existing adapter owns step
    /// normalization, validation, refresh, cursor clamping, and commit gating.
    #[must_use]
    const fn coordinate_step_up() -> ControlAction {
        ControlAction::StepCoordinate(CoordinateStepDirection::Increase)
    }

    /// Reimplements Ghidra function `FUN_01510660` at `0x01510660`.
    ///
    /// Enter is consumed by iced's submit message, enables the recovered commit
    /// flag, and selects the shared editor's typed operation. Other keys stay
    /// with the text editor. The host uses the established coordinate adapter
    /// for parsing, validation, cursor clamping, and graph update.
    #[must_use]
    const fn coordinate_key_pressed(key: char) -> Option<ControlAction> {
        if key == '\r' {
            Some(ControlAction::ApplyTypedCoordinateEdit { commit: true })
        } else {
            None
        }
    }

    /// Reimplements Ghidra function `FUN_01510670` at `0x01510670`.
    ///
    /// Focus loss synthesizes Enter and dispatches the same committed typed
    /// coordinate edit as direct submission. The iced host focus subscription
    /// sends this message because the installed text input has no blur callback.
    #[must_use]
    const fn coordinate_exited() -> Option<ControlAction> {
        Self::coordinate_key_pressed('\r')
    }

    /// Reimplements Ghidra function `FUN_01510680` at `0x01510680`.
    ///
    /// A rejected coordinate restores the selected stored bound. Explicit
    /// Right selection restores the upper bound; every other state follows the
    /// recovered Left branch. The existing display model and editor adapter
    /// provide the value and formatting boundary without a new crate.
    fn coordinate_error(&mut self) -> Option<ControlAction> {
        let mut editor = CoordinateTextAdapter(&mut self.coordinate_text);
        if self.selected_coordinate == Some(CoordinateBound::Right) {
            self.display_controls.show_right_bound(&mut editor);
        } else {
            self.display_controls.show_left_bound(&mut editor);
        }
        None
    }

    /// Reimplements Ghidra function `FUN_01510690` at `0x01510690`.
    ///
    /// The spin-control end callback only arms the next shared coordinate
    /// update for commit. It does not parse text, change a bound, or update the
    /// graph itself. The iced host pointer-release subscription sends this
    /// message because a standard button has no end-click callback.
    const fn coordinate_step_ended(&mut self) -> Option<ControlAction> {
        self.coordinate_commit_pending = true;
        None
    }

    /// Reimplements Ghidra function `FUN_015106a0` at `0x015106A0`.
    ///
    /// A valid A-D selection stores the corresponding group and requests a
    /// rebuild of its per-channel pattern buffer and visible pattern text. A
    /// missing or out-of-range selection is a complete no-op. The iced host
    /// maps the stable index to its owned group object.
    fn pattern_group_changed(&mut self, index: Option<usize>) -> Option<ControlAction> {
        let index = index.filter(|index| *index < PATTERN_GROUPS.len())?;
        self.selected_pattern_group = Some(PATTERN_GROUPS[index]);
        Some(ControlAction::SelectPatternGroup {
            index,
            refresh_pattern: true,
        })
    }

    fn coordinate_text_changed(&mut self, value: String) -> Option<ControlAction> {
        self.coordinate_text = value;
        None
    }

    fn pattern_text_changed(&mut self, value: String) -> Option<ControlAction> {
        self.values[4] = value;
        self.pattern_cursor = self
            .pattern_cursor
            .min(self.values[4].chars().count().saturating_sub(1));
        None
    }

    /// Reimplements Ghidra function `FUN_01510730` at `0x01510730`.
    ///
    /// Enter commits the current pattern. A normal key replaces the selected
    /// signal symbol only when both the selected character and typed character
    /// belong to the `-`, `0`, `1`, `X`, or `Z` alphabet. Lowercase signal
    /// letters become uppercase. The one-character selection advances without
    /// entering the closing delimiter. Other keys are consumed as no-ops.
    /// The standard library supplies Unicode-safe character replacement, while
    /// iced supplies the editor messages, so no additional crate is required.
    fn pattern_key_pressed(&mut self, key: char) -> Option<ControlAction> {
        if key == '\r' {
            return Some(ControlAction::CommitPatternText(self.values[4].clone()));
        }

        let mut characters = self.values[4].chars().collect::<Vec<_>>();
        let selected = characters.get(self.pattern_cursor).copied()?;
        if !Self::is_pattern_symbol(selected) || !Self::is_pattern_symbol(key) {
            return None;
        }

        characters[self.pattern_cursor] = key.to_ascii_uppercase();
        self.values[4] = characters.iter().collect();
        self.pattern_cursor += 1;
        if characters.len().saturating_sub(1) <= self.pattern_cursor {
            self.pattern_cursor = self.pattern_cursor.saturating_sub(1);
        }
        None
    }

    const fn is_pattern_symbol(value: char) -> bool {
        matches!(value, '-' | '0' | '1' | 'X' | 'Z' | 'x' | 'z')
    }

    fn repeat_text_changed(&mut self, value: String) -> Option<ControlAction> {
        self.repeat_text = value;
        None
    }

    /// Reimplements Ghidra function `FUN_01512490` at `0x01512490`.
    ///
    /// An invalid integer edit restores the visible repeat count from the last
    /// accepted model value. This iced state update does not dispatch waveform
    /// work and requires no additional parsing crate.
    fn repeating_edit_error(&mut self) -> Option<ControlAction> {
        self.repeat_text = self.accepted_repeat_count.to_string();
        None
    }

    /// Reimplements Ghidra function `FUN_015124f0` at `0x015124F0`.
    ///
    /// Enter is consumed and copies a valid positive integer from the iced
    /// editor into the accepted repeat-count state. Invalid text follows the
    /// editor error path and restores the previous value. Other keys do not
    /// commit. Standard integer parsing is sufficient, so no extra crate is
    /// required.
    fn repeating_edit_key_pressed(&mut self, key: char) -> Option<ControlAction> {
        if key != '\r' {
            return None;
        }

        if let Some(value) = self
            .repeat_text
            .parse::<u32>()
            .ok()
            .filter(|value| *value > 0)
        {
            self.accepted_repeat_count = value;
        } else {
            return self.repeating_edit_error();
        }
        None
    }

    const fn repeat_interval_clicked() -> ControlAction {
        ControlAction::Waveform(WaveformEditOperation::Repeat(1))
    }

    const fn insert_interval_clicked() -> ControlAction {
        ControlAction::Waveform(WaveformEditOperation::Insert)
    }

    const fn waveform_action(operation: WaveformEditOperation) -> ControlAction {
        ControlAction::Waveform(operation)
    }

    /// Reimplements Ghidra function `FUN_01512100` at `0x01512100`.
    ///
    /// The `PatternEdit` key-down event delegates the original iced key and
    /// modifier state to the shared bounded-editor path. Exactly one leading
    /// delimiter and one trailing delimiter stay outside the editable region.
    /// The typed adapter preserves that boundary contract without duplicating
    /// keyboard navigation behavior or requiring another crate.
    const fn pattern_key_down(key: Key, modifiers: Modifiers) -> ControlAction {
        ControlAction::ConstrainPatternEditor {
            key,
            modifiers,
            editable_region: PatternEditableRegion {
                protected_prefix: 1,
                protected_suffix: 1,
            },
        }
    }

    /// Reimplements Ghidra function `FUN_015109f0` at `0x015109F0`.
    ///
    /// A non-Enter key leaves the form-specific path idle. Enter commits the
    /// current group label through the shared editor and then returns the five
    /// required refresh operations in recovered order. Iced supplies the text
    /// input submit message; the typed action keeps the model work outside the
    /// view and requires no additional crate.
    fn group_label_key_pressed(&self, key: char) -> Option<ControlAction> {
        if key != '\r' {
            return None;
        }

        Some(ControlAction::CommitGroupLabel {
            label: self.values[0].clone(),
            follow_up: [
                GroupLabelCommitStep::ReindexEnabledChannels,
                GroupLabelCommitStep::ApplyEnabledChannels,
                GroupLabelCommitStep::CopyPatternGroups,
                GroupLabelCommitStep::SelectFirstPatternGroup,
                GroupLabelCommitStep::RefreshPatternView,
            ],
        })
    }

    /// Reimplements Ghidra function `FUN_01512d30` at `0x01512D30`.
    fn group_label_exited(&self) -> Option<ControlAction> {
        self.group_label_key_pressed('\r')
    }

    /// Reimplements Ghidra function `FUN_01512950` at `0x01512950`.
    ///
    /// A missing group selection is a no-op. A selected iced row becomes the
    /// current channel group and requests the five dependent control updates
    /// in recovered order. The owning model resolves the dynamic group object;
    /// this view adapter therefore needs no duplicate group storage or crate.
    fn group_label_box_changed(&mut self, index: Option<usize>) -> Option<ControlAction> {
        let index = index?;
        self.selected_channel_group = Some(index);
        Some(ControlAction::SelectChannelGroup {
            index,
            synchronize: [
                ChannelGroupSelectionStep::LoadEndpointRange,
                ChannelGroupSelectionStep::SelectEndpointChannel,
                ChannelGroupSelectionStep::RefreshEndpointSummary,
                ChannelGroupSelectionStep::LoadEnabledState,
                ChannelGroupSelectionStep::LoadGroupLabel,
            ],
        })
    }

    /// Reimplements Ghidra function `FUN_01512970` at `0x01512970`.
    ///
    /// A missing iced combo selection is a no-op. A valid channel index is
    /// delegated to the established synchronizer, which owns From and To range
    /// rules, attached-group selection, enabled state, endpoint text, and range
    /// control state. This adapter requires no additional crate.
    const fn channel_box_changed(index: Option<usize>) -> Option<ControlAction> {
        match index {
            Some(index) => Some(ControlAction::SynchronizeChannelSelection(index)),
            None => None,
        }
    }

    /// Reimplements Ghidra function `FUN_015129d0` at `0x015129D0`.
    ///
    /// Pressing the iced move control resets Cursor A to the visible left
    /// bound and starts the shared left-move interaction. The typed action lets
    /// the host own pointer capture and repeat timing without another crate.
    const fn move_a_cursor_left_started() -> ControlAction {
        ControlAction::BeginCursorMove {
            cursor: CursorMarker::A,
            direction: CursorMoveDirection::Left,
            start_bound: CursorMoveStartBound::Visible(CoordinateBound::Left),
        }
    }

    /// Reimplements Ghidra function `FUN_01512a30` at `0x01512A30`.
    const fn move_a_cursor_left_ended() -> ControlAction {
        ControlAction::EndCursorMove {
            cursor: CursorMarker::A,
            direction: CursorMoveDirection::Left,
            order_constraint: None,
        }
    }

    /// Reimplements Ghidra function `FUN_01512a70` at `0x01512A70`.
    const fn move_a_cursor_right_started() -> ControlAction {
        ControlAction::BeginCursorMove {
            cursor: CursorMarker::A,
            direction: CursorMoveDirection::Right,
            start_bound: CursorMoveStartBound::Visible(CoordinateBound::Right),
        }
    }

    /// Reimplements Ghidra function `FUN_01512ab0` at `0x01512AB0`.
    const fn move_a_cursor_right_ended() -> ControlAction {
        ControlAction::EndCursorMove {
            cursor: CursorMarker::A,
            direction: CursorMoveDirection::Right,
            order_constraint: Some(CursorOrderConstraint::CursorBAfterAByOnePeriod),
        }
    }

    /// Reimplements Ghidra function `FUN_01512bb0` at `0x01512BB0`.
    const fn move_b_cursor_left_started() -> ControlAction {
        ControlAction::BeginCursorMove {
            cursor: CursorMarker::B,
            direction: CursorMoveDirection::Left,
            start_bound: CursorMoveStartBound::CursorAPlusOnePeriod,
        }
    }

    /// Reimplements Ghidra function `FUN_01512c70` at `0x01512C70`.
    const fn move_b_cursor_left_ended() -> ControlAction {
        ControlAction::EndCursorMove {
            cursor: CursorMarker::B,
            direction: CursorMoveDirection::Left,
            order_constraint: None,
        }
    }

    /// Reimplements Ghidra function `FUN_01512cb0` at `0x01512CB0`.
    const fn move_b_cursor_right_started() -> ControlAction {
        ControlAction::BeginCursorMove {
            cursor: CursorMarker::B,
            direction: CursorMoveDirection::Right,
            start_bound: CursorMoveStartBound::Visible(CoordinateBound::Right),
        }
    }

    /// Reimplements Ghidra function `FUN_01512cf0` at `0x01512CF0`.
    const fn move_b_cursor_right_ended() -> ControlAction {
        ControlAction::EndCursorMove {
            cursor: CursorMarker::B,
            direction: CursorMoveDirection::Right,
            order_constraint: None,
        }
    }

    /// Reimplements Ghidra function `FUN_015133b0` at `0x015133B0`.
    const fn form_close_query(request: CloseQueryRequest) -> CloseQueryResult {
        let can_close = !request.application_exit_active || !request.instrument_close_blocked;
        CloseQueryResult {
            can_close,
            warning: if can_close { None } else { Some(CLOSE_WARNING) },
        }
    }

    const fn close_query_action(request: CloseQueryRequest) -> ControlAction {
        ControlAction::CloseQuery(Self::form_close_query(request))
    }

    /// Reimplements Ghidra function `FUN_015133c0` at `0x015133C0`.
    fn channel_edit_key_pressed(request: ChannelLabelKeyRequest) -> Option<ControlAction> {
        if request.key != '\r' {
            return None;
        }

        Some(ControlAction::HandleChannelLabelKey {
            consumed: true,
            committed_label: (request.edited_channel_index == request.active_channel_index)
                .then_some(request.text),
        })
    }

    /// Reimplements Ghidra function `FUN_015133d0` at `0x015133D0`.
    const fn form_resized() -> ControlAction {
        ControlAction::ResizeLayout(GeneratorResizePolicy {
            run_base_layout: true,
            scroll_scale_factor: 4,
            default_display_inset: 24,
            preserve_panel_height_in_compact_mode: true,
            panel_height_scale_tenths: 24,
            reference_height_scale_tenths: 3,
        })
    }

    /// Reimplements Ghidra function `FUN_015133f0` at `0x015133F0`.
    const fn form_can_resize() -> ControlAction {
        ControlAction::ApplySharedResizeConstraints
    }

    /// Reimplements Ghidra function `FUN_015133e0` at `0x015133E0`.
    const fn form_hidden() -> ControlAction {
        ControlAction::SetInstrumentVisible(false)
    }

    /// Reimplements Ghidra function `FUN_01513410` at `0x01513410`.
    const fn screen_double_clicked() -> ControlAction {
        ControlAction::DisplaySurface(DisplaySurfaceEvent::DoubleClick)
    }

    /// Reimplements Ghidra function `FUN_01513420` at `0x01513420`.
    const fn screen_mouse_pressed() -> ControlAction {
        ControlAction::DisplaySurface(DisplaySurfaceEvent::MouseDown)
    }

    /// Reimplements Ghidra function `FUN_01513450` at `0x01513450`.
    const fn screen_mouse_moved() -> ControlAction {
        ControlAction::DisplaySurface(DisplaySurfaceEvent::MouseMove)
    }

    /// Reimplements Ghidra function `FUN_01513480` at `0x01513480`.
    const fn screen_mouse_released() -> ControlAction {
        ControlAction::DisplaySurface(DisplaySurfaceEvent::MouseUp {
            constrained_mode: 4,
            order_constraint: CursorOrderConstraint::CursorBAfterAByOnePeriod,
            synchronize_cursors: true,
        })
    }

    /// Reimplements Ghidra function `FUN_01512990` at `0x01512990`.
    #[must_use]
    fn select_from_endpoint(&self) -> ControlAction {
        let mut combo = ComboActionAdapter::default();
        self.endpoints.show_from(&mut combo);
        combo
            .0
            .unwrap_or(ControlAction::SelectChannelIndex(self.endpoints.from))
    }

    /// Reimplements Ghidra function `FUN_015129b0` at `0x015129B0`.
    #[must_use]
    fn select_to_endpoint(&self) -> ControlAction {
        let mut combo = ComboActionAdapter::default();
        self.endpoints.show_to(&mut combo);
        combo
            .0
            .unwrap_or(ControlAction::SelectChannelIndex(self.endpoints.to))
    }

    const fn save_target(index: i32) -> Option<&'static str> {
        match index {
            0 => Some(SAVE_TARGETS[0]),
            1 => Some(SAVE_TARGETS[1]),
            2 => Some(SAVE_TARGETS[2]),
            _ => None,
        }
    }

    fn load_target(index: i32) -> Option<&'static str> {
        usize::try_from(index)
            .ok()
            .and_then(|index| LOAD_TARGETS.get(index))
            .copied()
    }

    fn dialog_controls(&self) -> Element<'_, Message> {
        match (&self.save_dialog, &self.load_dialog) {
            (Some(dialog), _) => column![
                text("Save data"),
                pick_list(
                    SAVE_TARGETS,
                    Self::save_target(dialog.selected_index),
                    |value| Message::SaveTargetSelected(match value {
                        "Definition file" => 0,
                        "Sample data" => 1,
                        _ => 2,
                    })
                ),
                row![
                    button("OK").on_press(Message::SaveAccepted),
                    button("Cancel").on_press(Message::SaveCancelled),
                    button("Cancel picker").on_press(Message::SavePickerCompleted(None)),
                ]
                .spacing(4),
            ]
            .spacing(4)
            .into(),
            (None, Some(dialog)) => column![
                text("Load data"),
                pick_list(
                    LOAD_TARGETS,
                    Self::load_target(dialog.selected_index),
                    |value| Message::LoadTargetSelected(i32::from(value == "Tina"))
                ),
                row![
                    button("OK").on_press(Message::LoadAccepted),
                    button("Cancel").on_press(Message::LoadCancelled),
                    button("Cancel picker").on_press(Message::LoadPickerCompleted(None)),
                ]
                .spacing(4),
            ]
            .spacing(4)
            .into(),
            (None, None) => column![].into(),
        }
    }

    /// Maps Ghidra function `FUN_0150fa60` at `0x0150FA60` to iced's
    /// declarative paint lifecycle.
    ///
    /// Iced clears and clips the widget surface before it renders the current
    /// display tree. The view rebuild draws the graph surface and its current
    /// controls, so the adapter does not issue an imperative repaint or keep a
    /// native canvas handle. No additional graphics crate is required.
    fn display_surface() -> Element<'static, Message> {
        window_shell::surface("Digital Signal Generator display surface")
    }

    #[cfg(test)]
    const fn set_display_bounds(&mut self, left: f64, right: f64) {
        self.display_controls = DisplayControlModel::new(left, right);
    }

    #[cfg(test)]
    #[must_use]
    const fn selected_coordinate(&self) -> Option<CoordinateBound> {
        self.selected_coordinate
    }

    #[cfg(test)]
    #[must_use]
    fn coordinate_text(&self) -> &str {
        &self.coordinate_text
    }

    #[cfg(test)]
    #[must_use]
    fn group_label(&self) -> &str {
        &self.values[0]
    }

    /// Builds the controls associated with `SCREENSHOT` and `FORM_RESOURCE`.
    /// `ORIGINAL_FUNCTION` preserves the recovered function connection when available.
    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub fn view(&self) -> Element<'_, Message> {
        let menu = window_shell::empty_menu();
        let toolbar: Element<'_, Message> = container(
            row![
                button("Start").on_press(Message::StartPressed),
                button("Stop").on_press(Message::StopPressed),
                button("Data Load").on_press(Message::DataLoadPressed),
                button("Data Save").on_press(Message::DataSavePressed),
                button("Settings").on_press(Message::NoOp),
            ]
            .spacing(4),
        )
        .padding([3, 6])
        .width(Length::Fill)
        .into();
        let clock_editor: Element<'_, Message> = if self.period_editor_visible {
            row![
                text("Period").width(Length::FillPortion(2)),
                text_input("", &self.values[3])
                    .on_input(move |value| Message::TextChanged(3, value))
                    .on_submit(Message::ClockPeriodSubmitted)
                    .width(Length::FillPortion(3)),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        } else {
            debug_assert!(self.length_editor_visible);
            row![
                text("Length").width(Length::FillPortion(2)),
                text_input("", &self.values[5])
                    .on_input(move |value| Message::TextChanged(5, value))
                    .on_submit(Message::MeasurementLengthSubmitted)
                    .width(Length::FillPortion(3)),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        };
        let dialog_controls = self.dialog_controls();
        let body: Element<'_, Message> = row![
            container(scrollable(
                column![
                    dialog_controls,
                    row![
                        text("Channel").width(Length::FillPortion(2)),
                        pick_list(
                            ["Channel 1", "Channel 2", "Channel 3", "Channel 4"],
                            self.selections[0],
                            move |value| { Message::OptionSelected(0, value) }
                        )
                        .width(Length::FillPortion(3)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    row![
                        text("Group Label").width(Length::FillPortion(2)),
                        text_input("", &self.values[0])
                            .on_input(move |value| Message::TextChanged(0, value))
                            .on_submit(Message::GroupLabelSubmitted)
                            .width(Length::FillPortion(3)),
                        button("Del").on_press(Message::DeleteGroupPressed),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    checkbox("On", self.checks[0])
                        .on_toggle(move |value| Message::Toggle(0, value)),
                    row![
                        button("From").on_press(Message::FromEndpointSelected),
                        text_input("", &self.values[1])
                            .on_input(move |value| Message::TextChanged(1, value))
                            .width(Length::FillPortion(3)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    row![
                        button("To").on_press(Message::ToEndpointSelected),
                        text_input("", &self.values[2])
                            .on_input(move |value| Message::TextChanged(2, value))
                            .width(Length::FillPortion(3)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    row![
                        text("Clock").width(Length::FillPortion(2)),
                        button("Period").on_press(Message::PeriodEditorSelected),
                        button("Length").on_press(Message::LengthEditorSelected),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    row![
                        clock_editor,
                        button("Down").on_press(Message::ClockStepDown),
                        button("Up").on_press(Message::ClockStepUp),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                    row![
                        text("Mode").width(Length::FillPortion(2)),
                        pick_list(["Step", "Burst"], self.selections[1], move |value| {
                            Message::OptionSelected(1, value)
                        })
                        .width(Length::FillPortion(3)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    row![
                        text("Level").width(Length::FillPortion(2)),
                        pick_list(
                            ["Default", "Option 1", "Option 2"],
                            self.selections[2],
                            move |value| { Message::OptionSelected(2, value) }
                        )
                        .width(Length::FillPortion(3)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    row![
                        text("Trigger").width(Length::FillPortion(2)),
                        pick_list(
                            ["Default", "Option 1", "Option 2"],
                            self.selections[3],
                            move |value| { Message::OptionSelected(3, value) }
                        )
                        .width(Length::FillPortion(3)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    row![
                        text("Pattern group").width(Length::FillPortion(2)),
                        pick_list(PATTERN_GROUPS, self.selected_pattern_group, |value| {
                            Message::PatternGroupSelected(
                                PATTERN_GROUPS
                                    .iter()
                                    .position(|candidate| *candidate == value)
                                    .unwrap_or(PATTERN_GROUPS.len()),
                            )
                        })
                        .width(Length::FillPortion(3)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    row![
                        text("Pattern").width(Length::FillPortion(2)),
                        text_input("", &self.values[4])
                            .on_input(Message::PatternTextChanged)
                            .on_submit(Message::PatternSubmitted)
                            .width(Length::FillPortion(3)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(8)
            ))
            .padding(8)
            .width(Length::Fixed(300.0))
            .height(Length::Fill),
            column![
                row![
                    button("Up").on_press(Message::ScrollUp),
                    button("Down").on_press(Message::ScrollDown),
                    button("Left").on_press(Message::ScrollLeft),
                    button("Right").on_press(Message::ScrollRight),
                    button("Time").on_press(Message::TimeAxisSelected),
                    button("Click").on_press(Message::ClickAxisSelected),
                ]
                .spacing(4),
                Self::display_surface(),
                row![
                    button("Set").on_press(Message::SetIntervalPressed),
                    button("Insert").on_press(Message::InsertIntervalPressed),
                    button("Delete").on_press(Message::DeleteIntervalPressed),
                    text_input("", &self.repeat_text)
                        .on_input(Message::RepeatTextChanged)
                        .on_submit(Message::RepeatSubmitted)
                        .width(Length::Fixed(48.0)),
                    button("Repeat").on_press(Message::RepeatIntervalPressed),
                ]
                .spacing(4),
                row![
                    button("Left bound")
                        .on_press(Message::CoordinateSelected(CoordinateBound::Left)),
                    text_input("", &self.coordinate_text)
                        .on_input(Message::CoordinateTextChanged)
                        .on_submit(Message::CoordinateSubmitted)
                        .width(Length::Fixed(120.0)),
                    button("Down").on_press(Message::CoordinateStepDown),
                    button("Up").on_press(Message::CoordinateStepUp),
                    button("Right bound")
                        .on_press(Message::CoordinateSelected(CoordinateBound::Right)),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            ]
            .spacing(4),
        ]
        .spacing(6)
        .padding(6)
        .width(Length::Fill)
        .height(Length::Fill)
        .into();

        window_shell::frame(TITLE, menu, toolbar, body, STATUS)
    }
}

#[cfg(test)]
mod digital_signal_generator_tests;
