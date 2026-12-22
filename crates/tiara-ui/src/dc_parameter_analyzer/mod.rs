//! DC Parameter Analyzer state and plot adapters.

use iced::Color;
use std::time::Duration;
use tiara_core::numeric_format::{ParseEngineeringNumberError, parse_engineering_number};
use tiara_core::source_ranges::SourceRanges;

use crate::signal_analyzer::{
    ResizeDecision, ResizePolicy, ResizeRequest, constrain_measurement_window_resize,
};
use crate::xy_recorder::model::{
    RecorderScreenInteractionHost, ScreenDoubleClickAction, ScreenDoubleClickInput,
    ScreenMouseDownInput, ScreenMouseMoveInput, route_measurement_surface_double_click,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChannelId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TraceSourceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TraceAttributesId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlotAttachmentId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TraceSource {
    pub id: TraceSourceId,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DcAnalyzerChannel {
    pub id: ChannelId,
    pub enabled: bool,
    pub sensitivity_index: u8,
    pub sensitivity_count: u8,
    pub source_type_code: u16,
    pub primary_source: Option<TraceSource>,
    pub secondary_source: Option<TraceSourceId>,
    pub subtraces: Vec<TraceSourceId>,
    pub selected_subtrace: usize,
    pub attributes: TraceAttributesId,
    pub color: Color,
    pub unit_per_division: f64,
    pub position: f64,
    pub attachment: Option<PlotAttachmentId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TraceAttachFlags {
    pub first: bool,
    pub second: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttachYTraceRequest {
    pub channel: ChannelId,
    pub source: TraceSourceId,
    pub attributes: TraceAttributesId,
    pub color: Color,
    pub minimum: f64,
    pub maximum: f64,
    pub channel_position: f64,
    pub form_vertical_position: f64,
    pub flags: TraceAttachFlags,
    pub caller_context: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachYChannelOutcome {
    MissingPrimarySource,
    MissingSelectedSubtrace,
    Attached(PlotAttachmentId),
}

pub trait DcAnalyzerPlotHost {
    fn attach_y_trace(&mut self, request: AttachYTraceRequest) -> PlotAttachmentId;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcScreenPaintPlan {
    pub right: u32,
    pub bottom: u32,
    pub background_rgb: u32,
    pub paint_plot: bool,
    pub paint_readouts: bool,
    pub invalidate_front_overlay: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcResizeInput {
    pub ui_scale_percent: u32,
    pub header_height: Option<u32>,
    pub compact_layout: bool,
    pub reference_height: u32,
    pub plot_available: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcResizeLayout {
    pub scaled_text_metric: u32,
    pub plot_top: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasurementRecordingMode {
    Average,
    Rms,
    Momentary,
}

impl MeasurementRecordingMode {
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Average => 0,
            Self::Rms => 1,
            Self::Momentary => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcRecordingModeChangeOutcome {
    NoSelection,
    Applied {
        mode: MeasurementRecordingMode,
        auxiliary_window_restored: bool,
    },
}

pub trait DcRecordingModeChangeHost {
    fn close_auxiliary_measurement_window(&mut self) -> bool;
    fn set_recording_mode(&mut self, mode: MeasurementRecordingMode);
    fn synchronize_measurement_sources(&mut self);
    fn refresh_x_source(&mut self);
    fn refresh_y_channel(&mut self);
    fn apply_sweep_bounds(&mut self);
    fn clear_channel_overlays(&mut self);
    fn synchronize_plot_source(&mut self);
    fn apply_plot_layout(&mut self);
    fn reset_cursor_readouts(&mut self);
    fn ensure_auxiliary_measurement_window(&mut self) -> bool;
    fn show_auxiliary_measurement_window(&mut self);
    fn position_auxiliary_measurement_window(&mut self);
    fn refresh_recording_mode_status(&mut self, mode: MeasurementRecordingMode);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeasurementDescriptorId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedMeasurementValue {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DcMeasurementResult {
    pub source: NamedMeasurementValue,
    pub channel: NamedMeasurementValue,
    pub payload_id: u64,
    pub continue_acquisition: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct DcMeasurementRequest<'a> {
    pub descriptors: &'a [MeasurementDescriptorId],
    pub recording_mode: MeasurementRecordingMode,
    pub reset: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcquisitionState {
    Inactive,
    Active,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcCloseQueryBlock {
    ActiveMeasurementInstrument,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcCloseQueryResult {
    pub allow_close: bool,
    pub block: Option<DcCloseQueryBlock>,
}

pub const DC_ACQUISITION_START_MESSAGE: u16 = 0x0538;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcAcquisitionStartOutcome {
    AlreadyActive,
    Queued,
}

pub trait DcAcquisitionStartHost {
    fn queue_acquisition_start(&mut self, message_code: u16);
}

pub const DC_MEASUREMENT_ERASE_MESSAGE: u16 = 0x0539;

pub trait DcMeasurementEraseRequestHost {
    fn queue_measurement_erase(&mut self, message_code: u16);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcMeasurementEraseMessage {
    pub code: u16,
    pub token: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcMeasurementEraseOutcome {
    StaleMessage,
    Reposted,
    Erased(DcMeasurementUpdateOutcome),
}

pub trait DcMeasurementEraseWorkerHost: DcMeasurementUpdateHost {
    fn erase_message_is_current(&mut self, message: DcMeasurementEraseMessage) -> bool;
    fn repost_erase(&mut self, message: DcMeasurementEraseMessage, delay: Duration);
    fn cancel_status_display(&mut self);
    fn remove_all_graph_curves(&mut self);
    fn update_active_graph(&mut self);
    fn refresh_recording_mode_status(&mut self, mode: MeasurementRecordingMode);
}

pub const DC_ACQUISITION_CALLBACK_MESSAGE: u16 = 0x052f;
pub const DC_CURSOR_REPEAT_MESSAGE: u16 = 0x0531;
pub const DC_CURSOR_REPEAT_CONTINUATION_MESSAGE: u16 = 0x0532;
pub const DC_CURSOR_TOGGLE_MESSAGE: u16 = 0x053a;
pub const DC_CURSOR_CURVE_MESSAGE: u16 = 0x053b;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcCursorMoveDirection {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcCursorRepeatState {
    pub direction: Option<DcCursorMoveDirection>,
    pub step: i32,
    pub delay: Duration,
}

impl Default for DcCursorRepeatState {
    fn default() -> Self {
        Self {
            direction: None,
            step: 0,
            delay: Duration::ZERO,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcCursorMoveStartOutcome {
    IgnoredButton,
    Started,
}

pub trait DcCursorMoveHost {
    fn schedule_cursor_repeat(&mut self, message_code: u16, delay: Duration);
    fn move_cursor_once(&mut self, direction: DcCursorMoveDirection, step: i32);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcCursorMoveEndOutcome {
    IgnoredButton,
    Ended,
}

pub trait DcCursorReleaseHost {
    fn cancel_cursor_message(&mut self, message_code: u16);
    fn finish_cursor_move(&mut self, direction: DcCursorMoveDirection);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcControlRoute {
    Local,
    Remote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcCursorSelection {
    A,
    B,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcCursorCurveState {
    pub route: DcControlRoute,
    pub selected_cursor: Option<DcCursorSelection>,
    pub plot_state_code: u8,
    pub curve_count: usize,
    pub cursor_a_curve: Option<usize>,
    pub cursor_b_curve: Option<usize>,
    pub cursor_a_active: bool,
    pub cursor_b_active: bool,
    pub readout_revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcCursorCurveOutcome {
    RemoteQueued,
    RefreshedWithoutSelection,
    Selected {
        cursor: DcCursorSelection,
        curve_index: usize,
    },
}

pub trait DcCursorCurveHost {
    fn send_remote_cursor_curve_command(
        &mut self,
        message_code: u16,
        direction: u8,
        timeout_ms: u32,
    );
    fn replace_cursor_curve(&mut self, cursor: DcCursorSelection, curve_index: usize);
    fn refresh_cursor_readouts(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcCursorToggleOutcome {
    RemoteQueued,
    RefreshedWithoutSelection,
    Unchanged,
    Enabled(DcCursorSelection),
    Disabled(DcCursorSelection),
}

pub trait DcCursorToggleHost {
    fn send_remote_cursor_toggle(&mut self, message_code: u16, enabled: bool, timeout_ms: u32);
    fn create_cursor(&mut self, cursor: DcCursorSelection);
    fn remove_cursor(&mut self, cursor: DcCursorSelection);
    fn refresh_cursor_readouts(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcCursorSelectionOutcome {
    NotSelected,
    Synchronized,
}

pub trait DcCursorSelectionHost {
    fn set_cursor_on_down(&mut self, down: bool);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DcXSourceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcXSource {
    pub id: DcXSourceId,
    pub active: bool,
    pub measurement_mode: usize,
    pub unit_kind: u8,
    pub sensitivity: f64,
    pub horizontal_position: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcXChannelMode {
    Constant,
    LinearSweep,
    LogarithmicSweep,
}

impl DcXChannelMode {
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Constant => 0,
            Self::LinearSweep => 1,
            Self::LogarithmicSweep => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcXChannelModeState {
    pub mode: DcXChannelMode,
    pub horizontal_position_controls_enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcXChannelModeChangeOutcome {
    NoSelection,
    MissingSource,
    Updated(DcXChannelMode),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcSweepEndpoint {
    Start,
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcXSourceSelectionState {
    pub selected_source: Option<DcXSourceId>,
    pub stop_button_down: bool,
    pub displayed_measurement_mode: Option<usize>,
    pub source_controls_enabled: bool,
    pub displayed_sensitivity: f64,
    pub displayed_horizontal_position: f64,
    pub sweep_measurement_unit: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcXSourceSelectionOutcome {
    NoSelection,
    RefreshedCurrent(DcXSourceId),
    Selected(DcXSourceId),
}

pub trait DcXSourceSelectionHost {
    fn stop_acquisition(&mut self);
    fn select_controller_source(&mut self, source_index: usize);
    fn set_measurement_mode(&mut self, mode_index: usize);
    fn set_source_controls_enabled(&mut self, enabled: bool);
    fn set_x_sensitivity(&mut self, value: f64);
    fn set_horizontal_position(&mut self, value: f64);
    fn set_sweep_measurement_unit(&mut self, unit: &'static str);
    fn refresh_sweep_endpoint(&mut self, endpoint: DcSweepEndpoint, source_index: usize);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcAcquisitionStartMessage {
    pub code: u16,
    pub token: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcSweepSourceDescriptor {
    pub output_id: Option<u16>,
    pub sweep_enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DcDataControlsState {
    pub load_enabled: bool,
    pub save_enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcDataLoadOutcome {
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcDataSaveOutcome {
    NoCompletedCurve,
    Published(DcCurveHandle),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcSupportWriterSlot {
    Primary,
    Secondary,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DcAcquisitionStartState {
    pub acquisition: AcquisitionState,
    pub aborted: bool,
    pub transient_curve: Option<DcCurveHandle>,
    pub data_controls: DcDataControlsState,
    pub stop_button_down: bool,
    pub primary_mode: u8,
    pub secondary_mode: u8,
    pub interval_per_point: f64,
    pub sources: Vec<DcSweepSourceDescriptor>,
    pub selected_source: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcSweepStartRequest {
    pub source_index: usize,
    pub output_id: u16,
    pub interval_per_point: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcAcquisitionWorkerOutcome {
    AlreadyActive,
    StaleMessage,
    Reposted,
    Started { generator_started: bool },
    StartedThenStopped { generator_started: bool },
}

pub trait DcAcquisitionWorkerHost {
    fn start_message_is_current(&mut self, message: DcAcquisitionStartMessage) -> bool;
    fn preflight_ready(&mut self) -> bool;
    fn repost_start(&mut self, message: DcAcquisitionStartMessage, delay: Duration);
    fn ensure_function_generator(&mut self) -> bool;
    fn prepare_fixed_source(&mut self, source_index: usize, output_id: u16);
    fn prepare_sweep_source(&mut self, request: DcSweepStartRequest);
    fn register_generator_callback(&mut self, message_code: u16);
    fn start_generator(&mut self);
    fn set_data_controls_enabled(&mut self, enabled: bool);
    fn update_graph(&mut self, destructive: bool);
    fn publish_runtime_modes(&mut self, primary: u8, secondary: u8);
    fn apply_sweep_bounds(&mut self, update: bool);
    fn acquisition_can_continue(&mut self) -> bool;
    fn stop_acquisition(&mut self);
}

/// Implements Ghidra function `FUN_01b68d60` at `0x01B68D60`.
///
/// Handles the DC Parameter Analyzer data-load command. The recovered form's
/// virtual load provider is disabled, so the command returns without opening a
/// dialog or changing data, plot, cursor, error, or persistent state.
#[must_use]
pub const fn load_dc_measurement_data() -> DcDataLoadOutcome {
    DcDataLoadOutcome::Disabled
}

/// Implements Ghidra function `FUN_01b68d80` at `0x01B68D80`.
///
/// Preserves the caller's close decision during a normal window query. During
/// application shutdown, it permits an inactive analyzer and blocks an active
/// measurement instrument with a typed reason for the Iced message mapper.
#[must_use]
pub const fn query_dc_parameter_analyzer_close(
    application_exiting: bool,
    acquisition: AcquisitionState,
    current_decision: bool,
) -> DcCloseQueryResult {
    if !application_exiting {
        return DcCloseQueryResult {
            allow_close: current_decision,
            block: None,
        };
    }
    if matches!(acquisition, AcquisitionState::Active) {
        return DcCloseQueryResult {
            allow_close: false,
            block: Some(DcCloseQueryBlock::ActiveMeasurementInstrument),
        };
    }
    DcCloseQueryResult {
        allow_close: true,
        block: None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DcSweepProgressState {
    pub current_value: f64,
    pub step: f64,
    pub remaining_points: u32,
    pub series_point_count: u32,
    pub series_initialized: bool,
    pub sweep_unit: String,
    pub interval_per_point: f64,
    pub stop_button_down: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcSweepPointRequest<'a> {
    pub value: f64,
    pub unit: &'a str,
    pub create_series: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcSweepAdvanceOutcome {
    Stopped,
    Advanced { remaining_points: u32 },
}

pub trait DcSweepAdvanceHost {
    fn stop_acquisition(&mut self);
    fn append_sweep_point(&mut self, request: DcSweepPointRequest<'_>);
    fn set_series_point_count(&mut self, count: u32);
    fn apply_next_fixed_source(&mut self, value: f64);
    fn apply_next_sweep_source(&mut self, interval_per_point: f64);
    fn register_generator_callback(&mut self, message_code: u16);
    fn start_generator(&mut self);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DcAcquisitionStopState {
    pub acquisition: AcquisitionState,
    pub aborted: bool,
    pub stop_button_down: bool,
    pub data_controls: DcDataControlsState,
    pub form_is_closing: bool,
    pub current_result: Option<DcCurveHandle>,
    pub fallback_result: Option<DcCurveHandle>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcAcquisitionStopOutcome {
    pub generator_stopped: bool,
    pub fallback_retained: bool,
}

pub trait DcAcquisitionStopHost {
    fn detach_generator_callback(&mut self);
    fn function_generator_available(&mut self) -> bool;
    fn stop_generator(&mut self);
    fn stop_measurement_controller(&mut self);
    fn refresh_recording_mode_status(&mut self);
    fn set_data_controls_enabled(&mut self, enabled: bool);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasurementEngineState {
    NotReady,
    Ready,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcMeasurementEngineKind {
    ExpectedDc,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasurementUpdatePhase {
    Idle,
    Busy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DcMeasurementUpdateState {
    pub acquisition: AcquisitionState,
    pub engine: MeasurementEngineState,
    pub engine_kind: DcMeasurementEngineKind,
    pub callback_ready: bool,
    pub callback_token: u64,
    pub update_phase: MeasurementUpdatePhase,
    pub reset_pending: bool,
    pub stop_button_down: bool,
    pub recording_mode: MeasurementRecordingMode,
    pub descriptors: Vec<MeasurementDescriptorId>,
    pub last_status: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcMeasurementUpdateOutcome {
    Inactive,
    EngineNotReady,
    Stopped,
    Processed,
}

pub trait DcMeasurementUpdateHost {
    fn read_result(&mut self, request: DcMeasurementRequest<'_>) -> DcMeasurementResult;
    fn refresh_source_state(&mut self);
    fn show_status(&mut self, status: &str);
    fn stop_acquisition(&mut self);
    fn process_enabled_channels(&mut self, result: &DcMeasurementResult);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GeneratorNotification {
    pub token: u64,
    pub payload: Option<u64>,
    pub serialized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcquisitionCallbackOutcome {
    Ignored,
    HandledImmediately,
    TokenRejected,
    Reposted,
    Result(DcMeasurementUpdateOutcome),
}

pub trait DcAcquisitionCallbackHost: DcMeasurementUpdateHost {
    fn message_is_blocked(&mut self, notification: GeneratorNotification) -> bool;
    fn handle_immediate_notification(&mut self);
    fn repost_notification(&mut self, notification: GeneratorNotification);
}

/// Implements Ghidra function `FUN_01b65d90` at `0x01B65D90`.
///
/// Queues the DC Parameter Analyzer start message only while acquisition is
/// inactive. The worker that receives the message owns source preparation and
/// the later active-state commit.
pub fn request_dc_acquisition_start(
    acquisition: AcquisitionState,
    host: &mut impl DcAcquisitionStartHost,
) -> DcAcquisitionStartOutcome {
    if acquisition == AcquisitionState::Active {
        return DcAcquisitionStartOutcome::AlreadyActive;
    }
    host.queue_acquisition_start(DC_ACQUISITION_START_MESSAGE);
    DcAcquisitionStartOutcome::Queued
}

/// Implements Ghidra function `FUN_01b675e0` at `0x01B675E0`.
///
/// Queues the serialized DC measurement erase message. Confirmation and
/// individual curve selection are not part of this wrapper.
pub fn request_dc_measurement_erase(host: &mut impl DcMeasurementEraseRequestHost) {
    host.queue_measurement_erase(DC_MEASUREMENT_ERASE_MESSAGE);
}

/// Implements Ghidra function `FUN_01b67610` at `0x01B67610`.
///
/// Validates and serializes a DC measurement erase against result processing.
/// A busy update reposts the command after 100 ms without mutation. A ready
/// pass requests a one-shot engine reset, disables status display, removes all
/// graph curves, updates the active graph, conditionally processes one result,
/// and refreshes the recording-mode status.
pub fn execute_dc_measurement_erase(
    state: &mut DcMeasurementUpdateState,
    message: DcMeasurementEraseMessage,
    host: &mut impl DcMeasurementEraseWorkerHost,
) -> DcMeasurementEraseOutcome {
    if !host.erase_message_is_current(message) {
        return DcMeasurementEraseOutcome::StaleMessage;
    }
    if state.update_phase == MeasurementUpdatePhase::Busy {
        host.repost_erase(message, Duration::from_millis(100));
        return DcMeasurementEraseOutcome::Reposted;
    }

    state.reset_pending = true;
    host.cancel_status_display();
    host.remove_all_graph_curves();
    host.update_active_graph();
    let result = process_measurement_result(state, host);
    host.refresh_recording_mode_status(state.recording_mode);
    DcMeasurementEraseOutcome::Erased(result)
}

/// Implements Ghidra function `FUN_01b65dd0` at `0x01B65DD0`.
///
/// Validates and executes a queued DC acquisition start. A blocked preflight is
/// reposted after 100 ms without committing state. A ready pass prepares fixed
/// sources and the first valid sweep source, starts the generator when that
/// source exists, then commits the common active UI and plot state. A failed
/// measurement-model query enters the normal Stop path after this commit.
pub fn execute_dc_acquisition_start(
    state: &mut DcAcquisitionStartState,
    message: DcAcquisitionStartMessage,
    host: &mut impl DcAcquisitionWorkerHost,
) -> DcAcquisitionWorkerOutcome {
    if state.acquisition == AcquisitionState::Active {
        return DcAcquisitionWorkerOutcome::AlreadyActive;
    }
    if !host.start_message_is_current(message) {
        return DcAcquisitionWorkerOutcome::StaleMessage;
    }
    if !host.preflight_ready() {
        host.repost_start(message, Duration::from_millis(100));
        return DcAcquisitionWorkerOutcome::Reposted;
    }

    let mut sweep_source = None;
    if host.ensure_function_generator() {
        for (source_index, source) in state.sources.iter().enumerate() {
            let Some(output_id) = source.output_id else {
                continue;
            };
            if sweep_source.is_none() && source.sweep_enabled {
                sweep_source = Some((source_index, output_id));
                state.selected_source = Some(source_index);
            } else if !source.sweep_enabled {
                host.prepare_fixed_source(source_index, output_id);
            }
        }
    }

    let generator_started = if let Some((source_index, output_id)) = sweep_source {
        host.prepare_sweep_source(DcSweepStartRequest {
            source_index,
            output_id,
            interval_per_point: state.interval_per_point,
        });
        host.register_generator_callback(DC_ACQUISITION_CALLBACK_MESSAGE);
        host.start_generator();
        true
    } else {
        false
    };

    state.acquisition = AcquisitionState::Active;
    state.aborted = false;
    state.transient_curve = None;
    state.data_controls.load_enabled = false;
    state.data_controls.save_enabled = false;
    host.set_data_controls_enabled(false);
    host.update_graph(false);
    host.publish_runtime_modes(state.primary_mode, state.secondary_mode);
    host.apply_sweep_bounds(true);

    if host.acquisition_can_continue() {
        DcAcquisitionWorkerOutcome::Started { generator_started }
    } else {
        state.stop_button_down = true;
        host.stop_acquisition();
        DcAcquisitionWorkerOutcome::StartedThenStopped { generator_started }
    }
}

/// Implements Ghidra function `FUN_01b66c10` at `0x01B66C10`.
///
/// Stops when no sweep point remains. Otherwise, appends the current typed
/// sweep point, advances the source value, decrements the remaining count,
/// updates the graph-series count, configures the next source values, and
/// starts the next generator callback cycle.
pub fn advance_dc_parameter_sweep(
    state: &mut DcSweepProgressState,
    host: &mut impl DcSweepAdvanceHost,
) -> DcSweepAdvanceOutcome {
    if state.remaining_points == 0 {
        state.stop_button_down = true;
        host.stop_acquisition();
        return DcSweepAdvanceOutcome::Stopped;
    }

    host.append_sweep_point(DcSweepPointRequest {
        value: state.current_value,
        unit: &state.sweep_unit,
        create_series: !state.series_initialized,
    });
    state.series_initialized = true;
    state.current_value += state.step;
    state.remaining_points -= 1;
    state.series_point_count = state.series_point_count.saturating_add(1);
    host.set_series_point_count(state.series_point_count);
    host.apply_next_fixed_source(state.current_value);
    host.apply_next_sweep_source(state.interval_per_point);
    host.register_generator_callback(DC_ACQUISITION_CALLBACK_MESSAGE);
    host.start_generator();
    DcSweepAdvanceOutcome::Advanced {
        remaining_points: state.remaining_points,
    }
}

/// Implements Ghidra function `FUN_01b674b0` at `0x01B674B0`.
///
/// Detaches the generator callback and stops an available running generator.
/// It then clears active state, selects Stop, stops the measurement controller,
/// refreshes status, sets the cooperative abort flag, retains a fallback result
/// when needed, and re-enables Data Load and Data Save.
pub fn stop_dc_parameter_acquisition(
    state: &mut DcAcquisitionStopState,
    host: &mut impl DcAcquisitionStopHost,
) -> DcAcquisitionStopOutcome {
    host.detach_generator_callback();
    let generator_stopped =
        state.acquisition == AcquisitionState::Active && host.function_generator_available();
    if generator_stopped {
        host.stop_generator();
    }

    state.acquisition = AcquisitionState::Inactive;
    state.stop_button_down = true;
    host.stop_measurement_controller();
    host.refresh_recording_mode_status();
    state.aborted = true;

    let fallback_retained =
        !state.form_is_closing && state.current_result.is_none() && state.fallback_result.is_some();
    if fallback_retained {
        state.current_result = state.fallback_result;
    }

    state.data_controls.load_enabled = true;
    state.data_controls.save_enabled = true;
    host.set_data_controls_enabled(true);
    DcAcquisitionStopOutcome {
        generator_stopped,
        fallback_retained,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelContinuationRequest {
    pub channel: ChannelId,
    pub initial: bool,
    pub result_flag: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelDispatchOutcome {
    NoSelection,
    Disabled,
    Dispatched,
}

pub trait DcMeasurementChannelHost {
    fn continue_channel(&mut self, request: ChannelContinuationRequest);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SweepAxisRangeMode {
    PositionForward,
    CenteredOnOffset,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SweepAxisInput {
    pub mode: SweepAxisRangeMode,
    pub scale_per_division: f64,
    pub vertical_offset: f64,
    pub position_text: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SweepAxisBounds {
    pub lower: f64,
    pub upper: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcHorizontalPositionState {
    pub mode: SweepAxisRangeMode,
    pub scale_per_division: f64,
    pub position: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcXSensitivityState {
    pub mode: SweepAxisRangeMode,
    pub index: u8,
    pub scale_per_division: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcRecordingIntervalState {
    pub index: u8,
    pub count: u8,
    pub value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizedRecordingInterval {
    pub index: u8,
    pub value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcRecordingIntervalChangeOutcome {
    AtMinimum,
    AtMaximum,
    Updated,
}

pub trait DcRecordingIntervalHost {
    fn normalize_recording_interval(
        &mut self,
        requested_index: u8,
        current_value: f64,
        from_spin_button: bool,
    ) -> NormalizedRecordingInterval;
    fn set_recording_interval(&mut self, value: f64);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcRecordingIntervalKeyOutcome {
    IgnoredKey,
    Applied,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcXSensitivityChangeOutcome {
    NoSource,
    AtMinimum,
    AtMaximum,
    Updated,
}

pub trait DcXSensitivityHost {
    fn normalize_x_source_sensitivity(&mut self, index: u8) -> NormalizedSensitivity;
    fn set_x_sensitivity(&mut self, value: f64);
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HorizontalPositionKeyOutcome {
    IgnoredKey,
    Applied(SweepAxisBounds),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DcXSensitivityCommitOutcome {
    NoSelection,
    Committed(SweepAxisBounds),
}

pub trait DcSweepAxisHost {
    fn set_sweep_bound(&mut self, index: usize, value: f64);
    fn redraw(&mut self, update: bool);
}

pub trait DcHorizontalPositionEditorHost {
    fn set_horizontal_position(&mut self, value: f64);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DcCurveHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcCurveExportState {
    pub acquisition: AcquisitionState,
    pub sweep_mode: SweepAxisRangeMode,
    pub completed_curve: Option<DcCurveHandle>,
}

pub trait DcCurveExportHost {
    fn register_curve(&mut self, mode: u8, curve: DcCurveHandle);
}

pub trait DcDataSaveHost: DcCurveExportHost {
    fn install_current_analysis_curve(&mut self, curve: DcCurveHandle);
    fn clear_previous_nested_curve(&mut self);
    fn create_memory_support_writer(&mut self, slot: DcSupportWriterSlot);
}

pub trait DcAnalyzerShowHost {
    fn prepare_form_show(&mut self);
    fn restore_saved_configuration(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcAnalyzerModelKind {
    DeviceBacked,
    Alternate,
    Unsupported(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcAnalyzerCreationConfig {
    pub model_kind: DcAnalyzerModelKind,
    pub y_channel_count: usize,
    pub x_source_count: usize,
    pub measurement_count: usize,
    pub alternate_generator_was_running: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DcAnalyzerSetupPhase {
    #[default]
    NotStarted,
    CommonInitialized,
    ControllerInitialized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcAnalyzerCreationState {
    pub setup_phase: DcAnalyzerSetupPhase,
    pub timer_interval_ms: u32,
    pub analysis_mode_code: u8,
    pub message_mode_code: u8,
    pub y_channel_count: usize,
    pub x_source_count: usize,
    pub measurement_count: usize,
    pub selected_y_channel: Option<usize>,
    pub selected_x_source: Option<usize>,
    pub selected_measurement: Option<usize>,
    pub acquisition: AcquisitionState,
    pub stop_button_down: bool,
    pub alternate_generator_restored: bool,
}

impl Default for DcAnalyzerCreationState {
    fn default() -> Self {
        Self {
            setup_phase: DcAnalyzerSetupPhase::NotStarted,
            timer_interval_ms: 0,
            analysis_mode_code: 0,
            message_mode_code: 0,
            y_channel_count: 0,
            x_source_count: 0,
            measurement_count: 0,
            selected_y_channel: None,
            selected_x_source: None,
            selected_measurement: None,
            acquisition: AcquisitionState::Inactive,
            stop_button_down: false,
            alternate_generator_restored: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcAnalyzerCreationOutcome {
    Initialized(DcAnalyzerCreationState),
    UnsupportedModel(DcAnalyzerCreationState),
}

pub trait DcAnalyzerCreationHost {
    fn select_bitmap_resource(&mut self, resource: &'static str);
    fn initialize_shared_form(&mut self);
    fn initialize_measurement_controller(&mut self, model_kind: DcAnalyzerModelKind);
    fn refresh_sweep_unit_caption(&mut self);
    fn select_start_sweep_endpoint(&mut self);
    fn prepare_initial_plot(&mut self);
    fn restore_alternate_generator_timing(&mut self);
}

pub trait DcAnalyzerCloseHost {
    type GeneratorSweepState;

    fn save_configuration(&mut self);
    fn capture_generator_sweep_state(&mut self) -> Option<Self::GeneratorSweepState>;
    fn restore_generator_sweep_state(&mut self, state: &Self::GeneratorSweepState);
    fn close_generator_window(&mut self);
    fn complete_form_close(&mut self);
}

pub trait DcAnalyzerDestroyHost {
    fn complete_form_destroy(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcSweepSourceControllerRequest {
    pub output_id: u16,
    pub linear_sweep: bool,
    pub instrument_type: u8,
    pub analyzer_top: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcSweepSourceControllerOutcome {
    GeneratorUnavailable,
    Ready {
        source_prepared: bool,
        window_shown: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcSweepSourceControllerError {
    MissingSelectedSource,
}

pub trait DcSweepSourceControllerHost {
    fn ensure_function_generator(&mut self) -> bool;
    fn select_generator_output(&mut self, output_id: u16);
    fn generator_sweep_running(&mut self) -> bool;
    fn prepare_selected_output_as_dc(&mut self, linear_sweep: bool);
    fn generator_window_visible(&mut self) -> bool;
    fn show_generator_window(&mut self);
    fn set_generator_window_top(&mut self, top: i32);
    fn focus_generator_window(&mut self);
    fn select_generator_for_instrument_type(&mut self, instrument_type: u8);
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcChannelSelectionState {
    pub selected_channel: Option<usize>,
    pub displayed_unit_per_division: f64,
    pub displayed_position: f64,
    pub on_button_down: bool,
}

pub trait DcChannelSelectionHost {
    fn select_controller_channel(&mut self, index: usize);
    fn set_controller_sensitivity(&mut self, index: u8);
    fn synchronize_channel_toggle(&mut self, index: usize, enabled: bool);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelToggleOutcome {
    NoSelection,
    Synchronized,
    Attached,
    Detached { graph_changed: bool },
}

pub trait DcChannelToggleHost {
    fn synchronize_controller(&mut self, index: usize, enabled: bool);
    fn attach_channel(&mut self, channel: &mut DcAnalyzerChannel);
    fn detach_channel(&mut self, channel: &mut DcAnalyzerChannel) -> bool;
    fn redraw_after_detach(&mut self, graph_changed: bool);
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizedSensitivity {
    pub index: u8,
    pub value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcCurveRange {
    pub horizontal_minimum: f64,
    pub horizontal_maximum: f64,
    pub vertical_minimum: f64,
    pub vertical_maximum: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcAutoRangeCurve {
    pub has_data: bool,
    pub has_provider: bool,
    pub sensitivity_index: u8,
    pub sensitivity: f64,
    pub vertical_position: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcAutoRangeState {
    pub volts_per_division_mode: bool,
    pub selected_curve: Option<usize>,
    pub horizontal_sensitivity_index: u8,
    pub horizontal_sensitivity: f64,
    pub horizontal_position: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcAutoRangeAxis {
    Vertical(usize),
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcAutoRangeOutcome {
    pub ranged_curve_count: usize,
    pub horizontal_range_updated: bool,
}

pub trait DcAutoRangeHost {
    fn read_curve_range(
        &mut self,
        curve_index: usize,
        volts_per_division_mode: bool,
    ) -> DcCurveRange;
    fn normalize_auto_sensitivity(
        &mut self,
        axis: DcAutoRangeAxis,
        candidate: f64,
    ) -> NormalizedSensitivity;
    fn set_selected_y_controls(&mut self, sensitivity: f64, position: f64);
    fn set_horizontal_controls(&mut self, sensitivity: f64, position: f64);
    fn apply_plot_range(&mut self, update: bool);
    fn restore_display_selector(&mut self);
    fn refresh_curves(&mut self, update_data: bool, redraw: bool);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensitivityChangeOutcome {
    NoSelection,
    AtMinimum,
    AtMaximum,
    Updated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerticalPositionChangeOutcome {
    NoSelection,
    Updated,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ApplyVerticalPositionRequest {
    pub channel: ChannelId,
    pub source: TraceSourceId,
    pub position: f64,
    pub flags: TraceAttachFlags,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerticalPositionCommitOutcome {
    NoSelection,
    Committed { source_count: usize },
}

pub trait DcVerticalPositionCommitHost {
    fn apply_vertical_position(&mut self, request: ApplyVerticalPositionRequest);
    fn redraw(&mut self, update: bool);
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ApplySensitivityBoundsRequest {
    pub channel: ChannelId,
    pub source: TraceSourceId,
    pub lower: f64,
    pub upper: f64,
    pub flags: TraceAttachFlags,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensitivityCommitOutcome {
    NoSelection,
    Committed { source_count: usize },
}

pub trait DcSensitivityCommitHost {
    fn apply_sensitivity_bounds(&mut self, request: ApplySensitivityBoundsRequest);
    fn reset_axis_transform(&mut self);
    fn redraw(&mut self, update: bool);
}

pub trait DcSensitivityHost {
    fn select_controller_channel(&mut self, channel_index: usize);
    fn normalize_controller_sensitivity(
        &mut self,
        channel_index: usize,
        sensitivity_index: u8,
    ) -> NormalizedSensitivity;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SweepEndpointSelectionOutcome {
    Primary(f64),
    Secondary(f64),
    UnsupportedUnit,
}

pub trait SweepAmplitudeEditorHost {
    fn set_sweep_amplitude_enabled(&mut self, enabled: bool);
    fn set_sweep_amplitude(&mut self, value: f64);
}

pub trait SweepAmplitudeUnitHost {
    fn set_sweep_amplitude_unit(&mut self, unit: &'static str);
}

/// Implements Ghidra function `FUN_01b64cd0` at `0x01B64CD0`.
///
/// Marks the channel's primary data source active and attaches either that
/// source or the selected subtrace to the analyzer plot. The vertical range is
/// five divisions below and above zero. Channel position and the form's
/// vertical offset remain separate inputs to the plot adapter. A missing
/// primary source is a no-op. Invalid subtrace state is also rejected safely.
pub fn attach_y_channel_trace(
    channel: &mut DcAnalyzerChannel,
    form_vertical_position: f64,
    flags: TraceAttachFlags,
    caller_context: u64,
    host: &mut impl DcAnalyzerPlotHost,
) -> AttachYChannelOutcome {
    let Some(primary_source) = channel.primary_source.as_mut() else {
        return AttachYChannelOutcome::MissingPrimarySource;
    };
    primary_source.active = true;

    let source = if channel.subtraces.is_empty() {
        primary_source.id
    } else {
        let Some(source) = channel.subtraces.get(channel.selected_subtrace).copied() else {
            return AttachYChannelOutcome::MissingSelectedSubtrace;
        };
        source
    };
    let half_span = channel.unit_per_division * 5.0;
    let attachment = host.attach_y_trace(AttachYTraceRequest {
        channel: channel.id,
        source,
        attributes: channel.attributes,
        color: channel.color,
        minimum: -half_span,
        maximum: half_span,
        channel_position: channel.position,
        form_vertical_position,
        flags,
        caller_context,
    });
    channel.attachment = Some(attachment);
    if channel.subtraces.is_empty() {
        channel.secondary_source = None;
    }
    AttachYChannelOutcome::Attached(attachment)
}

/// Implements Ghidra function `FUN_01b67890` at `0x01B67890`.
///
/// Builds the Iced screen-paint sequence: clear the complete client rectangle
/// to white, paint the DC plot and readouts, and invalidate the front overlay
/// when it is visible. Saturating bounds keep an empty surface valid.
#[must_use]
pub const fn plan_dc_screen_paint(
    width: u32,
    height: u32,
    front_overlay_visible: bool,
) -> DcScreenPaintPlan {
    DcScreenPaintPlan {
        right: width.saturating_sub(1),
        bottom: height.saturating_sub(1),
        background_rgb: 0xFF_FF_FF,
        paint_plot: true,
        paint_readouts: true,
        invalidate_front_overlay: front_overlay_visible,
    }
}

/// Implements Ghidra function `FUN_01b69070` at `0x01B69070`.
///
/// Calculates the DC Parameter Analyzer layout after the shared Iced resize.
/// It scales the recovered text metric and selects the plot top from the header
/// controls. A missing plot retains no top assignment.
#[must_use]
pub fn resize_dc_parameter_analyzer(input: DcResizeInput) -> DcResizeLayout {
    let plot_top = match input.header_height {
        None => 24,
        Some(height) if input.compact_layout => height,
        Some(height) => round_layout_ratio(height, 24, 10).saturating_add(round_layout_ratio(
            input.reference_height,
            3,
            10,
        )),
    };
    DcResizeLayout {
        scaled_text_metric: round_layout_ratio(input.ui_scale_percent, 4, 100),
        plot_top: input.plot_available.then_some(plot_top),
    }
}

/// Implements Ghidra function `FUN_01b69080` at `0x01B69080`.
///
/// Applies the shared measurement-window hide behavior to the Iced-facing DC
/// Parameter Analyzer state. Measurement data and owned resources remain
/// available for the next show event.
pub const fn hide_dc_parameter_analyzer(visible: &mut bool) {
    *visible = false;
}

/// Implements Ghidra function `FUN_01b69090` at `0x01B69090`.
///
/// Adapts the DC Parameter Analyzer `OnCanResize` event to the shared
/// measurement-window resize coordinator.
#[must_use]
pub fn can_resize_dc_parameter_analyzer(
    policy: ResizePolicy,
    request: ResizeRequest,
    work_area_height: i32,
) -> ResizeDecision {
    constrain_measurement_window_resize(policy, request, work_area_height)
}

/// Implements Ghidra function `FUN_01b690b0` at `0x01B690B0`.
///
/// Adapts the DC Parameter Analyzer surface double-click event to the shared
/// measurement-surface editor routing.
#[must_use]
pub const fn double_click_dc_parameter_surface(
    input: ScreenDoubleClickInput,
) -> ScreenDoubleClickAction {
    route_measurement_surface_double_click(input)
}

/// Implements Ghidra function `FUN_01b690c0` at `0x01B690C0`.
///
/// Forwards the DC Parameter Analyzer mouse-down event to the shared
/// measurement-surface interaction coordinator. The coordinator owns hit
/// testing, selection, drag setup, drawing modes, and no-op decisions.
pub fn press_dc_parameter_surface(
    input: ScreenMouseDownInput,
    host: &mut impl RecorderScreenInteractionHost,
) {
    host.mouse_down(input);
}

/// Implements Ghidra function `FUN_01b690f0` at `0x01B690F0`.
///
/// Forwards the DC Parameter Analyzer mouse-move event to the shared
/// measurement-surface interaction coordinator. The coordinator owns cursor
/// feedback, previews, geometry updates, and no-op decisions for its mode.
pub fn move_over_dc_parameter_surface(
    input: ScreenMouseMoveInput,
    host: &mut impl RecorderScreenInteractionHost,
) {
    host.mouse_move(input);
}

/// Implements Ghidra function `FUN_01b69120` at `0x01B69120`.
///
/// Forwards the DC Parameter Analyzer mouse-up event to the shared
/// measurement-surface interaction coordinator. The coordinator finalizes the
/// active edit or keeps the event as a mode-specific no-op.
pub fn release_dc_parameter_surface(host: &mut impl RecorderScreenInteractionHost) {
    host.mouse_up();
}

/// Implements Ghidra function `FUN_01b69150` at `0x01B69150`.
///
/// Applies a selected DC recording mode and rebuilds all dependent analyzer
/// state. An auxiliary measurement window is closed before the rebuild and is
/// restored only when it was visible and can be created again. An empty Iced
/// combo selection has no effect.
pub fn change_dc_recording_mode(
    selection: Option<MeasurementRecordingMode>,
    host: &mut impl DcRecordingModeChangeHost,
) -> DcRecordingModeChangeOutcome {
    let Some(mode) = selection else {
        return DcRecordingModeChangeOutcome::NoSelection;
    };
    let restore_auxiliary_window = host.close_auxiliary_measurement_window();
    host.set_recording_mode(mode);
    host.synchronize_measurement_sources();
    host.refresh_x_source();
    host.refresh_y_channel();
    host.apply_sweep_bounds();
    host.clear_channel_overlays();
    host.synchronize_plot_source();
    host.apply_plot_layout();
    host.reset_cursor_readouts();

    let auxiliary_window_restored =
        if restore_auxiliary_window && host.ensure_auxiliary_measurement_window() {
            host.show_auxiliary_measurement_window();
            host.position_auxiliary_measurement_window();
            true
        } else {
            false
        };
    host.refresh_recording_mode_status(mode);
    DcRecordingModeChangeOutcome::Applied {
        mode,
        auxiliary_window_restored,
    }
}

/// Implements Ghidra function `FUN_01b692b0` at `0x01B692B0`.
///
/// Moves the DC recording interval to the next controller entry. The
/// controller can normalize both the requested index and interval value before
/// the Iced editor is refreshed. The final entry has no effect.
pub fn increase_dc_recording_interval(
    state: &mut DcRecordingIntervalState,
    host: &mut impl DcRecordingIntervalHost,
) -> DcRecordingIntervalChangeOutcome {
    let maximum_index = state.count.saturating_sub(1);
    if state.index >= maximum_index {
        return DcRecordingIntervalChangeOutcome::AtMaximum;
    }
    state.index += 1;
    let normalized = host.normalize_recording_interval(state.index, state.value, true);
    state.index = normalized.index;
    state.value = normalized.value;
    host.set_recording_interval(state.value);
    DcRecordingIntervalChangeOutcome::Updated
}

/// Implements Ghidra function `FUN_01b69340` at `0x01B69340`.
///
/// Moves the DC recording interval to the preceding controller entry. The
/// controller can normalize both the requested index and interval value before
/// the Iced editor is refreshed. Index zero has no effect.
pub fn decrease_dc_recording_interval(
    state: &mut DcRecordingIntervalState,
    host: &mut impl DcRecordingIntervalHost,
) -> DcRecordingIntervalChangeOutcome {
    let Some(previous_index) = state.index.checked_sub(1) else {
        return DcRecordingIntervalChangeOutcome::AtMinimum;
    };
    state.index = previous_index;
    let normalized = host.normalize_recording_interval(state.index, state.value, true);
    state.index = normalized.index;
    state.value = normalized.value;
    host.set_recording_interval(state.value);
    DcRecordingIntervalChangeOutcome::Updated
}

/// Implements Ghidra function `FUN_01b693c0` at `0x01B693C0`.
///
/// Consumes Enter from the Iced recording-interval editor, parses its
/// engineering value, lets the controller normalize the value and current
/// index, and displays the accepted interval. Other keys have no effect.
///
/// # Errors
///
/// Returns an error when Enter receives invalid engineering-number text.
pub fn apply_dc_recording_interval_key(
    key: char,
    text: &str,
    state: &mut DcRecordingIntervalState,
    host: &mut impl DcRecordingIntervalHost,
) -> Result<DcRecordingIntervalKeyOutcome, ParseEngineeringNumberError> {
    if key != '\r' {
        return Ok(DcRecordingIntervalKeyOutcome::IgnoredKey);
    }
    let entered_value = parse_engineering_number(text)?;
    let normalized = host.normalize_recording_interval(state.index, entered_value, false);
    state.index = normalized.index;
    state.value = normalized.value;
    host.set_recording_interval(state.value);
    Ok(DcRecordingIntervalKeyOutcome::Applied)
}

/// Implements Ghidra function `FUN_01b69430` at `0x01B69430`.
///
/// Commits the DC recording-interval editor on focus exit through the same
/// Enter path. Parsing, controller normalization, state updates, display, and
/// error behavior remain identical for both Iced events.
///
/// # Errors
///
/// Returns an error when the editor contains invalid engineering-number text.
pub fn apply_dc_recording_interval_exit(
    text: &str,
    state: &mut DcRecordingIntervalState,
    host: &mut impl DcRecordingIntervalHost,
) -> Result<DcRecordingIntervalKeyOutcome, ParseEngineeringNumberError> {
    apply_dc_recording_interval_key('\r', text, state, host)
}

/// Implements Ghidra function `FUN_01b69460` at `0x01B69460`.
///
/// Restores the recording-interval editor after input validation fails. The
/// controller resolves the accepted value for the current index in direct-edit
/// mode, and the Iced editor displays that value.
pub fn restore_dc_recording_interval_after_error(
    state: &mut DcRecordingIntervalState,
    host: &mut impl DcRecordingIntervalHost,
) {
    let normalized = host.normalize_recording_interval(state.index, state.value, false);
    state.index = normalized.index;
    state.value = normalized.value;
    host.set_recording_interval(state.value);
}

/// Implements Ghidra function `FUN_01b69790` at `0x01B69790`.
///
/// Opens the shared modeless Function Generator on the DC analyzer's selected
/// sweep output. An idle generator is prepared as a DC source with zero offset
/// while its other waveform and sweep values remain owned by the host. A
/// running sweep is not changed. A hidden generator is shown 80 pixels above
/// the analyzer, and the selected output is applied again after setup.
///
/// # Errors
///
/// Returns an error when the Iced source selection has no descriptor.
pub fn open_dc_sweep_source_controller(
    request: Option<DcSweepSourceControllerRequest>,
    host: &mut impl DcSweepSourceControllerHost,
) -> Result<DcSweepSourceControllerOutcome, DcSweepSourceControllerError> {
    let request = request.ok_or(DcSweepSourceControllerError::MissingSelectedSource)?;
    if !host.ensure_function_generator() {
        return Ok(DcSweepSourceControllerOutcome::GeneratorUnavailable);
    }

    host.select_generator_output(request.output_id);
    let source_prepared = !host.generator_sweep_running();
    if source_prepared {
        host.prepare_selected_output_as_dc(request.linear_sweep);
    }

    let window_shown = !host.generator_window_visible();
    if window_shown {
        host.show_generator_window();
        host.set_generator_window_top(request.analyzer_top.saturating_sub(80));
        host.focus_generator_window();
    }

    host.select_generator_for_instrument_type(request.instrument_type);
    host.select_generator_output(request.output_id);
    Ok(DcSweepSourceControllerOutcome::Ready {
        source_prepared,
        window_shown,
    })
}

/// Implements Ghidra function `FUN_01b699a0` at `0x01B699A0`.
///
/// Stores the selected X-channel mode on the active sweep-source descriptor.
/// Constant mode disables the horizontal-position editor and spin control;
/// linear and logarithmic sweep modes enable both controls.
pub fn change_dc_x_channel_mode(
    selection: Option<DcXChannelMode>,
    source: Option<&mut DcXSource>,
    state: &mut DcXChannelModeState,
) -> DcXChannelModeChangeOutcome {
    let Some(mode) = selection else {
        return DcXChannelModeChangeOutcome::NoSelection;
    };
    let Some(source) = source else {
        return DcXChannelModeChangeOutcome::MissingSource;
    };
    source.measurement_mode = mode.index();
    state.mode = mode;
    state.horizontal_position_controls_enabled = mode != DcXChannelMode::Constant;
    DcXChannelModeChangeOutcome::Updated(mode)
}

/// Implements Ghidra function `FUN_01b64fa0` at `0x01B64FA0`.
///
/// Consumes one ready DC measurement result while acquisition is active. The
/// engine receives the configured recording mode and one-shot reset flag. The
/// function refreshes source state and publishes source and channel names and
/// values as status text. It clears busy and reset state before it either
/// stops acquisition or sends the result to enabled-channel processing.
pub fn process_measurement_result(
    state: &mut DcMeasurementUpdateState,
    host: &mut impl DcMeasurementUpdateHost,
) -> DcMeasurementUpdateOutcome {
    if state.acquisition == AcquisitionState::Inactive {
        return DcMeasurementUpdateOutcome::Inactive;
    }
    if state.engine == MeasurementEngineState::NotReady {
        return DcMeasurementUpdateOutcome::EngineNotReady;
    }

    state.update_phase = MeasurementUpdatePhase::Busy;
    let result = host.read_result(DcMeasurementRequest {
        descriptors: &state.descriptors,
        recording_mode: state.recording_mode,
        reset: state.reset_pending,
    });
    host.refresh_source_state();
    let status = format!(
        "{}: {}; {}: {}",
        result.source.name, result.source.value, result.channel.name, result.channel.value
    );
    host.show_status(&status);
    state.last_status = Some(status);
    state.update_phase = MeasurementUpdatePhase::Idle;
    state.reset_pending = false;

    if result.continue_acquisition {
        host.process_enabled_channels(&result);
        DcMeasurementUpdateOutcome::Processed
    } else {
        state.stop_button_down = true;
        state.acquisition = AcquisitionState::Inactive;
        host.stop_acquisition();
        DcMeasurementUpdateOutcome::Stopped
    }
}

/// Implements Ghidra function `FUN_01b65390` at `0x01B65390`.
///
/// Accepts Function Generator callbacks only for the expected DC engine while
/// acquisition is active. It handles immediate notifications, clears consumed
/// serialized payload state, rejects stale tokens, and reposts an accepted
/// callback until the engine is ready. A ready callback uses the shared DC
/// measurement-result processor.
pub fn receive_generator_callback(
    state: &mut DcMeasurementUpdateState,
    mut notification: GeneratorNotification,
    host: &mut impl DcAcquisitionCallbackHost,
) -> AcquisitionCallbackOutcome {
    if state.engine_kind != DcMeasurementEngineKind::ExpectedDc
        || state.engine != MeasurementEngineState::Ready
        || host.message_is_blocked(notification)
    {
        return AcquisitionCallbackOutcome::Ignored;
    }

    if notification.payload.is_some() {
        if !notification.serialized {
            host.handle_immediate_notification();
            return AcquisitionCallbackOutcome::HandledImmediately;
        }
        notification.payload = None;
        notification.serialized = false;
    }

    if notification.token != state.callback_token {
        return AcquisitionCallbackOutcome::TokenRejected;
    }
    if !state.callback_ready {
        host.repost_notification(notification);
        return AcquisitionCallbackOutcome::Reposted;
    }

    AcquisitionCallbackOutcome::Result(process_measurement_result(state, host))
}

/// Implements Ghidra function `FUN_01b65490` at `0x01B65490`.
///
/// Dispatches a DC measurement result only to the currently selected enabled
/// channel. A missing selection, an out-of-range selection, and a disabled
/// channel do not call the continuation host.
pub fn dispatch_selected_enabled_channel(
    channels: &[DcAnalyzerChannel],
    selected_channel: Option<usize>,
    result_flag: bool,
    host: &mut impl DcMeasurementChannelHost,
) -> ChannelDispatchOutcome {
    let Some(channel) = selected_channel.and_then(|index| channels.get(index)) else {
        return ChannelDispatchOutcome::NoSelection;
    };
    if !channel.enabled {
        return ChannelDispatchOutcome::Disabled;
    }
    host.continue_channel(ChannelContinuationRequest {
        channel: channel.id,
        initial: true,
        result_flag,
    });
    ChannelDispatchOutcome::Dispatched
}

/// Implements Ghidra function `FUN_01b655a0` at `0x01B655A0`.
///
/// Applies both DC sweep-axis bounds, then requests a redraw with the caller's
/// update flag. Position-forward mode starts at the parsed position and spans
/// ten divisions. Centered mode spans five divisions on each side and removes
/// the current vertical offset.
///
/// # Errors
///
/// Returns an error when position-forward mode receives invalid engineering
/// text. No graph state is changed on this path.
pub fn apply_sweep_axis_bounds(
    input: &SweepAxisInput,
    update: bool,
    host: &mut impl DcSweepAxisHost,
) -> Result<SweepAxisBounds, ParseEngineeringNumberError> {
    let bounds = match input.mode {
        SweepAxisRangeMode::PositionForward => {
            let lower = parse_engineering_number(&input.position_text)?;
            SweepAxisBounds {
                lower,
                upper: input.scale_per_division.mul_add(10.0, lower),
            }
        }
        SweepAxisRangeMode::CenteredOnOffset => SweepAxisBounds {
            lower: input
                .scale_per_division
                .mul_add(-5.0, -input.vertical_offset),
            upper: input
                .scale_per_division
                .mul_add(5.0, -input.vertical_offset),
        },
    };
    host.set_sweep_bound(0, bounds.lower);
    host.set_sweep_bound(1, bounds.upper);
    host.redraw(update);
    Ok(bounds)
}

/// Implements Ghidra function `FUN_01b68d90` at `0x01B68D90`.
///
/// Commits the DC horizontal position after an Iced spin operation ends. It
/// applies both sweep-axis bounds with the full update path, then requests the
/// recovered non-updating curve refresh. An invalid position-forward value
/// stops before either refresh.
///
/// # Errors
///
/// Returns an error when position-forward mode has invalid engineering text.
pub fn commit_horizontal_position_spin(
    input: &SweepAxisInput,
    host: &mut impl DcSweepAxisHost,
) -> Result<SweepAxisBounds, ParseEngineeringNumberError> {
    let bounds = apply_sweep_axis_bounds(input, true, host)?;
    host.redraw(false);
    Ok(bounds)
}

/// Implements Ghidra function `FUN_01b68e40` at `0x01B68E40`.
///
/// Commits the displayed X sensitivity to the selected source, then applies
/// the current sweep bounds through the same full-update and final-refresh path
/// as the horizontal-position spin End event. A missing selection has no
/// effect. Invalid position-forward text can fail after the source scale is
/// stored, matching the recovered non-transactional order.
///
/// # Errors
///
/// Returns an error when position-forward mode has invalid engineering text.
pub fn commit_x_sensitivity_spin(
    sources: &mut [DcXSource],
    selected_source: Option<usize>,
    input: &SweepAxisInput,
    host: &mut impl DcSweepAxisHost,
) -> Result<DcXSensitivityCommitOutcome, ParseEngineeringNumberError> {
    let Some(source) = selected_source.and_then(|index| sources.get_mut(index)) else {
        return Ok(DcXSensitivityCommitOutcome::NoSelection);
    };
    source.sensitivity = input.scale_per_division;
    let bounds = commit_horizontal_position_spin(input, host)?;
    Ok(DcXSensitivityCommitOutcome::Committed(bounds))
}

/// Implements Ghidra function `FUN_01b68dc0` at `0x01B68DC0`.
///
/// Moves the DC horizontal position down by one quarter of the active scale,
/// snaps and rounds it through the shared position rule, and mirrors the value
/// to the Iced editor. Plot bounds remain unchanged until the spin End event.
pub fn decrease_horizontal_position(
    state: &mut DcHorizontalPositionState,
    host: &mut impl DcHorizontalPositionEditorHost,
) -> f64 {
    adjust_horizontal_position(state, -1.0, host)
}

/// Implements Ghidra function `FUN_01b68e00` at `0x01B68E00`.
///
/// Moves the DC horizontal position up by one quarter of the active scale,
/// snaps and rounds it through the shared position rule, and mirrors the value
/// to the Iced editor. Plot bounds remain unchanged until the spin End event.
pub fn increase_horizontal_position(
    state: &mut DcHorizontalPositionState,
    host: &mut impl DcHorizontalPositionEditorHost,
) -> f64 {
    adjust_horizontal_position(state, 1.0, host)
}

fn adjust_horizontal_position(
    state: &mut DcHorizontalPositionState,
    direction: f64,
    host: &mut impl DcHorizontalPositionEditorHost,
) -> f64 {
    let step = state.scale_per_division / 4.0;
    state.position = snap_y_position(direction.mul_add(step, state.position), step);
    host.set_horizontal_position(state.position);
    state.position
}

/// Implements Ghidra function `FUN_01b68ec0` at `0x01B68EC0`.
///
/// Advances the Iced X-sensitivity control by one supported entry. Time mode
/// uses the recovered 30-entry logarithmic table. Centered volts mode uses the
/// selected source's controller table. The final entry, or a missing source in
/// volts mode, is a no-op. Plot bounds remain unchanged until the End event.
pub fn increase_x_sensitivity(
    state: &mut DcXSensitivityState,
    selected_source_sensitivity_count: Option<u8>,
    host: &mut impl DcXSensitivityHost,
) -> DcXSensitivityChangeOutcome {
    let next_index = match state.mode {
        SweepAxisRangeMode::PositionForward => {
            if state.index >= 29 {
                return DcXSensitivityChangeOutcome::AtMaximum;
            }
            state.index + 1
        }
        SweepAxisRangeMode::CenteredOnOffset => {
            let Some(count) = selected_source_sensitivity_count else {
                return DcXSensitivityChangeOutcome::NoSource;
            };
            if state.index.checked_add(1).is_none_or(|next| next >= count) {
                return DcXSensitivityChangeOutcome::AtMaximum;
            }
            state.index + 1
        }
    };
    state.index = next_index;
    state.scale_per_division = match state.mode {
        SweepAxisRangeMode::PositionForward => logarithmic_sensitivity(state.index, 30, 0.1),
        SweepAxisRangeMode::CenteredOnOffset => {
            let normalized = host.normalize_x_source_sensitivity(state.index);
            state.index = normalized.index;
            normalized.value
        }
    };
    host.set_x_sensitivity(state.scale_per_division);
    DcXSensitivityChangeOutcome::Updated
}

/// Implements Ghidra function `FUN_01b68fb0` at `0x01B68FB0`.
///
/// Moves the Iced X-sensitivity control to the preceding supported entry. Time
/// mode uses the recovered fixed logarithmic table. Centered volts mode uses
/// the selected source controller. Index zero, or a missing volts-mode source,
/// is a no-op. Plot bounds remain unchanged until the End event.
pub fn decrease_x_sensitivity(
    state: &mut DcXSensitivityState,
    selected_source_available: bool,
    host: &mut impl DcXSensitivityHost,
) -> DcXSensitivityChangeOutcome {
    if state.index == 0 {
        return DcXSensitivityChangeOutcome::AtMinimum;
    }
    if state.mode == SweepAxisRangeMode::CenteredOnOffset && !selected_source_available {
        return DcXSensitivityChangeOutcome::NoSource;
    }
    state.index -= 1;
    state.scale_per_division = match state.mode {
        SweepAxisRangeMode::PositionForward => logarithmic_sensitivity(state.index, 30, 0.1),
        SweepAxisRangeMode::CenteredOnOffset => {
            let normalized = host.normalize_x_source_sensitivity(state.index);
            state.index = normalized.index;
            normalized.value
        }
    };
    host.set_x_sensitivity(state.scale_per_division);
    DcXSensitivityChangeOutcome::Updated
}

/// Implements Ghidra function `FUN_01b684b0` at `0x01B684B0`.
///
/// Consumes Enter from the Iced horizontal-position editor. The accepted value
/// is snapped to one quarter of the current scale. Position-forward mode keeps
/// the raw editor value as its lower bound. Centered mode offsets both bounds
/// by the snapped value. Other keys and invalid text do not change state.
///
/// # Errors
///
/// Returns an error when Enter receives invalid engineering-number text.
pub fn apply_horizontal_position_key(
    key: char,
    text: &str,
    state: &mut DcHorizontalPositionState,
    host: &mut impl DcSweepAxisHost,
) -> Result<HorizontalPositionKeyOutcome, ParseEngineeringNumberError> {
    if key != '\r' {
        return Ok(HorizontalPositionKeyOutcome::IgnoredKey);
    }
    let entered_position = parse_engineering_number(text)?;
    state.position = snap_y_position(entered_position, state.scale_per_division / 4.0);
    let bounds = match state.mode {
        SweepAxisRangeMode::PositionForward => SweepAxisBounds {
            lower: entered_position,
            upper: state.scale_per_division.mul_add(10.0, entered_position),
        },
        SweepAxisRangeMode::CenteredOnOffset => SweepAxisBounds {
            lower: state.scale_per_division.mul_add(-5.0, -state.position),
            upper: state.scale_per_division.mul_add(5.0, -state.position),
        },
    };
    host.set_sweep_bound(0, bounds.lower);
    host.set_sweep_bound(1, bounds.upper);
    host.redraw(true);
    Ok(HorizontalPositionKeyOutcome::Applied(bounds))
}

/// Implements Ghidra function `FUN_01b68510` at `0x01B68510`.
///
/// Commits the horizontal-position editor on focus exit through the same Enter
/// path. This keeps parsing, snapping, bounds, redraw, and error behavior
/// identical for both Iced events.
///
/// # Errors
///
/// Returns an error when the editor contains invalid engineering-number text.
pub fn apply_horizontal_position_exit(
    text: &str,
    state: &mut DcHorizontalPositionState,
    host: &mut impl DcSweepAxisHost,
) -> Result<HorizontalPositionKeyOutcome, ParseEngineeringNumberError> {
    apply_horizontal_position_key('\r', text, state, host)
}

/// Implements Ghidra function `FUN_01b68540` at `0x01B68540`.
///
/// Restores the Iced horizontal-position editor from the last accepted model
/// value after numeric validation fails. Plot state remains unchanged.
pub fn restore_horizontal_position_after_error(
    state: &DcHorizontalPositionState,
    host: &mut impl DcHorizontalPositionEditorHost,
) {
    host.set_horizontal_position(state.position);
}

/// Implements Ghidra function `FUN_01b65780` at `0x01B65780`.
///
/// The DC Parameter Analyzer data-load virtual slot is intentionally disabled.
pub const fn load_data_provider() {}

/// Implements Ghidra function `FUN_01b65ca0` at `0x01B65CA0`.
///
/// Runs the shared form-show preparation before it restores the saved DC
/// Parameter Analyzer configuration. The host keeps native window handling and
/// configuration storage outside the Iced update logic.
pub fn show_dc_parameter_analyzer(host: &mut impl DcAnalyzerShowHost) {
    host.prepare_form_show();
    host.restore_saved_configuration();
}

/// Implements Ghidra function `FUN_01b67a10` at `0x01B67A10`.
///
/// Initializes the DC analyzer model and its Iced-facing selection state. It
/// selects the recovered bitmap role, prepares shared form state, creates one
/// of the two supported measurement controllers, supplies fallback selector
/// entries, initializes sweep controls, selects Stop, and prepares the plot.
/// An unsupported model stops after shared initialization. Alternate models
/// restore generator timing only when it was active before controller setup.
pub fn create_dc_parameter_analyzer(
    config: DcAnalyzerCreationConfig,
    host: &mut impl DcAnalyzerCreationHost,
) -> DcAnalyzerCreationOutcome {
    host.select_bitmap_resource("bmOsc");
    host.initialize_shared_form();
    let mut state = DcAnalyzerCreationState {
        setup_phase: DcAnalyzerSetupPhase::CommonInitialized,
        timer_interval_ms: 24,
        analysis_mode_code: 0x10,
        message_mode_code: 0x0f,
        ..DcAnalyzerCreationState::default()
    };
    if matches!(config.model_kind, DcAnalyzerModelKind::Unsupported(_)) {
        return DcAnalyzerCreationOutcome::UnsupportedModel(state);
    }

    host.initialize_measurement_controller(config.model_kind);
    state.setup_phase = DcAnalyzerSetupPhase::ControllerInitialized;
    state.y_channel_count = config.y_channel_count.max(1);
    state.x_source_count = config.x_source_count.max(1);
    state.measurement_count = config.measurement_count.max(1);
    state.selected_y_channel = Some(0);
    state.selected_x_source = Some(0);
    state.selected_measurement = Some(0);
    state.acquisition = AcquisitionState::Inactive;
    state.stop_button_down = true;

    host.refresh_sweep_unit_caption();
    host.select_start_sweep_endpoint();
    host.prepare_initial_plot();
    if config.model_kind == DcAnalyzerModelKind::Alternate && config.alternate_generator_was_running
    {
        host.restore_alternate_generator_timing();
        state.alternate_generator_restored = true;
    }
    DcAnalyzerCreationOutcome::Initialized(state)
}

/// Implements Ghidra function `FUN_01b65cc0` at `0x01B65CC0`.
///
/// Saves the DC analyzer configuration before closing. When an associated
/// generator window exists, the function round-trips its sweep state and asks
/// it to close. Shared form-close handling always runs last.
pub fn close_dc_parameter_analyzer(host: &mut impl DcAnalyzerCloseHost) {
    host.save_configuration();
    if let Some(sweep_state) = host.capture_generator_sweep_state() {
        host.restore_generator_sweep_state(&sweep_state);
        host.close_generator_window();
    }
    host.complete_form_close();
}

/// Implements Ghidra function `FUN_01b678a0` at `0x01B678A0`.
///
/// Releases the DC display helper first and its shared resource second. Rust
/// ownership supplies the recovered nil-safe destruction and reference-count
/// release behavior. Shared form destruction always runs last.
pub fn destroy_dc_parameter_analyzer<DisplayHelper, SharedResource>(
    display_helper: &mut Option<DisplayHelper>,
    shared_resource: &mut Option<SharedResource>,
    host: &mut impl DcAnalyzerDestroyHost,
) {
    drop(display_helper.take());
    drop(shared_resource.take());
    host.complete_form_destroy();
}

/// Implements Ghidra function `FUN_01b65790` at `0x01B65790`.
///
/// Transfers one completed DC curve only while acquisition is inactive. The
/// graph receives mode `0x0B` for position-forward range mode or `0x0F` for
/// centered range mode before Rust moves the curve out of form ownership.
/// Active acquisition and a missing curve are no-ops.
pub fn take_completed_curve_for_export(
    state: &mut DcCurveExportState,
    host: &mut impl DcCurveExportHost,
) -> Option<DcCurveHandle> {
    if state.acquisition == AcquisitionState::Active {
        return None;
    }
    let curve = state.completed_curve?;
    let mode = match state.sweep_mode {
        SweepAxisRangeMode::PositionForward => 0x0b,
        SweepAxisRangeMode::CenteredOnOffset => 0x0f,
    };
    host.register_curve(mode, curve);
    state.completed_curve.take()
}

/// Implements Ghidra function `FUN_01b68d70` at `0x01B68D70`.
///
/// Publishes the buffered completed DC measurement as the current in-memory
/// analysis curve. The shared transfer keeps its structured samples and axis
/// metadata, consumes the form-owned curve, clears the prior nested selection,
/// and creates two memory-backed support writers. Active acquisition and a
/// missing completed curve have no effect. This command performs no file I/O.
pub fn save_dc_measurement_data(
    state: &mut DcCurveExportState,
    host: &mut impl DcDataSaveHost,
) -> DcDataSaveOutcome {
    let Some(curve) = take_completed_curve_for_export(state, host) else {
        return DcDataSaveOutcome::NoCompletedCurve;
    };
    host.install_current_analysis_curve(curve);
    host.clear_previous_nested_curve();
    host.create_memory_support_writer(DcSupportWriterSlot::Primary);
    host.create_memory_support_writer(DcSupportWriterSlot::Secondary);
    DcDataSaveOutcome::Published(curve)
}

/// Implements Ghidra function `FUN_01b65820` at `0x01B65820`.
///
/// Applies an Iced Y-channel combo selection to the analyzer controller and
/// form state. The selected channel supplies its controller mode,
/// unit-per-division value, and vertical position. Selection also marks the
/// channel and On button active before the shared toggle synchronization runs.
/// A missing or out-of-range selection is a no-op.
pub fn select_y_channel(
    channels: &mut [DcAnalyzerChannel],
    state: &mut DcChannelSelectionState,
    selected_channel: Option<usize>,
    host: &mut impl DcChannelSelectionHost,
) -> bool {
    let Some(index) = selected_channel.filter(|index| *index < channels.len()) else {
        return false;
    };
    host.select_controller_channel(index);
    let channel = &mut channels[index];
    state.selected_channel = Some(index);
    host.set_controller_sensitivity(channel.sensitivity_index);
    state.displayed_unit_per_division = channel.unit_per_division;
    state.displayed_position = channel.position;
    channel.enabled = true;
    state.on_button_down = true;
    host.synchronize_channel_toggle(index, true);
    true
}

/// Implements Ghidra function `FUN_01b65a50` at `0x01B65A50`.
///
/// Moves the selected DC Y channel to the preceding sensitivity index. Source
/// types `0x64` through `0x66` use the shared logarithmic scale. Other source
/// types delegate index and value normalization to the analyzer controller.
/// Index zero and missing selection are no-ops.
pub fn decrease_y_sensitivity(
    channels: &mut [DcAnalyzerChannel],
    selection: &mut DcChannelSelectionState,
    host: &mut impl DcSensitivityHost,
) -> SensitivityChangeOutcome {
    let Some(channel_index) = selection
        .selected_channel
        .filter(|index| *index < channels.len())
    else {
        return SensitivityChangeOutcome::NoSelection;
    };
    let channel = &mut channels[channel_index];
    let Some(next_index) = channel.sensitivity_index.checked_sub(1) else {
        return SensitivityChangeOutcome::AtMinimum;
    };
    channel.sensitivity_index = next_index;
    host.select_controller_channel(channel_index);

    if (0x64..=0x66).contains(&channel.source_type_code) {
        channel.unit_per_division =
            logarithmic_sensitivity(channel.sensitivity_index, channel.sensitivity_count, 0.1);
    } else {
        let normalized =
            host.normalize_controller_sensitivity(channel_index, channel.sensitivity_index);
        channel.sensitivity_index = normalized.index;
        channel.unit_per_division = normalized.value;
    }
    selection.displayed_unit_per_division = channel.unit_per_division;
    SensitivityChangeOutcome::Updated
}

/// Implements Ghidra function `FUN_01b65b70` at `0x01B65B70`.
///
/// Moves the selected DC Y channel to the next sensitivity index when one is
/// available. Source types `0x64` through `0x66` use the shared logarithmic
/// scale. Other source types delegate index and value normalization to the
/// analyzer controller. A channel at its final index is unchanged.
pub fn increase_y_sensitivity(
    channels: &mut [DcAnalyzerChannel],
    selection: &mut DcChannelSelectionState,
    host: &mut impl DcSensitivityHost,
) -> SensitivityChangeOutcome {
    let Some(channel_index) = selection
        .selected_channel
        .filter(|index| *index < channels.len())
    else {
        return SensitivityChangeOutcome::NoSelection;
    };
    let channel = &mut channels[channel_index];
    let maximum_index = channel.sensitivity_count.saturating_sub(1);
    if channel.sensitivity_index >= maximum_index {
        return SensitivityChangeOutcome::AtMaximum;
    }
    channel.sensitivity_index += 1;
    host.select_controller_channel(channel_index);

    if (0x64..=0x66).contains(&channel.source_type_code) {
        channel.unit_per_division =
            logarithmic_sensitivity(channel.sensitivity_index, channel.sensitivity_count, 0.1);
    } else {
        let normalized =
            host.normalize_controller_sensitivity(channel_index, channel.sensitivity_index);
        channel.sensitivity_index = normalized.index;
        channel.unit_per_division = normalized.value;
    }
    selection.displayed_unit_per_division = channel.unit_per_division;
    SensitivityChangeOutcome::Updated
}

/// Implements Ghidra function `FUN_01b689b0` at `0x01B689B0`.
///
/// Auto-ranges existing DC measurement curves without acquiring, adding, or
/// removing data. Curves without both data and provider references are skipped.
/// Eligible curves receive a supported vertical scale and zero position. In
/// volts-per-division mode, their combined horizontal extent also sets a
/// supported centered X range. The plot range and existing curves are always
/// refreshed, including for an empty list.
pub fn auto_range_measurement_curves(
    curves: &mut [DcAutoRangeCurve],
    state: &mut DcAutoRangeState,
    host: &mut impl DcAutoRangeHost,
) -> DcAutoRangeOutcome {
    let mut largest_horizontal_magnitude: f64 = 0.0;
    let mut ranged_curve_count = 0;

    for (curve_index, curve) in curves.iter_mut().enumerate() {
        if !curve.has_data || !curve.has_provider {
            continue;
        }

        let range = host.read_curve_range(curve_index, state.volts_per_division_mode);
        largest_horizontal_magnitude = largest_horizontal_magnitude.max(
            range
                .horizontal_minimum
                .abs()
                .max(range.horizontal_maximum.abs()),
        );
        let vertical_candidate = range
            .vertical_minimum
            .abs()
            .max(range.vertical_maximum.abs())
            / 5.0;
        let normalized = host
            .normalize_auto_sensitivity(DcAutoRangeAxis::Vertical(curve_index), vertical_candidate);
        curve.sensitivity_index = normalized.index;
        curve.sensitivity = normalized.value;
        curve.vertical_position = 0.0;
        if state.selected_curve == Some(curve_index) {
            host.set_selected_y_controls(curve.sensitivity, curve.vertical_position);
        }
        ranged_curve_count += 1;
    }

    if state.volts_per_division_mode {
        let normalized = host.normalize_auto_sensitivity(
            DcAutoRangeAxis::Horizontal,
            largest_horizontal_magnitude / 5.0,
        );
        state.horizontal_sensitivity_index = normalized.index;
        state.horizontal_sensitivity = normalized.value;
        state.horizontal_position = 0.0;
        host.set_horizontal_controls(state.horizontal_sensitivity, state.horizontal_position);
    }

    host.apply_plot_range(false);
    host.restore_display_selector();
    host.refresh_curves(true, true);
    DcAutoRangeOutcome {
        ranged_curve_count,
        horizontal_range_updated: state.volts_per_division_mode,
    }
}

/// Implements Ghidra function `FUN_01b676b0` at `0x01B676B0`.
///
/// Moves the selected DC Y channel up by one quarter of its Unit/Div value,
/// snaps the result to that step, rounds it to two significant digits, and
/// mirrors the accepted value to the position editor.
pub fn increase_y_position(
    channels: &mut [DcAnalyzerChannel],
    selection: &mut DcChannelSelectionState,
) -> VerticalPositionChangeOutcome {
    let Some(channel_index) = selection
        .selected_channel
        .filter(|index| *index < channels.len())
    else {
        return VerticalPositionChangeOutcome::NoSelection;
    };
    let channel = &mut channels[channel_index];
    let step = channel.unit_per_division / 4.0;
    channel.position = snap_y_position(channel.position + step, step);
    selection.displayed_position = channel.position;
    VerticalPositionChangeOutcome::Updated
}

/// Implements Ghidra function `FUN_01b67710` at `0x01B67710`.
///
/// Moves the selected DC Y channel down by one quarter of its Unit/Div value,
/// snaps the result to that step, rounds it to two significant digits, and
/// mirrors the accepted value to the position editor.
pub fn decrease_y_position(
    channels: &mut [DcAnalyzerChannel],
    selection: &mut DcChannelSelectionState,
) -> VerticalPositionChangeOutcome {
    let Some(channel_index) = selection
        .selected_channel
        .filter(|index| *index < channels.len())
    else {
        return VerticalPositionChangeOutcome::NoSelection;
    };
    let channel = &mut channels[channel_index];
    let step = channel.unit_per_division / 4.0;
    channel.position = snap_y_position(channel.position - step, step);
    selection.displayed_position = channel.position;
    VerticalPositionChangeOutcome::Updated
}

/// Implements Ghidra function `FUN_01b67900` at `0x01B67900`.
///
/// Commits the selected DC channel's edited vertical position when the Iced
/// spin interaction ends. A channel without subtraces applies its primary
/// source when present. A channel with subtraces applies every displayed
/// subtrace. The plot receives one non-destructive redraw after the updates.
pub fn commit_y_position(
    channels: &[DcAnalyzerChannel],
    selected_channel: Option<usize>,
    host: &mut impl DcVerticalPositionCommitHost,
) -> VerticalPositionCommitOutcome {
    let Some(channel) = selected_channel.and_then(|index| channels.get(index)) else {
        return VerticalPositionCommitOutcome::NoSelection;
    };
    let flags = TraceAttachFlags {
        first: true,
        second: true,
    };
    let mut source_count = 0;
    if channel.subtraces.is_empty() {
        if let Some(source) = channel.primary_source.as_ref() {
            host.apply_vertical_position(ApplyVerticalPositionRequest {
                channel: channel.id,
                source: source.id,
                position: channel.position,
                flags,
            });
            source_count = 1;
        }
    } else {
        for source in &channel.subtraces {
            host.apply_vertical_position(ApplyVerticalPositionRequest {
                channel: channel.id,
                source: *source,
                position: channel.position,
                flags,
            });
            source_count += 1;
        }
    }
    host.redraw(false);
    VerticalPositionCommitOutcome::Committed { source_count }
}

/// Implements Ghidra function `FUN_01b68560` at `0x01B68560`.
///
/// Commits the selected DC channel's sensitivity when the Iced spin interaction
/// ends. The centered bounds span five divisions on each side of zero and are
/// applied to the primary source or every displayed subtrace. The shared axis
/// transform is reset before one non-destructive redraw.
pub fn commit_y_sensitivity(
    channels: &[DcAnalyzerChannel],
    selected_channel: Option<usize>,
    host: &mut impl DcSensitivityCommitHost,
) -> SensitivityCommitOutcome {
    let Some(channel) = selected_channel.and_then(|index| channels.get(index)) else {
        return SensitivityCommitOutcome::NoSelection;
    };
    let half_span = channel.unit_per_division * 5.0;
    let flags = TraceAttachFlags {
        first: true,
        second: true,
    };
    let mut source_count = 0;
    if channel.subtraces.is_empty() {
        if let Some(source) = channel.primary_source.as_ref() {
            host.apply_sensitivity_bounds(ApplySensitivityBoundsRequest {
                channel: channel.id,
                source: source.id,
                lower: -half_span,
                upper: half_span,
                flags,
            });
            source_count = 1;
        }
    } else {
        for source in &channel.subtraces {
            host.apply_sensitivity_bounds(ApplySensitivityBoundsRequest {
                channel: channel.id,
                source: *source,
                lower: -half_span,
                upper: half_span,
                flags,
            });
            source_count += 1;
        }
    }
    host.reset_axis_transform();
    host.redraw(false);
    SensitivityCommitOutcome::Committed { source_count }
}

/// Implements Ghidra function `FUN_01b68720` at `0x01B68720`.
///
/// Starts leftward cursor movement for the primary mouse button. The repeat
/// state uses a one-unit step and a 300 ms initial delay. The host schedules
/// the repeat message before it performs the immediate first move. Other mouse
/// buttons have no effect.
pub fn start_cursor_left_move(
    primary_button: bool,
    state: &mut DcCursorRepeatState,
    host: &mut impl DcCursorMoveHost,
) -> DcCursorMoveStartOutcome {
    start_cursor_move(DcCursorMoveDirection::Left, primary_button, state, host)
}

/// Implements Ghidra function `FUN_01b68750` at `0x01B68750`.
///
/// Starts rightward cursor movement for the primary mouse button. It shares the
/// one-unit move and 300 ms repeat contract with the left control. Other mouse
/// buttons have no effect.
pub fn start_cursor_right_move(
    primary_button: bool,
    state: &mut DcCursorRepeatState,
    host: &mut impl DcCursorMoveHost,
) -> DcCursorMoveStartOutcome {
    start_cursor_move(DcCursorMoveDirection::Right, primary_button, state, host)
}

fn start_cursor_move(
    direction: DcCursorMoveDirection,
    primary_button: bool,
    state: &mut DcCursorRepeatState,
    host: &mut impl DcCursorMoveHost,
) -> DcCursorMoveStartOutcome {
    if !primary_button {
        return DcCursorMoveStartOutcome::IgnoredButton;
    }
    state.direction = Some(direction);
    state.step = 1;
    state.delay = Duration::from_millis(300);
    host.schedule_cursor_repeat(DC_CURSOR_REPEAT_MESSAGE, state.delay);
    host.move_cursor_once(direction, state.step);
    DcCursorMoveStartOutcome::Started
}

/// Implements Ghidra function `FUN_01b687b0` at `0x01B687B0`.
///
/// Ends leftward cursor movement for the primary mouse button through the
/// shared repeat-cancellation and release path. Other buttons have no effect.
pub fn end_cursor_left_move(
    primary_button: bool,
    state: &mut DcCursorRepeatState,
    host: &mut impl DcCursorReleaseHost,
) -> DcCursorMoveEndOutcome {
    end_cursor_move(DcCursorMoveDirection::Left, primary_button, state, host)
}

/// Implements Ghidra function `FUN_01b68780` at `0x01B68780`.
///
/// Ends rightward cursor movement for the primary mouse button. It clears local
/// repeat state, cancels both recovered repeat messages, and forwards the
/// release to the shared cursor interaction host. Other buttons have no effect.
pub fn end_cursor_right_move(
    primary_button: bool,
    state: &mut DcCursorRepeatState,
    host: &mut impl DcCursorReleaseHost,
) -> DcCursorMoveEndOutcome {
    end_cursor_move(DcCursorMoveDirection::Right, primary_button, state, host)
}

fn end_cursor_move(
    direction: DcCursorMoveDirection,
    primary_button: bool,
    state: &mut DcCursorRepeatState,
    host: &mut impl DcCursorReleaseHost,
) -> DcCursorMoveEndOutcome {
    if !primary_button {
        return DcCursorMoveEndOutcome::IgnoredButton;
    }
    *state = DcCursorRepeatState::default();
    host.cancel_cursor_message(DC_CURSOR_REPEAT_MESSAGE);
    host.cancel_cursor_message(DC_CURSOR_REPEAT_CONTINUATION_MESSAGE);
    host.finish_cursor_move(direction);
    DcCursorMoveEndOutcome::Ended
}

/// Implements Ghidra function `FUN_01b687e0` at `0x01B687E0`.
///
/// Selects the Previous curve for the active plot cursor. Local mode advances
/// the ordered collection index and wraps the last item to zero. Invalid plot
/// state, missing cursors, empty collections, and stale indexes skip replacement
/// but still refresh local readouts. Remote mode sends command `0x053B` with
/// direction `1` and timeout `100` without changing local state.
pub fn select_previous_cursor_curve(
    state: &mut DcCursorCurveState,
    host: &mut impl DcCursorCurveHost,
) -> DcCursorCurveOutcome {
    select_cursor_curve(state, 1, host)
}

/// Implements Ghidra function `FUN_01b687f0` at `0x01B687F0`.
///
/// Selects the Next curve for the active plot cursor. Local mode decrements the
/// ordered collection index and wraps index zero to the last item. All local
/// no-selection paths still refresh readouts. Remote mode sends command
/// `0x053B` with direction `0` and timeout `100` without local updates.
pub fn select_next_cursor_curve(
    state: &mut DcCursorCurveState,
    host: &mut impl DcCursorCurveHost,
) -> DcCursorCurveOutcome {
    select_cursor_curve(state, 0, host)
}

fn select_cursor_curve(
    state: &mut DcCursorCurveState,
    direction: u8,
    host: &mut impl DcCursorCurveHost,
) -> DcCursorCurveOutcome {
    if state.route == DcControlRoute::Remote {
        host.send_remote_cursor_curve_command(DC_CURSOR_CURVE_MESSAGE, direction, 100);
        return DcCursorCurveOutcome::RemoteQueued;
    }

    let Some(cursor) = state.selected_cursor else {
        host.refresh_cursor_readouts();
        state.readout_revision = state.readout_revision.saturating_add(1);
        return DcCursorCurveOutcome::RefreshedWithoutSelection;
    };
    let current = match cursor {
        DcCursorSelection::A => state.cursor_a_curve,
        DcCursorSelection::B => state.cursor_b_curve,
    };
    let allowed_plot_state = matches!(state.plot_state_code, 0 | 5 | 6);
    let selected = current
        .filter(|index| allowed_plot_state && *index < state.curve_count)
        .map(|index| {
            if direction == 1 {
                (index + 1) % state.curve_count
            } else {
                (index + state.curve_count - 1) % state.curve_count
            }
        });
    if let Some(curve_index) = selected {
        match cursor {
            DcCursorSelection::A => state.cursor_a_curve = Some(curve_index),
            DcCursorSelection::B => state.cursor_b_curve = Some(curve_index),
        }
        host.replace_cursor_curve(cursor, curve_index);
    }
    host.refresh_cursor_readouts();
    state.readout_revision = state.readout_revision.saturating_add(1);
    selected.map_or(
        DcCursorCurveOutcome::RefreshedWithoutSelection,
        |curve_index| DcCursorCurveOutcome::Selected {
            cursor,
            curve_index,
        },
    )
}

/// Implements Ghidra function `FUN_01b68800` at `0x01B68800`.
///
/// Applies the Iced On button's toggled state to the selected A or B cursor.
/// Local transitions create or remove only that cursor and always refresh the
/// readouts. A missing selection and an already matching state also refresh.
/// Remote mode sends command `0x053A` with timeout `100` and makes no local
/// change.
pub fn set_selected_cursor_enabled(
    state: &mut DcCursorCurveState,
    enabled: bool,
    host: &mut impl DcCursorToggleHost,
) -> DcCursorToggleOutcome {
    if state.route == DcControlRoute::Remote {
        host.send_remote_cursor_toggle(DC_CURSOR_TOGGLE_MESSAGE, enabled, 100);
        return DcCursorToggleOutcome::RemoteQueued;
    }
    let Some(cursor) = state.selected_cursor else {
        host.refresh_cursor_readouts();
        state.readout_revision = state.readout_revision.saturating_add(1);
        return DcCursorToggleOutcome::RefreshedWithoutSelection;
    };
    let active = match cursor {
        DcCursorSelection::A => &mut state.cursor_a_active,
        DcCursorSelection::B => &mut state.cursor_b_active,
    };
    let outcome = if *active == enabled {
        DcCursorToggleOutcome::Unchanged
    } else {
        *active = enabled;
        if enabled {
            host.create_cursor(cursor);
            DcCursorToggleOutcome::Enabled(cursor)
        } else {
            host.remove_cursor(cursor);
            DcCursorToggleOutcome::Disabled(cursor)
        }
    };
    host.refresh_cursor_readouts();
    state.readout_revision = state.readout_revision.saturating_add(1);
    outcome
}

/// Implements Ghidra function `FUN_01b68810` at `0x01B68810`.
///
/// Selects cursor A after the Iced selector enters its down state and mirrors
/// cursor A's current active flag to the separate On button. An event received
/// while the A selector is not down has no effect. This path does not create,
/// remove, move, or refresh a cursor.
pub fn select_cursor_a(
    state: &mut DcCursorCurveState,
    button_down: bool,
    host: &mut impl DcCursorSelectionHost,
) -> DcCursorSelectionOutcome {
    select_cursor(state, DcCursorSelection::A, button_down, host)
}

/// Implements Ghidra function `FUN_01b68820` at `0x01B68820`.
///
/// Selects cursor B after the Iced selector enters its down state and mirrors
/// cursor B's current active flag to the separate On button. An event received
/// while the B selector is not down has no effect. This path does not create,
/// remove, move, or refresh a cursor.
pub fn select_cursor_b(
    state: &mut DcCursorCurveState,
    button_down: bool,
    host: &mut impl DcCursorSelectionHost,
) -> DcCursorSelectionOutcome {
    select_cursor(state, DcCursorSelection::B, button_down, host)
}

fn select_cursor(
    state: &mut DcCursorCurveState,
    cursor: DcCursorSelection,
    button_down: bool,
    host: &mut impl DcCursorSelectionHost,
) -> DcCursorSelectionOutcome {
    if !button_down {
        return DcCursorSelectionOutcome::NotSelected;
    }
    state.selected_cursor = Some(cursor);
    let active = match cursor {
        DcCursorSelection::A => state.cursor_a_active,
        DcCursorSelection::B => state.cursor_b_active,
    };
    host.set_cursor_on_down(active);
    DcCursorSelectionOutcome::Synchronized
}

/// Implements Ghidra function `FUN_01b68830` at `0x01B68830`.
///
/// Applies a valid Iced X-source selection to the live analyzer state. A new
/// source stops the current acquisition, selects the matching controller item,
/// activates the source, and synchronizes its mode, controls, values, and unit
/// caption. A repeated selection keeps that state. Both paths reload the
/// currently selected Start or Stop sweep endpoint.
pub fn select_x_source(
    sources: &mut [DcXSource],
    selected_index: Option<usize>,
    endpoint: DcSweepEndpoint,
    state: &mut DcXSourceSelectionState,
    host: &mut impl DcXSourceSelectionHost,
) -> DcXSourceSelectionOutcome {
    let Some((source_index, source)) =
        selected_index.and_then(|index| sources.get_mut(index).map(|source| (index, source)))
    else {
        return DcXSourceSelectionOutcome::NoSelection;
    };

    let source_id = source.id;
    let outcome = if state.selected_source == Some(source_id) {
        DcXSourceSelectionOutcome::RefreshedCurrent(source_id)
    } else {
        state.stop_button_down = true;
        host.stop_acquisition();
        state.selected_source = Some(source_id);
        host.select_controller_source(source_index);
        source.active = true;

        state.displayed_measurement_mode = Some(source.measurement_mode);
        host.set_measurement_mode(source.measurement_mode);
        state.source_controls_enabled = source.measurement_mode != 0;
        host.set_source_controls_enabled(state.source_controls_enabled);

        state.displayed_sensitivity = source.sensitivity;
        host.set_x_sensitivity(source.sensitivity);
        state.displayed_horizontal_position = source.horizontal_position;
        host.set_horizontal_position(source.horizontal_position);

        state.sweep_measurement_unit = measurement_unit(source.unit_kind);
        host.set_sweep_measurement_unit(state.sweep_measurement_unit);
        DcXSourceSelectionOutcome::Selected(source_id)
    };

    host.refresh_sweep_endpoint(endpoint, source_index);
    outcome
}

const fn measurement_unit(unit_kind: u8) -> &'static str {
    if unit_kind == 3 { "A" } else { "V" }
}

fn logarithmic_sensitivity(index: u8, count: u8, base: f64) -> f64 {
    let center = (f64::from(count) / 2.0).round();
    let exponent = (f64::from(index) - center) / 3.0;
    10.0_f64.powf(exponent) * base
}

fn snap_y_position(value: f64, step: f64) -> f64 {
    let snapped = if step == 0.0 {
        0.0
    } else {
        (value / step).round() * step
    };
    round_significant(snapped, 2)
}

fn round_significant(value: f64, digits: i32) -> f64 {
    if value == 0.0 || !value.is_finite() {
        return value;
    }
    let magnitude = value.abs().log10().floor();
    let scale = 10.0_f64.powf(magnitude - f64::from(digits) + 1.0);
    (value / scale).round() * scale
}

fn round_layout_ratio(value: u32, numerator: u32, denominator: u32) -> u32 {
    let scaled = u64::from(value)
        .saturating_mul(u64::from(numerator))
        .saturating_add(u64::from(denominator) / 2)
        / u64::from(denominator);
    u32::try_from(scaled).unwrap_or(u32::MAX)
}

/// Implements Ghidra function `FUN_01b66800` at `0x01B66800`.
///
/// Loads the start endpoint for the selected X-source unit. Configured unit
/// labels are compared after recovered suffix removal. The primary range has
/// priority. When neither range contains the selected unit, the editor is
/// disabled and its current value and text remain unchanged.
pub fn select_sweep_start_amplitude(
    ranges: &SourceRanges,
    selected_unit: &str,
    host: &mut impl SweepAmplitudeEditorHost,
) -> SweepEndpointSelectionOutcome {
    host.set_sweep_amplitude_enabled(true);
    if let Some(primary) = ranges
        .primary
        .as_ref()
        .filter(|range| normalize_range_unit(&range.unit).contains(selected_unit))
    {
        host.set_sweep_amplitude(primary.start);
        return SweepEndpointSelectionOutcome::Primary(primary.start);
    }
    if let Some(secondary) = ranges
        .secondary
        .as_ref()
        .filter(|range| normalize_range_unit(&range.unit).contains(selected_unit))
    {
        host.set_sweep_amplitude(secondary.start);
        return SweepEndpointSelectionOutcome::Secondary(secondary.start);
    }
    host.set_sweep_amplitude_enabled(false);
    SweepEndpointSelectionOutcome::UnsupportedUnit
}

/// Implements Ghidra function `FUN_01b669b0` at `0x01B669B0`.
///
/// Loads the stop endpoint for the selected X-source unit. Configured unit
/// labels are compared after recovered suffix removal. The primary range has
/// priority. When neither range contains the selected unit, the editor is
/// disabled and its current value and text remain unchanged.
pub fn select_sweep_stop_amplitude(
    ranges: &SourceRanges,
    selected_unit: &str,
    host: &mut impl SweepAmplitudeEditorHost,
) -> SweepEndpointSelectionOutcome {
    host.set_sweep_amplitude_enabled(true);
    if let Some(primary) = ranges
        .primary
        .as_ref()
        .filter(|range| normalize_range_unit(&range.unit).contains(selected_unit))
    {
        host.set_sweep_amplitude(primary.stop);
        return SweepEndpointSelectionOutcome::Primary(primary.stop);
    }
    if let Some(secondary) = ranges
        .secondary
        .as_ref()
        .filter(|range| normalize_range_unit(&range.unit).contains(selected_unit))
    {
        host.set_sweep_amplitude(secondary.stop);
        return SweepEndpointSelectionOutcome::Secondary(secondary.stop);
    }
    host.set_sweep_amplitude_enabled(false);
    SweepEndpointSelectionOutcome::UnsupportedUnit
}

fn normalize_range_unit(unit: &str) -> &str {
    unit.split('»')
        .next()
        .unwrap_or(unit)
        .split(':')
        .next()
        .unwrap_or(unit)
        .trim_end()
}

/// Implements Ghidra function `FUN_01b66b60` at `0x01B66B60`.
///
/// Refreshes the sweep-amplitude unit caption after an edit change. Recovered
/// source type `3` uses amperes. Every other source type uses volts.
pub fn refresh_sweep_amplitude_unit(
    source_type: u8,
    host: &mut impl SweepAmplitudeUnitHost,
) -> &'static str {
    let unit = measurement_unit(source_type);
    host.set_sweep_amplitude_unit(unit);
    unit
}

/// Implements Ghidra function `FUN_01b673e0` at `0x01B673E0`.
///
/// Refreshes the sweep-measurement speed-button caption from the selected
/// measurement object. Recovered unit kind `3` uses amperes. Every other kind
/// uses volts. The shared caption adapter suppresses no state beyond the text
/// assignment owned by the Iced view.
pub fn refresh_sweep_measurement_unit_caption(
    unit_kind: u8,
    host: &mut impl SweepAmplitudeUnitHost,
) -> &'static str {
    refresh_sweep_amplitude_unit(unit_kind, host)
}

/// Implements Ghidra function `FUN_01b65960` at `0x01B65960`.
///
/// Applies the Iced Y-channel On-button state to the selected analyzer channel.
/// Every valid selection first synchronizes the controller. An unchanged model
/// state then stops. A changed On state attaches the channel, while a changed
/// Off state detaches it and redraws with the detach result.
pub fn set_selected_channel_enabled(
    channels: &mut [DcAnalyzerChannel],
    selected_channel: Option<usize>,
    enabled: bool,
    host: &mut impl DcChannelToggleHost,
) -> ChannelToggleOutcome {
    let Some(index) = selected_channel.filter(|index| *index < channels.len()) else {
        return ChannelToggleOutcome::NoSelection;
    };
    host.synchronize_controller(index, enabled);
    let channel = &mut channels[index];
    if channel.enabled == enabled {
        return ChannelToggleOutcome::Synchronized;
    }
    channel.enabled = enabled;
    if enabled {
        host.attach_channel(channel);
        ChannelToggleOutcome::Attached
    } else {
        let graph_changed = host.detach_channel(channel);
        host.redraw_after_detach(graph_changed);
        ChannelToggleOutcome::Detached { graph_changed }
    }
}

#[cfg(test)]
mod dc_parameter_analyzer_tests;
