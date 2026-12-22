use super::*;
use std::cell::RefCell;
use std::rc::Rc;

use crate::xy_recorder::model::{PointerButton, PointerModifiers, PressedPointerButtons};

fn assert_close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-12);
}

#[derive(Default)]
struct PlotHost {
    requests: Vec<AttachYTraceRequest>,
}

#[derive(Default)]
struct ScreenInteractionHost {
    down_events: Vec<ScreenMouseDownInput>,
    move_events: Vec<ScreenMouseMoveInput>,
    releases: usize,
}

struct RecordingModeChangeHost {
    events: Vec<String>,
    auxiliary_was_visible: bool,
    auxiliary_available: bool,
}

#[derive(Default)]
struct RecordingIntervalHost {
    requests: Vec<(u8, f64, bool)>,
    displayed: Vec<f64>,
    normalized: Option<NormalizedRecordingInterval>,
}

struct SweepSourceControllerHost {
    events: Vec<String>,
    available: bool,
    sweep_running: bool,
    visible: bool,
}

impl DcSweepSourceControllerHost for SweepSourceControllerHost {
    fn ensure_function_generator(&mut self) -> bool {
        self.events.push("ensure".to_owned());
        self.available
    }

    fn select_generator_output(&mut self, output_id: u16) {
        self.events.push(format!("output:{output_id}"));
    }

    fn generator_sweep_running(&mut self) -> bool {
        self.events.push("running".to_owned());
        self.sweep_running
    }

    fn prepare_selected_output_as_dc(&mut self, linear_sweep: bool) {
        self.events
            .push(format!("prepare-dc-linear:{linear_sweep}"));
    }

    fn generator_window_visible(&mut self) -> bool {
        self.events.push("visible".to_owned());
        self.visible
    }

    fn show_generator_window(&mut self) {
        self.events.push("show".to_owned());
    }

    fn set_generator_window_top(&mut self, top: i32) {
        self.events.push(format!("top:{top}"));
    }

    fn focus_generator_window(&mut self) {
        self.events.push("focus".to_owned());
    }

    fn select_generator_for_instrument_type(&mut self, instrument_type: u8) {
        self.events.push(format!("instrument:{instrument_type}"));
    }
}

impl DcRecordingIntervalHost for RecordingIntervalHost {
    fn normalize_recording_interval(
        &mut self,
        requested_index: u8,
        current_value: f64,
        from_spin_button: bool,
    ) -> NormalizedRecordingInterval {
        self.requests
            .push((requested_index, current_value, from_spin_button));
        self.normalized.unwrap_or(NormalizedRecordingInterval {
            index: requested_index,
            value: current_value,
        })
    }

    fn set_recording_interval(&mut self, value: f64) {
        self.displayed.push(value);
    }
}

impl DcRecordingModeChangeHost for RecordingModeChangeHost {
    fn close_auxiliary_measurement_window(&mut self) -> bool {
        self.events.push("close-auxiliary".to_owned());
        self.auxiliary_was_visible
    }

    fn set_recording_mode(&mut self, mode: MeasurementRecordingMode) {
        self.events.push(format!("mode:{}", mode.index()));
    }

    fn synchronize_measurement_sources(&mut self) {
        self.events.push("sources".to_owned());
    }

    fn refresh_x_source(&mut self) {
        self.events.push("x-source".to_owned());
    }

    fn refresh_y_channel(&mut self) {
        self.events.push("y-channel".to_owned());
    }

    fn apply_sweep_bounds(&mut self) {
        self.events.push("sweep-bounds".to_owned());
    }

    fn clear_channel_overlays(&mut self) {
        self.events.push("clear-overlays".to_owned());
    }

    fn synchronize_plot_source(&mut self) {
        self.events.push("plot-source".to_owned());
    }

    fn apply_plot_layout(&mut self) {
        self.events.push("plot-layout".to_owned());
    }

    fn reset_cursor_readouts(&mut self) {
        self.events.push("reset-cursors".to_owned());
    }

    fn ensure_auxiliary_measurement_window(&mut self) -> bool {
        self.events.push("ensure-auxiliary".to_owned());
        self.auxiliary_available
    }

    fn show_auxiliary_measurement_window(&mut self) {
        self.events.push("show-auxiliary".to_owned());
    }

    fn position_auxiliary_measurement_window(&mut self) {
        self.events.push("position-auxiliary".to_owned());
    }

    fn refresh_recording_mode_status(&mut self, mode: MeasurementRecordingMode) {
        self.events.push(format!("status:{}", mode.index() + 9));
    }
}

impl RecorderScreenInteractionHost for ScreenInteractionHost {
    fn mouse_down(&mut self, input: ScreenMouseDownInput) {
        self.down_events.push(input);
    }

    fn mouse_move(&mut self, input: ScreenMouseMoveInput) {
        self.move_events.push(input);
    }

    fn mouse_up(&mut self) {
        self.releases += 1;
    }
}

#[derive(Default)]
struct ChannelHost(Vec<ChannelContinuationRequest>);

impl DcMeasurementChannelHost for ChannelHost {
    fn continue_channel(&mut self, request: ChannelContinuationRequest) {
        self.0.push(request);
    }
}

#[derive(Default)]
struct SweepHost {
    bounds: Vec<(usize, f64)>,
    redraws: Vec<bool>,
}

#[derive(Default)]
struct PositionCommitHost {
    requests: Vec<ApplyVerticalPositionRequest>,
    redraws: Vec<bool>,
}

impl DcVerticalPositionCommitHost for PositionCommitHost {
    fn apply_vertical_position(&mut self, request: ApplyVerticalPositionRequest) {
        self.requests.push(request);
    }

    fn redraw(&mut self, update: bool) {
        self.redraws.push(update);
    }
}

#[derive(Default)]
struct SensitivityCommitHost {
    requests: Vec<ApplySensitivityBoundsRequest>,
    events: Vec<&'static str>,
}

impl DcSensitivityCommitHost for SensitivityCommitHost {
    fn apply_sensitivity_bounds(&mut self, request: ApplySensitivityBoundsRequest) {
        self.requests.push(request);
    }

    fn reset_axis_transform(&mut self) {
        self.events.push("reset-axis");
    }

    fn redraw(&mut self, update: bool) {
        assert!(!update);
        self.events.push("redraw");
    }
}

#[derive(Default)]
struct CursorMoveHost(Vec<String>);

impl DcCursorMoveHost for CursorMoveHost {
    fn schedule_cursor_repeat(&mut self, message_code: u16, delay: Duration) {
        self.0
            .push(format!("schedule:{message_code}:{}", delay.as_millis()));
    }

    fn move_cursor_once(&mut self, direction: DcCursorMoveDirection, step: i32) {
        self.0.push(format!("move:{direction:?}:{step}"));
    }
}

#[derive(Default)]
struct CursorReleaseHost(Vec<String>);

impl DcCursorReleaseHost for CursorReleaseHost {
    fn cancel_cursor_message(&mut self, message_code: u16) {
        self.0.push(format!("cancel:{message_code}"));
    }

    fn finish_cursor_move(&mut self, direction: DcCursorMoveDirection) {
        self.0.push(format!("finish:{direction:?}"));
    }
}

#[derive(Default)]
struct CursorCurveHost(Vec<String>);

impl DcCursorCurveHost for CursorCurveHost {
    fn send_remote_cursor_curve_command(
        &mut self,
        message_code: u16,
        direction: u8,
        timeout_ms: u32,
    ) {
        self.0
            .push(format!("remote:{message_code}:{direction}:{timeout_ms}"));
    }

    fn replace_cursor_curve(&mut self, cursor: DcCursorSelection, curve_index: usize) {
        self.0.push(format!("replace:{cursor:?}:{curve_index}"));
    }

    fn refresh_cursor_readouts(&mut self) {
        self.0.push("refresh".into());
    }
}

#[derive(Default)]
struct CursorToggleHost(Vec<String>);

impl DcCursorToggleHost for CursorToggleHost {
    fn send_remote_cursor_toggle(&mut self, message_code: u16, enabled: bool, timeout_ms: u32) {
        self.0
            .push(format!("remote:{message_code}:{enabled}:{timeout_ms}"));
    }

    fn create_cursor(&mut self, cursor: DcCursorSelection) {
        self.0.push(format!("create:{cursor:?}"));
    }

    fn remove_cursor(&mut self, cursor: DcCursorSelection) {
        self.0.push(format!("remove:{cursor:?}"));
    }

    fn refresh_cursor_readouts(&mut self) {
        self.0.push("refresh".into());
    }
}

#[derive(Default)]
struct CursorSelectionHost(Vec<bool>);

impl DcCursorSelectionHost for CursorSelectionHost {
    fn set_cursor_on_down(&mut self, down: bool) {
        self.0.push(down);
    }
}

#[derive(Default)]
struct XSourceSelectionHost(Vec<String>);

impl DcXSourceSelectionHost for XSourceSelectionHost {
    fn stop_acquisition(&mut self) {
        self.0.push("stop".into());
    }

    fn select_controller_source(&mut self, source_index: usize) {
        self.0.push(format!("controller:{source_index}"));
    }

    fn set_measurement_mode(&mut self, mode_index: usize) {
        self.0.push(format!("mode:{mode_index}"));
    }

    fn set_source_controls_enabled(&mut self, enabled: bool) {
        self.0.push(format!("controls:{enabled}"));
    }

    fn set_x_sensitivity(&mut self, value: f64) {
        self.0.push(format!("sensitivity:{value}"));
    }

    fn set_horizontal_position(&mut self, value: f64) {
        self.0.push(format!("position:{value}"));
    }

    fn set_sweep_measurement_unit(&mut self, unit: &'static str) {
        self.0.push(format!("unit:{unit}"));
    }

    fn refresh_sweep_endpoint(&mut self, endpoint: DcSweepEndpoint, source_index: usize) {
        self.0.push(format!("endpoint:{endpoint:?}:{source_index}"));
    }
}

#[derive(Default)]
struct HorizontalPositionEditorHost(Vec<f64>);

impl DcHorizontalPositionEditorHost for HorizontalPositionEditorHost {
    fn set_horizontal_position(&mut self, value: f64) {
        self.0.push(value);
    }
}

struct XSensitivityHost {
    normalized: NormalizedSensitivity,
    events: Vec<String>,
}

impl DcXSensitivityHost for XSensitivityHost {
    fn normalize_x_source_sensitivity(&mut self, index: u8) -> NormalizedSensitivity {
        self.events.push(format!("normalize:{index}"));
        self.normalized
    }

    fn set_x_sensitivity(&mut self, value: f64) {
        self.events.push(format!("edit:{value}"));
    }
}

#[derive(Default)]
struct ExportHost(Vec<(u8, DcCurveHandle)>);

impl DcCurveExportHost for ExportHost {
    fn register_curve(&mut self, mode: u8, curve: DcCurveHandle) {
        self.0.push((mode, curve));
    }
}

#[derive(Default)]
struct DataSaveHost(Vec<String>);

impl DcCurveExportHost for DataSaveHost {
    fn register_curve(&mut self, mode: u8, curve: DcCurveHandle) {
        self.0.push(format!("register:{mode}:{}", curve.0));
    }
}

impl DcDataSaveHost for DataSaveHost {
    fn install_current_analysis_curve(&mut self, curve: DcCurveHandle) {
        self.0.push(format!("install:{}", curve.0));
    }

    fn clear_previous_nested_curve(&mut self) {
        self.0.push("clear-nested".into());
    }

    fn create_memory_support_writer(&mut self, slot: DcSupportWriterSlot) {
        self.0.push(format!("writer:{slot:?}"));
    }
}

#[derive(Default)]
struct ShowHost(Vec<&'static str>);

impl DcAnalyzerShowHost for ShowHost {
    fn prepare_form_show(&mut self) {
        self.0.push("prepare");
    }

    fn restore_saved_configuration(&mut self) {
        self.0.push("restore");
    }
}

#[derive(Default)]
struct CreationHost(Vec<String>);

impl DcAnalyzerCreationHost for CreationHost {
    fn select_bitmap_resource(&mut self, resource: &'static str) {
        self.0.push(format!("bitmap:{resource}"));
    }

    fn initialize_shared_form(&mut self) {
        self.0.push("shared".into());
    }

    fn initialize_measurement_controller(&mut self, model_kind: DcAnalyzerModelKind) {
        self.0.push(format!("controller:{model_kind:?}"));
    }

    fn refresh_sweep_unit_caption(&mut self) {
        self.0.push("unit-caption".into());
    }

    fn select_start_sweep_endpoint(&mut self) {
        self.0.push("start-endpoint".into());
    }

    fn prepare_initial_plot(&mut self) {
        self.0.push("plot".into());
    }

    fn restore_alternate_generator_timing(&mut self) {
        self.0.push("restore-generator".into());
    }
}

struct CloseHost {
    events: Vec<&'static str>,
    generator_sweep_state: Option<u8>,
}

impl DcAnalyzerCloseHost for CloseHost {
    type GeneratorSweepState = u8;

    fn save_configuration(&mut self) {
        self.events.push("save");
    }

    fn capture_generator_sweep_state(&mut self) -> Option<Self::GeneratorSweepState> {
        self.events.push("capture");
        self.generator_sweep_state
    }

    fn restore_generator_sweep_state(&mut self, state: &Self::GeneratorSweepState) {
        assert_eq!(*state, 17);
        self.events.push("restore-generator");
    }

    fn close_generator_window(&mut self) {
        self.events.push("close-generator");
    }

    fn complete_form_close(&mut self) {
        self.events.push("complete");
    }
}

struct DropProbe {
    event: &'static str,
    events: Rc<RefCell<Vec<&'static str>>>,
}

impl Drop for DropProbe {
    fn drop(&mut self) {
        self.events.borrow_mut().push(self.event);
    }
}

struct DestroyHost(Rc<RefCell<Vec<&'static str>>>);

impl DcAnalyzerDestroyHost for DestroyHost {
    fn complete_form_destroy(&mut self) {
        self.0.borrow_mut().push("complete");
    }
}

#[derive(Default)]
struct SelectionHost(Vec<String>);

impl DcChannelSelectionHost for SelectionHost {
    fn select_controller_channel(&mut self, index: usize) {
        self.0.push(format!("select:{index}"));
    }

    fn set_controller_sensitivity(&mut self, index: u8) {
        self.0.push(format!("sensitivity:{index}"));
    }

    fn synchronize_channel_toggle(&mut self, index: usize, enabled: bool) {
        self.0.push(format!("toggle:{index}:{enabled}"));
    }
}

struct SensitivityHost {
    events: Vec<String>,
    normalized: NormalizedSensitivity,
}

#[derive(Default)]
struct StartHost(Vec<u16>);

impl DcAcquisitionStartHost for StartHost {
    fn queue_acquisition_start(&mut self, message_code: u16) {
        self.0.push(message_code);
    }
}

#[derive(Default)]
struct EraseHost(Vec<u16>);

impl DcMeasurementEraseRequestHost for EraseHost {
    fn queue_measurement_erase(&mut self, message_code: u16) {
        self.0.push(message_code);
    }
}

enum WorkerBehavior {
    Blocked,
    Ready { generator: bool, can_continue: bool },
}

struct WorkerHost {
    events: Vec<String>,
    current: bool,
    behavior: WorkerBehavior,
}

impl DcAcquisitionWorkerHost for WorkerHost {
    fn start_message_is_current(&mut self, message: DcAcquisitionStartMessage) -> bool {
        self.events
            .push(format!("current:{}:{}", message.code, message.token));
        self.current
    }

    fn preflight_ready(&mut self) -> bool {
        self.events.push("preflight".into());
        !matches!(self.behavior, WorkerBehavior::Blocked)
    }

    fn repost_start(&mut self, message: DcAcquisitionStartMessage, delay: Duration) {
        self.events.push(format!(
            "repost:{}:{}:{}",
            message.code,
            message.token,
            delay.as_millis()
        ));
    }

    fn ensure_function_generator(&mut self) -> bool {
        self.events.push("ensure-generator".into());
        match self.behavior {
            WorkerBehavior::Blocked => false,
            WorkerBehavior::Ready { generator, .. } => generator,
        }
    }

    fn prepare_fixed_source(&mut self, source_index: usize, output_id: u16) {
        self.events
            .push(format!("fixed:{source_index}:{output_id}"));
    }

    fn prepare_sweep_source(&mut self, request: DcSweepStartRequest) {
        self.events.push(format!(
            "sweep:{}:{}:{}",
            request.source_index, request.output_id, request.interval_per_point
        ));
    }

    fn register_generator_callback(&mut self, message_code: u16) {
        self.events.push(format!("callback:{message_code}"));
    }

    fn start_generator(&mut self) {
        self.events.push("start-generator".into());
    }

    fn set_data_controls_enabled(&mut self, enabled: bool) {
        self.events.push(format!("controls:{enabled}"));
    }

    fn update_graph(&mut self, destructive: bool) {
        self.events.push(format!("graph:{destructive}"));
    }

    fn publish_runtime_modes(&mut self, primary: u8, secondary: u8) {
        self.events.push(format!("modes:{primary}:{secondary}"));
    }

    fn apply_sweep_bounds(&mut self, update: bool) {
        self.events.push(format!("bounds:{update}"));
    }

    fn acquisition_can_continue(&mut self) -> bool {
        self.events.push("can-continue".into());
        match self.behavior {
            WorkerBehavior::Blocked => false,
            WorkerBehavior::Ready { can_continue, .. } => can_continue,
        }
    }

    fn stop_acquisition(&mut self) {
        self.events.push("stop".into());
    }
}

#[derive(Default)]
struct AdvanceHost(Vec<String>);

impl DcSweepAdvanceHost for AdvanceHost {
    fn stop_acquisition(&mut self) {
        self.0.push("stop".into());
    }

    fn append_sweep_point(&mut self, request: DcSweepPointRequest<'_>) {
        self.0.push(format!(
            "append:{}:{}:{}",
            request.value, request.unit, request.create_series
        ));
    }

    fn set_series_point_count(&mut self, count: u32) {
        self.0.push(format!("count:{count}"));
    }

    fn apply_next_fixed_source(&mut self, value: f64) {
        self.0.push(format!("fixed:{value}"));
    }

    fn apply_next_sweep_source(&mut self, interval_per_point: f64) {
        self.0.push(format!("sweep:{interval_per_point}"));
    }

    fn register_generator_callback(&mut self, message_code: u16) {
        self.0.push(format!("callback:{message_code}"));
    }

    fn start_generator(&mut self) {
        self.0.push("start".into());
    }
}

struct StopHost {
    events: Vec<&'static str>,
    generator_available: bool,
}

impl DcAcquisitionStopHost for StopHost {
    fn detach_generator_callback(&mut self) {
        self.events.push("detach-callback");
    }

    fn function_generator_available(&mut self) -> bool {
        self.events.push("find-generator");
        self.generator_available
    }

    fn stop_generator(&mut self) {
        self.events.push("stop-generator");
    }

    fn stop_measurement_controller(&mut self) {
        self.events.push("stop-measurement");
    }

    fn refresh_recording_mode_status(&mut self) {
        self.events.push("refresh-status");
    }

    fn set_data_controls_enabled(&mut self, enabled: bool) {
        assert!(enabled);
        self.events.push("enable-data");
    }
}

impl DcSensitivityHost for SensitivityHost {
    fn select_controller_channel(&mut self, channel_index: usize) {
        self.events.push(format!("select:{channel_index}"));
    }

    fn normalize_controller_sensitivity(
        &mut self,
        channel_index: usize,
        sensitivity_index: u8,
    ) -> NormalizedSensitivity {
        self.events
            .push(format!("normalize:{channel_index}:{sensitivity_index}"));
        self.normalized
    }
}

struct AutoRangeHost {
    ranges: Vec<DcCurveRange>,
    events: Vec<String>,
}

impl DcAutoRangeHost for AutoRangeHost {
    fn read_curve_range(
        &mut self,
        curve_index: usize,
        volts_per_division_mode: bool,
    ) -> DcCurveRange {
        self.events
            .push(format!("read:{curve_index}:{volts_per_division_mode}"));
        self.ranges[curve_index]
    }

    fn normalize_auto_sensitivity(
        &mut self,
        axis: DcAutoRangeAxis,
        candidate: f64,
    ) -> NormalizedSensitivity {
        self.events.push(format!("normalize:{axis:?}:{candidate}"));
        NormalizedSensitivity {
            index: match axis {
                DcAutoRangeAxis::Vertical(0) => 10,
                DcAutoRangeAxis::Vertical(_) => 12,
                DcAutoRangeAxis::Horizontal => 99,
            },
            value: candidate * 2.0,
        }
    }

    fn set_selected_y_controls(&mut self, sensitivity: f64, position: f64) {
        self.events.push(format!("y:{sensitivity}:{position}"));
    }

    fn set_horizontal_controls(&mut self, sensitivity: f64, position: f64) {
        self.events.push(format!("x:{sensitivity}:{position}"));
    }

    fn apply_plot_range(&mut self, update: bool) {
        self.events.push(format!("plot:{update}"));
    }

    fn restore_display_selector(&mut self) {
        self.events.push("selector".into());
    }

    fn refresh_curves(&mut self, update_data: bool, redraw: bool) {
        self.events.push(format!("refresh:{update_data}:{redraw}"));
    }
}

struct ToggleHost {
    events: Vec<String>,
    detach_changed: bool,
}

#[derive(Default)]
struct SweepAmplitudeHost(Vec<String>);

impl SweepAmplitudeEditorHost for SweepAmplitudeHost {
    fn set_sweep_amplitude_enabled(&mut self, enabled: bool) {
        self.0.push(format!("enabled:{enabled}"));
    }

    fn set_sweep_amplitude(&mut self, value: f64) {
        self.0.push(format!("value:{value}"));
    }
}

#[derive(Default)]
struct SweepUnitHost(Vec<&'static str>);

impl SweepAmplitudeUnitHost for SweepUnitHost {
    fn set_sweep_amplitude_unit(&mut self, unit: &'static str) {
        self.0.push(unit);
    }
}

impl DcChannelToggleHost for ToggleHost {
    fn synchronize_controller(&mut self, index: usize, enabled: bool) {
        self.events.push(format!("sync:{index}:{enabled}"));
    }

    fn attach_channel(&mut self, channel: &mut DcAnalyzerChannel) {
        self.events.push(format!("attach:{}", channel.id.0));
    }

    fn detach_channel(&mut self, channel: &mut DcAnalyzerChannel) -> bool {
        self.events.push(format!("detach:{}", channel.id.0));
        self.detach_changed
    }

    fn redraw_after_detach(&mut self, graph_changed: bool) {
        self.events.push(format!("redraw:{graph_changed}"));
    }
}

impl DcSweepAxisHost for SweepHost {
    fn set_sweep_bound(&mut self, index: usize, value: f64) {
        self.bounds.push((index, value));
    }

    fn redraw(&mut self, update: bool) {
        self.redraws.push(update);
    }
}

impl DcAnalyzerPlotHost for PlotHost {
    fn attach_y_trace(&mut self, request: AttachYTraceRequest) -> PlotAttachmentId {
        self.requests.push(request);
        PlotAttachmentId(41)
    }
}

struct MeasurementHost {
    result: DcMeasurementResult,
    events: Vec<String>,
    requests: Vec<(Vec<MeasurementDescriptorId>, MeasurementRecordingMode, bool)>,
    message_blocked: bool,
    reposted: Vec<GeneratorNotification>,
    erase_message_current: bool,
}

impl DcMeasurementUpdateHost for MeasurementHost {
    fn read_result(&mut self, request: DcMeasurementRequest<'_>) -> DcMeasurementResult {
        self.requests.push((
            request.descriptors.to_vec(),
            request.recording_mode,
            request.reset,
        ));
        self.events.push("read".to_owned());
        self.result.clone()
    }

    fn refresh_source_state(&mut self) {
        self.events.push("refresh".to_owned());
    }

    fn show_status(&mut self, status: &str) {
        self.events.push(format!("status:{status}"));
    }

    fn stop_acquisition(&mut self) {
        self.events.push("stop".to_owned());
    }

    fn process_enabled_channels(&mut self, result: &DcMeasurementResult) {
        self.events.push(format!("process:{}", result.payload_id));
    }
}

impl DcAcquisitionCallbackHost for MeasurementHost {
    fn message_is_blocked(&mut self, _notification: GeneratorNotification) -> bool {
        self.message_blocked
    }

    fn handle_immediate_notification(&mut self) {
        self.events.push("immediate".to_owned());
    }

    fn repost_notification(&mut self, notification: GeneratorNotification) {
        self.events.push("repost".to_owned());
        self.reposted.push(notification);
    }
}

impl DcMeasurementEraseWorkerHost for MeasurementHost {
    fn erase_message_is_current(&mut self, message: DcMeasurementEraseMessage) -> bool {
        self.events
            .push(format!("erase-current:{}:{}", message.code, message.token));
        self.erase_message_current
    }

    fn repost_erase(&mut self, message: DcMeasurementEraseMessage, delay: Duration) {
        self.events.push(format!(
            "erase-repost:{}:{}:{}",
            message.code,
            message.token,
            delay.as_millis()
        ));
    }

    fn cancel_status_display(&mut self) {
        self.events.push("cancel-status".into());
    }

    fn remove_all_graph_curves(&mut self) {
        self.events.push("remove-all-curves".into());
    }

    fn update_active_graph(&mut self) {
        self.events.push("update-graph".into());
    }

    fn refresh_recording_mode_status(&mut self, mode: MeasurementRecordingMode) {
        self.events.push(format!("mode-status:{mode:?}"));
    }
}

fn channel() -> DcAnalyzerChannel {
    DcAnalyzerChannel {
        id: ChannelId(7),
        enabled: true,
        sensitivity_index: 4,
        sensitivity_count: 10,
        source_type_code: 0x60,
        primary_source: Some(TraceSource {
            id: TraceSourceId(10),
            active: false,
        }),
        secondary_source: Some(TraceSourceId(11)),
        subtraces: Vec::new(),
        selected_subtrace: 0,
        attributes: TraceAttributesId(12),
        color: Color::from_rgb(0.25, 0.5, 0.75),
        unit_per_division: 2.0,
        position: 1.5,
        attachment: None,
    }
}

fn measurement_state() -> DcMeasurementUpdateState {
    DcMeasurementUpdateState {
        acquisition: AcquisitionState::Active,
        engine: MeasurementEngineState::Ready,
        engine_kind: DcMeasurementEngineKind::ExpectedDc,
        callback_ready: true,
        callback_token: 23,
        update_phase: MeasurementUpdatePhase::Idle,
        reset_pending: true,
        stop_button_down: false,
        recording_mode: MeasurementRecordingMode::Rms,
        descriptors: vec![MeasurementDescriptorId(3), MeasurementDescriptorId(5)],
        last_status: None,
    }
}

fn acquisition_start_state() -> DcAcquisitionStartState {
    DcAcquisitionStartState {
        acquisition: AcquisitionState::Inactive,
        aborted: true,
        transient_curve: Some(DcCurveHandle(31)),
        data_controls: DcDataControlsState {
            load_enabled: true,
            save_enabled: true,
        },
        stop_button_down: false,
        primary_mode: 7,
        secondary_mode: 8,
        interval_per_point: 0.25,
        sources: vec![
            DcSweepSourceDescriptor {
                output_id: None,
                sweep_enabled: true,
            },
            DcSweepSourceDescriptor {
                output_id: Some(2),
                sweep_enabled: false,
            },
            DcSweepSourceDescriptor {
                output_id: Some(3),
                sweep_enabled: true,
            },
            DcSweepSourceDescriptor {
                output_id: Some(4),
                sweep_enabled: true,
            },
            DcSweepSourceDescriptor {
                output_id: Some(5),
                sweep_enabled: false,
            },
        ],
        selected_source: None,
    }
}

fn measurement_host(continue_acquisition: bool) -> MeasurementHost {
    MeasurementHost {
        result: DcMeasurementResult {
            source: NamedMeasurementValue {
                name: "V1".to_owned(),
                value: "1.2V".to_owned(),
            },
            channel: NamedMeasurementValue {
                name: "I1".to_owned(),
                value: "3mA".to_owned(),
            },
            payload_id: 17,
            continue_acquisition,
        },
        events: Vec::new(),
        requests: Vec::new(),
        message_blocked: false,
        reposted: Vec::new(),
        erase_message_current: true,
    }
}

#[test]
fn screen_paint_plan_clears_surface_and_invalidates_visible_overlay() {
    assert_eq!(
        plan_dc_screen_paint(305, 279, true),
        DcScreenPaintPlan {
            right: 304,
            bottom: 278,
            background_rgb: 0xFF_FF_FF,
            paint_plot: true,
            paint_readouts: true,
            invalidate_front_overlay: true,
        }
    );
    assert_eq!(plan_dc_screen_paint(0, 0, false).right, 0);
}

#[test]
fn dc_resize_scales_text_and_selects_available_plot_top() {
    assert_eq!(
        resize_dc_parameter_analyzer(DcResizeInput {
            ui_scale_percent: 150,
            header_height: None,
            compact_layout: false,
            reference_height: 20,
            plot_available: true,
        }),
        DcResizeLayout {
            scaled_text_metric: 6,
            plot_top: Some(24),
        }
    );
    assert_eq!(
        resize_dc_parameter_analyzer(DcResizeInput {
            ui_scale_percent: 100,
            header_height: Some(100),
            compact_layout: false,
            reference_height: 20,
            plot_available: true,
        })
        .plot_top,
        Some(246)
    );
    assert_eq!(
        resize_dc_parameter_analyzer(DcResizeInput {
            ui_scale_percent: 100,
            header_height: Some(80),
            compact_layout: true,
            reference_height: 20,
            plot_available: false,
        })
        .plot_top,
        None
    );
}

#[test]
fn form_hide_clears_visibility_without_releasing_analyzer_state() {
    let mut visible = true;
    let channel = channel();

    hide_dc_parameter_analyzer(&mut visible);

    assert!(!visible);
    assert_eq!(channel.id, ChannelId(7));
    assert!(channel.enabled);
}

#[test]
fn form_can_resize_uses_shared_measurement_window_constraints() {
    let policy = ResizePolicy {
        current_width: 800,
        reference_width: 900,
        layout_top: 600,
        plot_top: 100,
        preserve_aspect: true,
    };

    assert_eq!(
        can_resize_dc_parameter_analyzer(
            policy,
            ResizeRequest {
                width: 300,
                height: 1_200,
            },
            900,
        ),
        ResizeDecision {
            allowed: true,
            request: ResizeRequest {
                width: 600,
                height: 567,
            },
        }
    );
    assert!(
        !can_resize_dc_parameter_analyzer(
            policy,
            ResizeRequest {
                width: 800,
                height: 999,
            },
            900,
        )
        .allowed
    );
}

#[test]
fn screen_double_click_routes_supported_targets_and_preserves_no_op_guards() {
    let editable = ScreenDoubleClickInput {
        busy: false,
        plot_available: true,
        plot_locked: false,
        target: crate::xy_recorder::model::ScreenHitTarget::VerticalAxis,
    };

    assert_eq!(
        double_click_dc_parameter_surface(editable),
        ScreenDoubleClickAction::EditVerticalAxis
    );
    assert_eq!(
        double_click_dc_parameter_surface(ScreenDoubleClickInput {
            busy: true,
            ..editable
        }),
        ScreenDoubleClickAction::None
    );
    assert_eq!(
        double_click_dc_parameter_surface(ScreenDoubleClickInput {
            plot_locked: true,
            ..editable
        }),
        ScreenDoubleClickAction::None
    );
}

#[test]
fn screen_mouse_down_forwards_the_complete_pointer_input() {
    let input = ScreenMouseDownInput {
        button: PointerButton::Primary,
        double_click: false,
        shift: true,
        control: false,
        x: 41,
        y: 73,
    };
    let mut host = ScreenInteractionHost::default();

    press_dc_parameter_surface(input, &mut host);

    assert_eq!(host.down_events, vec![input]);
}

#[test]
fn screen_mouse_move_forwards_modifiers_buttons_and_signed_coordinates() {
    let input = ScreenMouseMoveInput {
        modifiers: PointerModifiers {
            shift: true,
            control: false,
            alt: true,
        },
        pressed_buttons: PressedPointerButtons {
            primary: true,
            secondary: false,
            middle: true,
        },
        x: -14,
        y: 93,
    };
    let mut host = ScreenInteractionHost::default();

    move_over_dc_parameter_surface(input, &mut host);

    assert_eq!(host.move_events, vec![input]);
}

#[test]
fn screen_mouse_up_forwards_release_to_the_shared_interaction_host() {
    let mut host = ScreenInteractionHost::default();

    release_dc_parameter_surface(&mut host);

    assert_eq!(host.releases, 1);
    assert!(host.down_events.is_empty());
    assert!(host.move_events.is_empty());
}

#[test]
fn recording_mode_change_rebuilds_state_and_restores_visible_auxiliary_window() {
    let mut host = RecordingModeChangeHost {
        events: Vec::new(),
        auxiliary_was_visible: true,
        auxiliary_available: true,
    };

    assert_eq!(
        change_dc_recording_mode(Some(MeasurementRecordingMode::Rms), &mut host),
        DcRecordingModeChangeOutcome::Applied {
            mode: MeasurementRecordingMode::Rms,
            auxiliary_window_restored: true,
        }
    );
    assert_eq!(
        host.events,
        vec![
            "close-auxiliary",
            "mode:1",
            "sources",
            "x-source",
            "y-channel",
            "sweep-bounds",
            "clear-overlays",
            "plot-source",
            "plot-layout",
            "reset-cursors",
            "ensure-auxiliary",
            "show-auxiliary",
            "position-auxiliary",
            "status:10",
        ]
    );
}

#[test]
fn recording_mode_change_ignores_empty_selection_and_skips_hidden_auxiliary_window() {
    let mut host = RecordingModeChangeHost {
        events: Vec::new(),
        auxiliary_was_visible: false,
        auxiliary_available: true,
    };

    assert_eq!(
        change_dc_recording_mode(None, &mut host),
        DcRecordingModeChangeOutcome::NoSelection
    );
    assert!(host.events.is_empty());

    assert_eq!(
        change_dc_recording_mode(Some(MeasurementRecordingMode::Momentary), &mut host),
        DcRecordingModeChangeOutcome::Applied {
            mode: MeasurementRecordingMode::Momentary,
            auxiliary_window_restored: false,
        }
    );
    assert!(!host.events.iter().any(|event| event == "ensure-auxiliary"));
    assert_eq!(host.events.last().map(String::as_str), Some("status:11"));
}

#[test]
fn recording_interval_up_accepts_controller_normalization_and_stops_at_maximum() {
    let mut state = DcRecordingIntervalState {
        index: 0,
        count: 3,
        value: 0.01,
    };
    let mut host = RecordingIntervalHost {
        normalized: Some(NormalizedRecordingInterval {
            index: 1,
            value: 0.1,
        }),
        ..RecordingIntervalHost::default()
    };

    assert_eq!(
        increase_dc_recording_interval(&mut state, &mut host),
        DcRecordingIntervalChangeOutcome::Updated
    );
    assert_eq!(state.index, 1);
    assert_close(state.value, 0.1);
    assert_eq!(host.requests, vec![(1, 0.01, true)]);
    assert_eq!(host.displayed, vec![0.1]);

    state.index = 2;
    assert_eq!(
        increase_dc_recording_interval(&mut state, &mut host),
        DcRecordingIntervalChangeOutcome::AtMaximum
    );
    assert_eq!(host.requests, vec![(1, 0.01, true)]);
    assert_eq!(host.displayed, vec![0.1]);
}

#[test]
fn recording_interval_down_accepts_controller_normalization_and_stops_at_zero() {
    let mut state = DcRecordingIntervalState {
        index: 2,
        count: 3,
        value: 1.0,
    };
    let mut host = RecordingIntervalHost {
        normalized: Some(NormalizedRecordingInterval {
            index: 1,
            value: 0.1,
        }),
        ..RecordingIntervalHost::default()
    };

    assert_eq!(
        decrease_dc_recording_interval(&mut state, &mut host),
        DcRecordingIntervalChangeOutcome::Updated
    );
    assert_eq!(state.index, 1);
    assert_close(state.value, 0.1);
    assert_eq!(host.requests, vec![(1, 1.0, true)]);
    assert_eq!(host.displayed, vec![0.1]);

    state.index = 0;
    assert_eq!(
        decrease_dc_recording_interval(&mut state, &mut host),
        DcRecordingIntervalChangeOutcome::AtMinimum
    );
    assert_eq!(host.requests, vec![(1, 1.0, true)]);
    assert_eq!(host.displayed, vec![0.1]);
}

#[test]
fn recording_interval_enter_parses_normalizes_and_consumes_only_enter() {
    let mut state = DcRecordingIntervalState {
        index: 1,
        count: 3,
        value: 0.1,
    };
    let mut host = RecordingIntervalHost {
        normalized: Some(NormalizedRecordingInterval {
            index: 2,
            value: 1.0,
        }),
        ..RecordingIntervalHost::default()
    };

    assert_eq!(
        apply_dc_recording_interval_key('x', "900m", &mut state, &mut host),
        Ok(DcRecordingIntervalKeyOutcome::IgnoredKey)
    );
    assert_eq!(
        apply_dc_recording_interval_key('\r', "900m", &mut state, &mut host),
        Ok(DcRecordingIntervalKeyOutcome::Applied)
    );
    assert_eq!(state.index, 2);
    assert_close(state.value, 1.0);
    assert_eq!(host.requests, vec![(1, 0.9, false)]);
    assert_eq!(host.displayed, vec![1.0]);

    assert!(apply_dc_recording_interval_key('\r', "invalid", &mut state, &mut host).is_err());
    assert_eq!(host.requests, vec![(1, 0.9, false)]);
}

#[test]
fn recording_interval_exit_uses_the_enter_commit_path() {
    let mut state = DcRecordingIntervalState {
        index: 0,
        count: 3,
        value: 0.01,
    };
    let mut host = RecordingIntervalHost {
        normalized: Some(NormalizedRecordingInterval {
            index: 1,
            value: 0.1,
        }),
        ..RecordingIntervalHost::default()
    };

    assert_eq!(
        apply_dc_recording_interval_exit("90m", &mut state, &mut host),
        Ok(DcRecordingIntervalKeyOutcome::Applied)
    );
    assert_eq!(state.index, 1);
    assert_close(state.value, 0.1);
    assert_eq!(host.requests, vec![(0, 0.09, false)]);
    assert_eq!(host.displayed, vec![0.1]);
}

#[test]
fn recording_interval_error_restores_the_controller_value_for_the_current_index() {
    let mut state = DcRecordingIntervalState {
        index: 1,
        count: 3,
        value: 0.1,
    };
    let mut host = RecordingIntervalHost {
        normalized: Some(NormalizedRecordingInterval {
            index: 1,
            value: 0.1,
        }),
        ..RecordingIntervalHost::default()
    };

    restore_dc_recording_interval_after_error(&mut state, &mut host);

    assert_eq!(state.index, 1);
    assert_close(state.value, 0.1);
    assert_eq!(host.requests, vec![(1, 0.1, false)]);
    assert_eq!(host.displayed, vec![0.1]);
}

#[test]
fn source_controller_prepares_idle_output_and_shows_hidden_generator() {
    let mut host = SweepSourceControllerHost {
        events: Vec::new(),
        available: true,
        sweep_running: false,
        visible: false,
    };
    let request = DcSweepSourceControllerRequest {
        output_id: 7,
        linear_sweep: true,
        instrument_type: 0x10,
        analyzer_top: 250,
    };

    assert_eq!(
        open_dc_sweep_source_controller(Some(request), &mut host),
        Ok(DcSweepSourceControllerOutcome::Ready {
            source_prepared: true,
            window_shown: true,
        })
    );
    assert_eq!(
        host.events,
        vec![
            "ensure",
            "output:7",
            "running",
            "prepare-dc-linear:true",
            "visible",
            "show",
            "top:170",
            "focus",
            "instrument:16",
            "output:7",
        ]
    );
}

#[test]
fn source_controller_preserves_running_visible_generator_and_reports_failures() {
    let request = DcSweepSourceControllerRequest {
        output_id: 3,
        linear_sweep: false,
        instrument_type: 0x10,
        analyzer_top: 40,
    };
    let mut host = SweepSourceControllerHost {
        events: Vec::new(),
        available: true,
        sweep_running: true,
        visible: true,
    };

    assert_eq!(
        open_dc_sweep_source_controller(Some(request), &mut host),
        Ok(DcSweepSourceControllerOutcome::Ready {
            source_prepared: false,
            window_shown: false,
        })
    );
    assert_eq!(
        host.events,
        vec![
            "ensure",
            "output:3",
            "running",
            "visible",
            "instrument:16",
            "output:3",
        ]
    );

    host.events.clear();
    host.available = false;
    assert_eq!(
        open_dc_sweep_source_controller(Some(request), &mut host),
        Ok(DcSweepSourceControllerOutcome::GeneratorUnavailable)
    );
    assert_eq!(host.events, vec!["ensure"]);

    host.events.clear();
    assert_eq!(
        open_dc_sweep_source_controller(None, &mut host),
        Err(DcSweepSourceControllerError::MissingSelectedSource)
    );
    assert!(host.events.is_empty());
}

#[test]
fn x_channel_mode_updates_source_and_horizontal_position_control_state() {
    let mut source = DcXSource {
        id: DcXSourceId(11),
        active: true,
        measurement_mode: 0,
        unit_kind: 1,
        sensitivity: 1.0,
        horizontal_position: 0.0,
    };
    let mut state = DcXChannelModeState {
        mode: DcXChannelMode::Constant,
        horizontal_position_controls_enabled: false,
    };

    assert_eq!(
        change_dc_x_channel_mode(
            Some(DcXChannelMode::LinearSweep),
            Some(&mut source),
            &mut state,
        ),
        DcXChannelModeChangeOutcome::Updated(DcXChannelMode::LinearSweep)
    );
    assert_eq!(source.measurement_mode, 1);
    assert!(state.horizontal_position_controls_enabled);

    assert_eq!(
        change_dc_x_channel_mode(
            Some(DcXChannelMode::Constant),
            Some(&mut source),
            &mut state,
        ),
        DcXChannelModeChangeOutcome::Updated(DcXChannelMode::Constant)
    );
    assert_eq!(source.measurement_mode, 0);
    assert!(!state.horizontal_position_controls_enabled);
}

#[test]
fn x_channel_mode_rejects_missing_selection_or_source_without_state_changes() {
    let mut state = DcXChannelModeState {
        mode: DcXChannelMode::LogarithmicSweep,
        horizontal_position_controls_enabled: true,
    };

    assert_eq!(
        change_dc_x_channel_mode(None, None, &mut state),
        DcXChannelModeChangeOutcome::NoSelection
    );
    assert_eq!(
        change_dc_x_channel_mode(Some(DcXChannelMode::Constant), None, &mut state),
        DcXChannelModeChangeOutcome::MissingSource
    );
    assert_eq!(state.mode, DcXChannelMode::LogarithmicSweep);
    assert!(state.horizontal_position_controls_enabled);
}

#[test]
fn primary_source_attachment_preserves_scale_position_style_and_flags() {
    let mut channel = channel();
    let mut host = PlotHost::default();
    let flags = TraceAttachFlags {
        first: true,
        second: false,
    };

    let outcome = attach_y_channel_trace(&mut channel, -0.5, flags, 99, &mut host);

    assert_eq!(
        outcome,
        AttachYChannelOutcome::Attached(PlotAttachmentId(41))
    );
    assert_eq!(
        channel.primary_source.as_ref().map(|source| source.active),
        Some(true)
    );
    assert_eq!(channel.secondary_source, None);
    assert_eq!(channel.attachment, Some(PlotAttachmentId(41)));
    assert_eq!(
        host.requests,
        vec![AttachYTraceRequest {
            channel: ChannelId(7),
            source: TraceSourceId(10),
            attributes: TraceAttributesId(12),
            color: Color::from_rgb(0.25, 0.5, 0.75),
            minimum: -10.0,
            maximum: 10.0,
            channel_position: 1.5,
            form_vertical_position: -0.5,
            flags,
            caller_context: 99,
        }]
    );
}

#[test]
fn selected_subtrace_is_attached_without_clearing_secondary_source() {
    let mut channel = channel();
    channel.subtraces = vec![TraceSourceId(20), TraceSourceId(21)];
    channel.selected_subtrace = 1;
    let mut host = PlotHost::default();

    let outcome = attach_y_channel_trace(
        &mut channel,
        0.0,
        TraceAttachFlags {
            first: false,
            second: true,
        },
        0,
        &mut host,
    );

    assert_eq!(
        outcome,
        AttachYChannelOutcome::Attached(PlotAttachmentId(41))
    );
    assert_eq!(host.requests[0].source, TraceSourceId(21));
    assert_eq!(channel.secondary_source, Some(TraceSourceId(11)));
}

#[test]
fn missing_primary_source_is_a_no_op() {
    let mut channel = channel();
    channel.primary_source = None;
    let mut host = PlotHost::default();

    let outcome = attach_y_channel_trace(
        &mut channel,
        0.0,
        TraceAttachFlags {
            first: false,
            second: false,
        },
        0,
        &mut host,
    );

    assert_eq!(outcome, AttachYChannelOutcome::MissingPrimarySource);
    assert!(host.requests.is_empty());
    assert_eq!(channel.attachment, None);
}

#[test]
fn ready_measurement_clears_transient_flags_before_processing_result() {
    let mut state = measurement_state();
    let mut host = measurement_host(true);

    let outcome = process_measurement_result(&mut state, &mut host);

    assert_eq!(outcome, DcMeasurementUpdateOutcome::Processed);
    assert_eq!(state.update_phase, MeasurementUpdatePhase::Idle);
    assert!(!state.reset_pending);
    assert_eq!(state.acquisition, AcquisitionState::Active);
    assert_eq!(state.last_status.as_deref(), Some("V1: 1.2V; I1: 3mA"));
    assert_eq!(
        host.requests,
        vec![(
            vec![MeasurementDescriptorId(3), MeasurementDescriptorId(5)],
            MeasurementRecordingMode::Rms,
            true,
        )]
    );
    assert_eq!(
        host.events,
        vec!["read", "refresh", "status:V1: 1.2V; I1: 3mA", "process:17",]
    );
}

#[test]
fn rejected_measurement_selects_stop_after_status_update() {
    let mut state = measurement_state();
    let mut host = measurement_host(false);

    let outcome = process_measurement_result(&mut state, &mut host);

    assert_eq!(outcome, DcMeasurementUpdateOutcome::Stopped);
    assert_eq!(state.acquisition, AcquisitionState::Inactive);
    assert!(state.stop_button_down);
    assert_eq!(state.update_phase, MeasurementUpdatePhase::Idle);
    assert!(!state.reset_pending);
    assert_eq!(
        host.events,
        vec!["read", "refresh", "status:V1: 1.2V; I1: 3mA", "stop"]
    );
}

#[test]
fn inactive_or_unready_measurement_is_a_no_op() {
    let mut state = measurement_state();
    let mut host = measurement_host(true);
    state.acquisition = AcquisitionState::Inactive;
    assert_eq!(
        process_measurement_result(&mut state, &mut host),
        DcMeasurementUpdateOutcome::Inactive
    );

    state.acquisition = AcquisitionState::Active;
    state.engine = MeasurementEngineState::NotReady;
    assert_eq!(
        process_measurement_result(&mut state, &mut host),
        DcMeasurementUpdateOutcome::EngineNotReady
    );
    assert!(host.events.is_empty());
    assert!(state.reset_pending);
}

#[test]
fn callback_reposts_accepted_token_until_engine_callback_is_ready() {
    let mut state = measurement_state();
    state.callback_ready = false;
    let mut host = measurement_host(true);
    let notification = GeneratorNotification {
        token: 23,
        payload: Some(91),
        serialized: true,
    };

    let outcome = receive_generator_callback(&mut state, notification, &mut host);

    assert_eq!(outcome, AcquisitionCallbackOutcome::Reposted);
    assert_eq!(host.events, vec!["repost"]);
    assert_eq!(
        host.reposted,
        vec![GeneratorNotification {
            token: 23,
            payload: None,
            serialized: false,
        }]
    );
    assert!(state.reset_pending);
}

#[test]
fn ready_callback_uses_shared_measurement_result_processor() {
    let mut state = measurement_state();
    let mut host = measurement_host(true);
    let notification = GeneratorNotification {
        token: 23,
        payload: None,
        serialized: false,
    };

    let outcome = receive_generator_callback(&mut state, notification, &mut host);

    assert_eq!(
        outcome,
        AcquisitionCallbackOutcome::Result(DcMeasurementUpdateOutcome::Processed)
    );
    assert_eq!(
        host.events,
        vec!["read", "refresh", "status:V1: 1.2V; I1: 3mA", "process:17",]
    );
}

#[test]
fn callback_rejects_wrong_engine_blocked_message_and_stale_token() {
    let notification = GeneratorNotification {
        token: 23,
        payload: None,
        serialized: false,
    };

    let mut state = measurement_state();
    let mut host = measurement_host(true);
    state.engine_kind = DcMeasurementEngineKind::Other;
    assert_eq!(
        receive_generator_callback(&mut state, notification, &mut host),
        AcquisitionCallbackOutcome::Ignored
    );

    state.engine_kind = DcMeasurementEngineKind::ExpectedDc;
    host.message_blocked = true;
    assert_eq!(
        receive_generator_callback(&mut state, notification, &mut host),
        AcquisitionCallbackOutcome::Ignored
    );

    host.message_blocked = false;
    assert_eq!(
        receive_generator_callback(
            &mut state,
            GeneratorNotification {
                token: 24,
                ..notification
            },
            &mut host,
        ),
        AcquisitionCallbackOutcome::TokenRejected
    );
    assert!(host.events.is_empty());
}

#[test]
fn selected_channel_dispatch_requires_enabled_channel() {
    let mut channels = vec![channel()];
    let mut host = ChannelHost::default();

    assert_eq!(
        dispatch_selected_enabled_channel(&channels, None, true, &mut host),
        ChannelDispatchOutcome::NoSelection
    );
    channels[0].enabled = false;
    assert_eq!(
        dispatch_selected_enabled_channel(&channels, Some(0), true, &mut host),
        ChannelDispatchOutcome::Disabled
    );
    channels[0].enabled = true;
    assert_eq!(
        dispatch_selected_enabled_channel(&channels, Some(0), false, &mut host),
        ChannelDispatchOutcome::Dispatched
    );
    assert_eq!(
        host.0,
        vec![ChannelContinuationRequest {
            channel: ChannelId(7),
            initial: true,
            result_flag: false,
        }]
    );
}

#[test]
fn sweep_axis_supports_position_forward_and_centered_formulas() {
    let mut host = SweepHost::default();
    let forward = SweepAxisInput {
        mode: SweepAxisRangeMode::PositionForward,
        scale_per_division: 0.2,
        vertical_offset: 99.0,
        position_text: "100m".to_owned(),
    };

    assert_eq!(
        apply_sweep_axis_bounds(&forward, false, &mut host),
        Ok(SweepAxisBounds {
            lower: 0.1,
            upper: 2.1,
        })
    );
    assert_eq!(host.bounds, vec![(0, 0.1), (1, 2.1)]);
    assert_eq!(host.redraws, vec![false]);

    host = SweepHost::default();
    let centered = SweepAxisInput {
        mode: SweepAxisRangeMode::CenteredOnOffset,
        scale_per_division: 2.0,
        vertical_offset: 1.5,
        position_text: "ignored".to_owned(),
    };
    assert_eq!(
        apply_sweep_axis_bounds(&centered, true, &mut host),
        Ok(SweepAxisBounds {
            lower: -11.5,
            upper: 8.5,
        })
    );
    assert_eq!(host.bounds, vec![(0, -11.5), (1, 8.5)]);
    assert_eq!(host.redraws, vec![true]);
}

#[test]
fn invalid_forward_position_does_not_change_graph() {
    let mut host = SweepHost::default();
    let input = SweepAxisInput {
        mode: SweepAxisRangeMode::PositionForward,
        scale_per_division: 1.0,
        vertical_offset: 0.0,
        position_text: "invalid".to_owned(),
    };

    assert!(apply_sweep_axis_bounds(&input, true, &mut host).is_err());
    assert!(host.bounds.is_empty());
    assert!(host.redraws.is_empty());
}

#[test]
fn horizontal_position_enter_snaps_centered_offset_and_refreshes_bounds() {
    let mut state = DcHorizontalPositionState {
        mode: SweepAxisRangeMode::CenteredOnOffset,
        scale_per_division: 2.0,
        position: 0.0,
    };
    let mut host = SweepHost::default();

    assert_eq!(
        apply_horizontal_position_key('\r', "600m", &mut state, &mut host),
        Ok(HorizontalPositionKeyOutcome::Applied(SweepAxisBounds {
            lower: -10.5,
            upper: 9.5,
        }))
    );
    assert_close(state.position, 0.5);
    assert_eq!(host.bounds, vec![(0, -10.5), (1, 9.5)]);
    assert_eq!(host.redraws, vec![true]);
}

#[test]
fn horizontal_position_spin_end_applies_bounds_then_refreshes_curves() {
    let input = SweepAxisInput {
        mode: SweepAxisRangeMode::PositionForward,
        scale_per_division: 2.0,
        vertical_offset: 99.0,
        position_text: "500m".into(),
    };
    let mut host = SweepHost::default();

    assert_eq!(
        commit_horizontal_position_spin(&input, &mut host),
        Ok(SweepAxisBounds {
            lower: 0.5,
            upper: 20.5,
        })
    );
    assert_eq!(host.bounds, vec![(0, 0.5), (1, 20.5)]);
    assert_eq!(host.redraws, vec![true, false]);

    let invalid = SweepAxisInput {
        position_text: "bad".into(),
        ..input
    };
    host.bounds.clear();
    host.redraws.clear();
    assert!(commit_horizontal_position_spin(&invalid, &mut host).is_err());
    assert!(host.bounds.is_empty());
    assert!(host.redraws.is_empty());
}

#[test]
fn x_sensitivity_spin_end_stores_source_scale_then_commits_bounds() {
    let mut sources = vec![DcXSource {
        id: DcXSourceId(10),
        active: true,
        measurement_mode: 1,
        unit_kind: 0,
        sensitivity: 1.0,
        horizontal_position: 0.0,
    }];
    let input = SweepAxisInput {
        mode: SweepAxisRangeMode::CenteredOnOffset,
        scale_per_division: 2.0,
        vertical_offset: 0.5,
        position_text: "ignored".into(),
    };
    let mut host = SweepHost::default();

    assert_eq!(
        commit_x_sensitivity_spin(&mut sources, Some(0), &input, &mut host),
        Ok(DcXSensitivityCommitOutcome::Committed(SweepAxisBounds {
            lower: -10.5,
            upper: 9.5,
        }))
    );
    assert_close(sources[0].sensitivity, 2.0);
    assert_eq!(host.bounds, vec![(0, -10.5), (1, 9.5)]);
    assert_eq!(host.redraws, vec![true, false]);

    host.bounds.clear();
    host.redraws.clear();
    assert_eq!(
        commit_x_sensitivity_spin(&mut sources, None, &input, &mut host),
        Ok(DcXSensitivityCommitOutcome::NoSelection)
    );
    assert!(host.bounds.is_empty());
    assert!(host.redraws.is_empty());
}

#[test]
fn horizontal_position_down_snaps_and_updates_only_the_editor() {
    let mut state = DcHorizontalPositionState {
        mode: SweepAxisRangeMode::CenteredOnOffset,
        scale_per_division: 2.0,
        position: -0.6,
    };
    let mut host = HorizontalPositionEditorHost::default();

    assert_close(decrease_horizontal_position(&mut state, &mut host), -1.0);
    assert_close(state.position, -1.0);
    assert_eq!(host.0, vec![-1.0]);
}

#[test]
fn horizontal_position_up_uses_the_shared_snap_and_editor_update() {
    let mut state = DcHorizontalPositionState {
        mode: SweepAxisRangeMode::PositionForward,
        scale_per_division: 2.0,
        position: 0.6,
    };
    let mut host = HorizontalPositionEditorHost::default();

    assert_close(increase_horizontal_position(&mut state, &mut host), 1.0);
    assert_close(state.position, 1.0);
    assert_eq!(host.0, vec![1.0]);
}

#[test]
fn x_sensitivity_up_uses_fixed_time_and_selected_source_tables() {
    let mut host = XSensitivityHost {
        normalized: NormalizedSensitivity {
            index: 2,
            value: 5.0,
        },
        events: Vec::new(),
    };
    let mut state = DcXSensitivityState {
        mode: SweepAxisRangeMode::PositionForward,
        index: 15,
        scale_per_division: 0.1,
    };

    assert_eq!(
        increase_x_sensitivity(&mut state, None, &mut host),
        DcXSensitivityChangeOutcome::Updated
    );
    assert_eq!(state.index, 16);
    assert_close(state.scale_per_division, 0.1 * 10.0_f64.cbrt());
    assert_eq!(host.events.len(), 1);

    state.mode = SweepAxisRangeMode::CenteredOnOffset;
    state.index = 1;
    host.events.clear();
    assert_eq!(
        increase_x_sensitivity(&mut state, Some(4), &mut host),
        DcXSensitivityChangeOutcome::Updated
    );
    assert_eq!(state.index, 2);
    assert_close(state.scale_per_division, 5.0);
    assert_eq!(host.events, vec!["normalize:2", "edit:5"]);
}

#[test]
fn x_sensitivity_up_stops_at_limits_and_requires_a_source() {
    let mut host = XSensitivityHost {
        normalized: NormalizedSensitivity {
            index: 0,
            value: 1.0,
        },
        events: Vec::new(),
    };
    let mut state = DcXSensitivityState {
        mode: SweepAxisRangeMode::PositionForward,
        index: 29,
        scale_per_division: 1.0,
    };

    assert_eq!(
        increase_x_sensitivity(&mut state, None, &mut host),
        DcXSensitivityChangeOutcome::AtMaximum
    );
    state.mode = SweepAxisRangeMode::CenteredOnOffset;
    assert_eq!(
        increase_x_sensitivity(&mut state, None, &mut host),
        DcXSensitivityChangeOutcome::NoSource
    );
    assert!(host.events.is_empty());
}

#[test]
fn x_sensitivity_down_uses_fixed_and_controller_tables_and_stops_at_zero() {
    let mut host = XSensitivityHost {
        normalized: NormalizedSensitivity {
            index: 1,
            value: 2.0,
        },
        events: Vec::new(),
    };
    let mut state = DcXSensitivityState {
        mode: SweepAxisRangeMode::PositionForward,
        index: 16,
        scale_per_division: 1.0,
    };

    assert_eq!(
        decrease_x_sensitivity(&mut state, false, &mut host),
        DcXSensitivityChangeOutcome::Updated
    );
    assert_eq!(state.index, 15);
    assert_close(state.scale_per_division, 0.1);
    assert_eq!(host.events, vec!["edit:0.1"]);

    state.mode = SweepAxisRangeMode::CenteredOnOffset;
    state.index = 2;
    host.events.clear();
    assert_eq!(
        decrease_x_sensitivity(&mut state, true, &mut host),
        DcXSensitivityChangeOutcome::Updated
    );
    assert_eq!(state.index, 1);
    assert_close(state.scale_per_division, 2.0);
    assert_eq!(host.events, vec!["normalize:1", "edit:2"]);

    state.index = 0;
    host.events.clear();
    assert_eq!(
        decrease_x_sensitivity(&mut state, true, &mut host),
        DcXSensitivityChangeOutcome::AtMinimum
    );
    assert!(host.events.is_empty());
}

#[test]
fn horizontal_position_key_preserves_state_for_other_keys_and_invalid_enter() {
    let mut state = DcHorizontalPositionState {
        mode: SweepAxisRangeMode::PositionForward,
        scale_per_division: 2.0,
        position: 3.0,
    };
    let mut host = SweepHost::default();

    assert_eq!(
        apply_horizontal_position_key('x', "7", &mut state, &mut host),
        Ok(HorizontalPositionKeyOutcome::IgnoredKey)
    );
    assert!(apply_horizontal_position_key('\r', "bad", &mut state, &mut host).is_err());
    assert_close(state.position, 3.0);
    assert!(host.bounds.is_empty());
    assert!(host.redraws.is_empty());
}

#[test]
fn horizontal_position_exit_uses_enter_commit_path() {
    let mut state = DcHorizontalPositionState {
        mode: SweepAxisRangeMode::PositionForward,
        scale_per_division: 2.0,
        position: 0.0,
    };
    let mut host = SweepHost::default();

    assert_eq!(
        apply_horizontal_position_exit("600m", &mut state, &mut host),
        Ok(HorizontalPositionKeyOutcome::Applied(SweepAxisBounds {
            lower: 0.6,
            upper: 20.6,
        }))
    );
    assert_close(state.position, 0.5);
    assert_eq!(host.redraws, vec![true]);
}

#[test]
fn horizontal_position_error_restores_last_accepted_value_only() {
    let state = DcHorizontalPositionState {
        mode: SweepAxisRangeMode::CenteredOnOffset,
        scale_per_division: 2.0,
        position: -1.25,
    };
    let mut host = HorizontalPositionEditorHost::default();

    restore_horizontal_position_after_error(&state, &mut host);

    assert_eq!(host.0, vec![-1.25]);
}

#[test]
fn data_load_provider_is_an_explicit_no_op() {
    load_data_provider();
}

#[test]
fn form_show_prepares_window_before_restoring_configuration() {
    let mut host = ShowHost::default();

    show_dc_parameter_analyzer(&mut host);

    assert_eq!(host.0, vec!["prepare", "restore"]);
}

#[test]
fn form_create_initializes_alternate_model_and_restores_running_generator() {
    let mut host = CreationHost::default();

    let outcome = create_dc_parameter_analyzer(
        DcAnalyzerCreationConfig {
            model_kind: DcAnalyzerModelKind::Alternate,
            y_channel_count: 0,
            x_source_count: 2,
            measurement_count: 0,
            alternate_generator_was_running: true,
        },
        &mut host,
    );

    assert_eq!(
        outcome,
        DcAnalyzerCreationOutcome::Initialized(DcAnalyzerCreationState {
            setup_phase: DcAnalyzerSetupPhase::ControllerInitialized,
            timer_interval_ms: 24,
            analysis_mode_code: 0x10,
            message_mode_code: 0x0f,
            y_channel_count: 1,
            x_source_count: 2,
            measurement_count: 1,
            selected_y_channel: Some(0),
            selected_x_source: Some(0),
            selected_measurement: Some(0),
            acquisition: AcquisitionState::Inactive,
            stop_button_down: true,
            alternate_generator_restored: true,
        })
    );
    assert_eq!(
        host.0,
        vec![
            "bitmap:bmOsc",
            "shared",
            "controller:Alternate",
            "unit-caption",
            "start-endpoint",
            "plot",
            "restore-generator",
        ]
    );
}

#[test]
fn form_create_stops_after_common_setup_for_unsupported_model() {
    let mut host = CreationHost::default();

    let outcome = create_dc_parameter_analyzer(
        DcAnalyzerCreationConfig {
            model_kind: DcAnalyzerModelKind::Unsupported(3),
            y_channel_count: 4,
            x_source_count: 4,
            measurement_count: 4,
            alternate_generator_was_running: true,
        },
        &mut host,
    );

    let DcAnalyzerCreationOutcome::UnsupportedModel(state) = outcome else {
        panic!("unsupported model must stop initialization");
    };
    assert_eq!(state.setup_phase, DcAnalyzerSetupPhase::CommonInitialized);
    assert_eq!(state.timer_interval_ms, 24);
    assert_eq!(host.0, vec!["bitmap:bmOsc", "shared"]);
}

#[test]
fn form_close_saves_round_trips_generator_state_and_completes_in_order() {
    let mut host = CloseHost {
        events: Vec::new(),
        generator_sweep_state: Some(17),
    };

    close_dc_parameter_analyzer(&mut host);

    assert_eq!(
        host.events,
        vec![
            "save",
            "capture",
            "restore-generator",
            "close-generator",
            "complete"
        ]
    );
}

#[test]
fn form_close_skips_generator_work_when_no_generator_is_connected() {
    let mut host = CloseHost {
        events: Vec::new(),
        generator_sweep_state: None,
    };

    close_dc_parameter_analyzer(&mut host);

    assert_eq!(host.events, vec!["save", "capture", "complete"]);
}

#[test]
fn form_destroy_releases_owned_resources_before_shared_cleanup() {
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut display_helper = Some(DropProbe {
        event: "display-helper",
        events: Rc::clone(&events),
    });
    let mut shared_resource = Some(DropProbe {
        event: "shared-resource",
        events: Rc::clone(&events),
    });
    let mut host = DestroyHost(Rc::clone(&events));

    destroy_dc_parameter_analyzer(&mut display_helper, &mut shared_resource, &mut host);

    assert!(display_helper.is_none());
    assert!(shared_resource.is_none());
    assert_eq!(
        *events.borrow(),
        vec!["display-helper", "shared-resource", "complete"]
    );
}

#[test]
fn start_click_queues_serialized_worker_message_only_while_idle() {
    let mut host = StartHost::default();

    assert_eq!(
        request_dc_acquisition_start(AcquisitionState::Inactive, &mut host),
        DcAcquisitionStartOutcome::Queued
    );
    assert_eq!(host.0, vec![DC_ACQUISITION_START_MESSAGE]);
    assert_eq!(
        request_dc_acquisition_start(AcquisitionState::Active, &mut host),
        DcAcquisitionStartOutcome::AlreadyActive
    );
    assert_eq!(host.0, vec![DC_ACQUISITION_START_MESSAGE]);
}

#[test]
fn erase_click_queues_serialized_measurement_erase_message() {
    let mut host = EraseHost::default();

    request_dc_measurement_erase(&mut host);

    assert_eq!(host.0, vec![DC_MEASUREMENT_ERASE_MESSAGE]);
}

#[test]
fn erase_worker_reposts_busy_update_without_changing_measurement_state() {
    let mut state = measurement_state();
    state.update_phase = MeasurementUpdatePhase::Busy;
    let original = state.clone();
    let message = DcMeasurementEraseMessage {
        code: DC_MEASUREMENT_ERASE_MESSAGE,
        token: 51,
    };
    let mut host = measurement_host(true);

    assert_eq!(
        execute_dc_measurement_erase(&mut state, message, &mut host),
        DcMeasurementEraseOutcome::Reposted
    );
    assert_eq!(state, original);
    assert_eq!(
        host.events,
        vec!["erase-current:1337:51", "erase-repost:1337:51:100"]
    );
}

#[test]
fn erase_worker_clears_all_curves_and_consumes_reset_during_active_step() {
    let mut state = measurement_state();
    state.reset_pending = false;
    let message = DcMeasurementEraseMessage {
        code: DC_MEASUREMENT_ERASE_MESSAGE,
        token: 51,
    };
    let mut host = measurement_host(true);

    assert_eq!(
        execute_dc_measurement_erase(&mut state, message, &mut host),
        DcMeasurementEraseOutcome::Erased(DcMeasurementUpdateOutcome::Processed)
    );
    assert!(!state.reset_pending);
    assert!(host.requests[0].2);
    assert_eq!(
        &host.events[..4],
        [
            "erase-current:1337:51",
            "cancel-status",
            "remove-all-curves",
            "update-graph"
        ]
    );
    assert_eq!(
        host.events.last().map(String::as_str),
        Some("mode-status:Rms")
    );
}

#[test]
fn acquisition_worker_reposts_blocked_preflight_without_committing_state() {
    let mut state = acquisition_start_state();
    let original = state.clone();
    let message = DcAcquisitionStartMessage {
        code: DC_ACQUISITION_START_MESSAGE,
        token: 41,
    };
    let mut host = WorkerHost {
        events: Vec::new(),
        current: true,
        behavior: WorkerBehavior::Blocked,
    };

    assert_eq!(
        execute_dc_acquisition_start(&mut state, message, &mut host),
        DcAcquisitionWorkerOutcome::Reposted
    );
    assert_eq!(state, original);
    assert_eq!(
        host.events,
        vec!["current:1336:41", "preflight", "repost:1336:41:100"]
    );
}

#[test]
fn acquisition_worker_prepares_first_sweep_source_and_commits_ui_state() {
    let mut state = acquisition_start_state();
    let message = DcAcquisitionStartMessage {
        code: DC_ACQUISITION_START_MESSAGE,
        token: 41,
    };
    let mut host = WorkerHost {
        events: Vec::new(),
        current: true,
        behavior: WorkerBehavior::Ready {
            generator: true,
            can_continue: true,
        },
    };

    assert_eq!(
        execute_dc_acquisition_start(&mut state, message, &mut host),
        DcAcquisitionWorkerOutcome::Started {
            generator_started: true
        }
    );
    assert_eq!(state.acquisition, AcquisitionState::Active);
    assert!(!state.aborted);
    assert_eq!(state.transient_curve, None);
    assert!(!state.data_controls.load_enabled);
    assert!(!state.data_controls.save_enabled);
    assert_eq!(state.selected_source, Some(2));
    assert_eq!(
        host.events,
        vec![
            "current:1336:41",
            "preflight",
            "ensure-generator",
            "fixed:1:2",
            "fixed:4:5",
            "sweep:2:3:0.25",
            "callback:1327",
            "start-generator",
            "controls:false",
            "graph:false",
            "modes:7:8",
            "bounds:true",
            "can-continue"
        ]
    );
}

#[test]
fn acquisition_worker_commits_then_stops_without_a_valid_sweep_source() {
    let mut state = acquisition_start_state();
    state.sources.retain(|source| !source.sweep_enabled);
    let message = DcAcquisitionStartMessage {
        code: DC_ACQUISITION_START_MESSAGE,
        token: 41,
    };
    let mut host = WorkerHost {
        events: Vec::new(),
        current: true,
        behavior: WorkerBehavior::Ready {
            generator: false,
            can_continue: false,
        },
    };

    assert_eq!(
        execute_dc_acquisition_start(&mut state, message, &mut host),
        DcAcquisitionWorkerOutcome::StartedThenStopped {
            generator_started: false
        }
    );
    assert_eq!(state.acquisition, AcquisitionState::Active);
    assert!(state.stop_button_down);
    assert_eq!(state.selected_source, None);
    assert_eq!(host.events.last().map(String::as_str), Some("stop"));
}

#[test]
fn sweep_advance_appends_current_point_then_starts_next_value() {
    let mut state = DcSweepProgressState {
        current_value: 1.5,
        step: 0.25,
        remaining_points: 3,
        series_point_count: 4,
        series_initialized: false,
        sweep_unit: "V".into(),
        interval_per_point: 0.1,
        stop_button_down: false,
    };
    let mut host = AdvanceHost::default();

    assert_eq!(
        advance_dc_parameter_sweep(&mut state, &mut host),
        DcSweepAdvanceOutcome::Advanced {
            remaining_points: 2
        }
    );
    assert_close(state.current_value, 1.75);
    assert_eq!(state.series_point_count, 5);
    assert!(state.series_initialized);
    assert_eq!(
        host.0,
        vec![
            "append:1.5:V:true",
            "count:5",
            "fixed:1.75",
            "sweep:0.1",
            "callback:1327",
            "start"
        ]
    );
}

#[test]
fn sweep_advance_selects_stop_when_no_point_remains() {
    let mut state = DcSweepProgressState {
        current_value: 1.5,
        step: 0.25,
        remaining_points: 0,
        series_point_count: 4,
        series_initialized: true,
        sweep_unit: "A".into(),
        interval_per_point: 0.1,
        stop_button_down: false,
    };
    let mut host = AdvanceHost::default();

    assert_eq!(
        advance_dc_parameter_sweep(&mut state, &mut host),
        DcSweepAdvanceOutcome::Stopped
    );
    assert!(state.stop_button_down);
    assert_close(state.current_value, 1.5);
    assert_eq!(host.0, vec!["stop"]);
}

#[test]
fn acquisition_stop_detaches_stops_and_retains_fallback_in_order() {
    let mut state = DcAcquisitionStopState {
        acquisition: AcquisitionState::Active,
        aborted: false,
        stop_button_down: false,
        data_controls: DcDataControlsState {
            load_enabled: false,
            save_enabled: false,
        },
        form_is_closing: false,
        current_result: None,
        fallback_result: Some(DcCurveHandle(71)),
    };
    let mut host = StopHost {
        events: Vec::new(),
        generator_available: true,
    };

    assert_eq!(
        stop_dc_parameter_acquisition(&mut state, &mut host),
        DcAcquisitionStopOutcome {
            generator_stopped: true,
            fallback_retained: true,
        }
    );
    assert_eq!(state.acquisition, AcquisitionState::Inactive);
    assert!(state.aborted);
    assert!(state.stop_button_down);
    assert_eq!(state.current_result, Some(DcCurveHandle(71)));
    assert!(state.data_controls.load_enabled);
    assert!(state.data_controls.save_enabled);
    assert_eq!(
        host.events,
        vec![
            "detach-callback",
            "find-generator",
            "stop-generator",
            "stop-measurement",
            "refresh-status",
            "enable-data"
        ]
    );
}

#[test]
fn inactive_acquisition_preserves_current_result_without_generator_lookup() {
    let mut state = DcAcquisitionStopState {
        acquisition: AcquisitionState::Inactive,
        aborted: false,
        stop_button_down: false,
        data_controls: DcDataControlsState {
            load_enabled: false,
            save_enabled: false,
        },
        form_is_closing: false,
        current_result: Some(DcCurveHandle(72)),
        fallback_result: Some(DcCurveHandle(71)),
    };
    let mut host = StopHost {
        events: Vec::new(),
        generator_available: true,
    };

    assert_eq!(
        stop_dc_parameter_acquisition(&mut state, &mut host),
        DcAcquisitionStopOutcome {
            generator_stopped: false,
            fallback_retained: false,
        }
    );
    assert_eq!(state.current_result, Some(DcCurveHandle(72)));
    assert_eq!(
        host.events,
        vec![
            "detach-callback",
            "stop-measurement",
            "refresh-status",
            "enable-data"
        ]
    );
}

#[test]
fn completed_curve_export_registers_mode_and_moves_ownership() {
    let mut state = DcCurveExportState {
        acquisition: AcquisitionState::Inactive,
        sweep_mode: SweepAxisRangeMode::CenteredOnOffset,
        completed_curve: Some(DcCurveHandle(29)),
    };
    let mut host = ExportHost::default();

    assert_eq!(
        take_completed_curve_for_export(&mut state, &mut host),
        Some(DcCurveHandle(29))
    );
    assert_eq!(host.0, vec![(0x0f, DcCurveHandle(29))]);
    assert_eq!(state.completed_curve, None);
}

#[test]
fn completed_curve_export_waits_for_inactive_acquisition() {
    let mut state = DcCurveExportState {
        acquisition: AcquisitionState::Active,
        sweep_mode: SweepAxisRangeMode::PositionForward,
        completed_curve: Some(DcCurveHandle(29)),
    };
    let mut host = ExportHost::default();

    assert_eq!(take_completed_curve_for_export(&mut state, &mut host), None);
    assert_eq!(state.completed_curve, Some(DcCurveHandle(29)));
    assert!(host.0.is_empty());
}

#[test]
fn data_save_publishes_completed_curve_to_memory_and_consumes_it() {
    let mut state = DcCurveExportState {
        acquisition: AcquisitionState::Inactive,
        sweep_mode: SweepAxisRangeMode::PositionForward,
        completed_curve: Some(DcCurveHandle(42)),
    };
    let mut host = DataSaveHost::default();

    assert_eq!(
        save_dc_measurement_data(&mut state, &mut host),
        DcDataSaveOutcome::Published(DcCurveHandle(42))
    );
    assert_eq!(state.completed_curve, None);
    assert_eq!(
        host.0,
        vec![
            "register:11:42",
            "install:42",
            "clear-nested",
            "writer:Primary",
            "writer:Secondary",
        ]
    );
}

#[test]
fn data_save_does_nothing_during_acquisition_or_without_a_curve() {
    let mut state = DcCurveExportState {
        acquisition: AcquisitionState::Active,
        sweep_mode: SweepAxisRangeMode::CenteredOnOffset,
        completed_curve: Some(DcCurveHandle(42)),
    };
    let mut host = DataSaveHost::default();

    assert_eq!(
        save_dc_measurement_data(&mut state, &mut host),
        DcDataSaveOutcome::NoCompletedCurve
    );
    assert_eq!(state.completed_curve, Some(DcCurveHandle(42)));
    assert!(host.0.is_empty());

    state.acquisition = AcquisitionState::Inactive;
    state.completed_curve = None;
    assert_eq!(
        save_dc_measurement_data(&mut state, &mut host),
        DcDataSaveOutcome::NoCompletedCurve
    );
    assert!(host.0.is_empty());
}

#[test]
fn y_channel_selection_updates_controller_editors_and_on_state_in_order() {
    let mut channels = vec![channel()];
    channels[0].enabled = false;
    let mut state = DcChannelSelectionState {
        selected_channel: None,
        displayed_unit_per_division: 0.0,
        displayed_position: 0.0,
        on_button_down: false,
    };
    let mut host = SelectionHost::default();

    assert!(!select_y_channel(
        &mut channels,
        &mut state,
        None,
        &mut host
    ));
    assert!(select_y_channel(
        &mut channels,
        &mut state,
        Some(0),
        &mut host
    ));

    assert_eq!(state.selected_channel, Some(0));
    assert_close(state.displayed_unit_per_division, 2.0);
    assert_close(state.displayed_position, 1.5);
    assert!(state.on_button_down);
    assert!(channels[0].enabled);
    assert_eq!(host.0, vec!["select:0", "sensitivity:4", "toggle:0:true"]);
}

#[test]
fn sensitivity_down_uses_controller_or_shared_logarithmic_scale() {
    let mut channels = vec![channel()];
    let mut selection = DcChannelSelectionState {
        selected_channel: Some(0),
        displayed_unit_per_division: 0.0,
        displayed_position: 0.0,
        on_button_down: true,
    };
    let mut host = SensitivityHost {
        events: Vec::new(),
        normalized: NormalizedSensitivity {
            index: 3,
            value: 0.5,
        },
    };

    assert_eq!(
        decrease_y_sensitivity(&mut channels, &mut selection, &mut host),
        SensitivityChangeOutcome::Updated
    );
    assert_eq!(channels[0].sensitivity_index, 3);
    assert_close(channels[0].unit_per_division, 0.5);
    assert_close(selection.displayed_unit_per_division, 0.5);
    assert_eq!(host.events, vec!["select:0", "normalize:0:3"]);

    channels[0].source_type_code = 0x64;
    host.events.clear();
    assert_eq!(
        decrease_y_sensitivity(&mut channels, &mut selection, &mut host),
        SensitivityChangeOutcome::Updated
    );
    assert_eq!(channels[0].sensitivity_index, 2);
    assert_close(channels[0].unit_per_division, 0.01);
    assert_eq!(host.events, vec!["select:0"]);
}

#[test]
fn sensitivity_down_stops_at_zero_without_controller_calls() {
    let mut channels = vec![channel()];
    channels[0].sensitivity_index = 0;
    let mut selection = DcChannelSelectionState {
        selected_channel: Some(0),
        displayed_unit_per_division: 2.0,
        displayed_position: 0.0,
        on_button_down: true,
    };
    let mut host = SensitivityHost {
        events: Vec::new(),
        normalized: NormalizedSensitivity {
            index: 0,
            value: 2.0,
        },
    };

    assert_eq!(
        decrease_y_sensitivity(&mut channels, &mut selection, &mut host),
        SensitivityChangeOutcome::AtMinimum
    );
    assert!(host.events.is_empty());
}

#[test]
fn sensitivity_up_uses_controller_or_shared_logarithmic_scale() {
    let mut channels = vec![channel()];
    let mut selection = DcChannelSelectionState {
        selected_channel: Some(0),
        displayed_unit_per_division: 0.0,
        displayed_position: 0.0,
        on_button_down: true,
    };
    let mut host = SensitivityHost {
        events: Vec::new(),
        normalized: NormalizedSensitivity {
            index: 5,
            value: 5.0,
        },
    };

    assert_eq!(
        increase_y_sensitivity(&mut channels, &mut selection, &mut host),
        SensitivityChangeOutcome::Updated
    );
    assert_eq!(channels[0].sensitivity_index, 5);
    assert_close(channels[0].unit_per_division, 5.0);
    assert_close(selection.displayed_unit_per_division, 5.0);
    assert_eq!(host.events, vec!["select:0", "normalize:0:5"]);

    channels[0].source_type_code = 0x66;
    host.events.clear();
    assert_eq!(
        increase_y_sensitivity(&mut channels, &mut selection, &mut host),
        SensitivityChangeOutcome::Updated
    );
    assert_eq!(channels[0].sensitivity_index, 6);
    assert_close(channels[0].unit_per_division, 0.215_443_469_003_188_4);
    assert_eq!(host.events, vec!["select:0"]);
}

#[test]
fn sensitivity_up_stops_at_final_index_without_controller_calls() {
    let mut channels = vec![channel()];
    channels[0].sensitivity_index = 9;
    let mut selection = DcChannelSelectionState {
        selected_channel: Some(0),
        displayed_unit_per_division: 2.0,
        displayed_position: 0.0,
        on_button_down: true,
    };
    let mut host = SensitivityHost {
        events: Vec::new(),
        normalized: NormalizedSensitivity {
            index: 9,
            value: 2.0,
        },
    };

    assert_eq!(
        increase_y_sensitivity(&mut channels, &mut selection, &mut host),
        SensitivityChangeOutcome::AtMaximum
    );
    assert!(host.events.is_empty());
}

#[test]
fn sensitivity_end_applies_all_subtrace_bounds_then_resets_and_redraws() {
    let mut channels = vec![channel()];
    channels[0].unit_per_division = 0.2;
    channels[0].subtraces = vec![TraceSourceId(20), TraceSourceId(21)];
    let mut host = SensitivityCommitHost::default();

    assert_eq!(
        commit_y_sensitivity(&channels, Some(0), &mut host),
        SensitivityCommitOutcome::Committed { source_count: 2 }
    );
    assert_eq!(host.requests.len(), 2);
    assert_eq!(host.requests[0].source, TraceSourceId(20));
    assert_close(host.requests[0].lower, -1.0);
    assert_close(host.requests[0].upper, 1.0);
    assert_eq!(host.requests[1].source, TraceSourceId(21));
    assert_eq!(host.events, vec!["reset-axis", "redraw"]);

    assert_eq!(
        commit_y_sensitivity(&channels, None, &mut host),
        SensitivityCommitOutcome::NoSelection
    );
    assert_eq!(host.events, vec!["reset-axis", "redraw"]);
}

#[test]
fn cursor_left_press_filters_button_and_starts_delayed_repeat_before_move() {
    let mut state = DcCursorRepeatState::default();
    let mut host = CursorMoveHost::default();

    assert_eq!(
        start_cursor_left_move(false, &mut state, &mut host),
        DcCursorMoveStartOutcome::IgnoredButton
    );
    assert_eq!(state, DcCursorRepeatState::default());
    assert!(host.0.is_empty());

    assert_eq!(
        start_cursor_left_move(true, &mut state, &mut host),
        DcCursorMoveStartOutcome::Started
    );
    assert_eq!(
        state,
        DcCursorRepeatState {
            direction: Some(DcCursorMoveDirection::Left),
            step: 1,
            delay: Duration::from_millis(300),
        }
    );
    assert_eq!(host.0, vec!["schedule:1329:300", "move:Left:1"]);
}

#[test]
fn cursor_right_press_uses_shared_repeat_contract() {
    let mut state = DcCursorRepeatState::default();
    let mut host = CursorMoveHost::default();

    assert_eq!(
        start_cursor_right_move(true, &mut state, &mut host),
        DcCursorMoveStartOutcome::Started
    );
    assert_eq!(state.direction, Some(DcCursorMoveDirection::Right));
    assert_eq!(state.step, 1);
    assert_eq!(state.delay, Duration::from_millis(300));
    assert_eq!(host.0, vec!["schedule:1329:300", "move:Right:1"]);
}

#[test]
fn cursor_right_release_cancels_repeat_messages_before_finishing_move() {
    let mut state = DcCursorRepeatState {
        direction: Some(DcCursorMoveDirection::Right),
        step: 1,
        delay: Duration::from_millis(300),
    };
    let mut host = CursorReleaseHost::default();

    assert_eq!(
        end_cursor_right_move(false, &mut state, &mut host),
        DcCursorMoveEndOutcome::IgnoredButton
    );
    assert_eq!(state.direction, Some(DcCursorMoveDirection::Right));
    assert!(host.0.is_empty());

    assert_eq!(
        end_cursor_right_move(true, &mut state, &mut host),
        DcCursorMoveEndOutcome::Ended
    );
    assert_eq!(state, DcCursorRepeatState::default());
    assert_eq!(host.0, vec!["cancel:1329", "cancel:1330", "finish:Right"]);
}

#[test]
fn cursor_left_release_uses_shared_repeat_cancellation() {
    let mut state = DcCursorRepeatState {
        direction: Some(DcCursorMoveDirection::Left),
        step: 1,
        delay: Duration::from_millis(300),
    };
    let mut host = CursorReleaseHost::default();

    assert_eq!(
        end_cursor_left_move(true, &mut state, &mut host),
        DcCursorMoveEndOutcome::Ended
    );
    assert_eq!(state, DcCursorRepeatState::default());
    assert_eq!(host.0, vec!["cancel:1329", "cancel:1330", "finish:Left"]);
}

#[test]
fn previous_cursor_curve_advances_selected_cursor_and_wraps() {
    let mut state = DcCursorCurveState {
        route: DcControlRoute::Local,
        selected_cursor: Some(DcCursorSelection::A),
        plot_state_code: 5,
        curve_count: 3,
        cursor_a_curve: Some(2),
        cursor_b_curve: Some(1),
        cursor_a_active: true,
        cursor_b_active: true,
        readout_revision: 4,
    };
    let mut host = CursorCurveHost::default();

    assert_eq!(
        select_previous_cursor_curve(&mut state, &mut host),
        DcCursorCurveOutcome::Selected {
            cursor: DcCursorSelection::A,
            curve_index: 0,
        }
    );
    assert_eq!(state.cursor_a_curve, Some(0));
    assert_eq!(state.cursor_b_curve, Some(1));
    assert_eq!(state.readout_revision, 5);
    assert_eq!(host.0, vec!["replace:A:0", "refresh"]);

    state.plot_state_code = 3;
    assert_eq!(
        select_previous_cursor_curve(&mut state, &mut host),
        DcCursorCurveOutcome::RefreshedWithoutSelection
    );
    assert_eq!(state.cursor_a_curve, Some(0));
    assert_eq!(state.readout_revision, 6);
    assert_eq!(host.0.last().map(String::as_str), Some("refresh"));
}

#[test]
fn previous_cursor_curve_remote_route_has_no_local_update() {
    let mut state = DcCursorCurveState {
        route: DcControlRoute::Remote,
        selected_cursor: Some(DcCursorSelection::B),
        plot_state_code: 0,
        curve_count: 2,
        cursor_a_curve: Some(0),
        cursor_b_curve: Some(1),
        cursor_a_active: true,
        cursor_b_active: true,
        readout_revision: 7,
    };
    let original = state;
    let mut host = CursorCurveHost::default();

    assert_eq!(
        select_previous_cursor_curve(&mut state, &mut host),
        DcCursorCurveOutcome::RemoteQueued
    );
    assert_eq!(state, original);
    assert_eq!(host.0, vec!["remote:1339:1:100"]);
}

#[test]
fn next_cursor_curve_decrements_selected_b_cursor_and_wraps() {
    let mut state = DcCursorCurveState {
        route: DcControlRoute::Local,
        selected_cursor: Some(DcCursorSelection::B),
        plot_state_code: 6,
        curve_count: 3,
        cursor_a_curve: Some(1),
        cursor_b_curve: Some(0),
        cursor_a_active: true,
        cursor_b_active: true,
        readout_revision: 2,
    };
    let mut host = CursorCurveHost::default();

    assert_eq!(
        select_next_cursor_curve(&mut state, &mut host),
        DcCursorCurveOutcome::Selected {
            cursor: DcCursorSelection::B,
            curve_index: 2,
        }
    );
    assert_eq!(state.cursor_a_curve, Some(1));
    assert_eq!(state.cursor_b_curve, Some(2));
    assert_eq!(state.readout_revision, 3);
    assert_eq!(host.0, vec!["replace:B:2", "refresh"]);

    state.route = DcControlRoute::Remote;
    assert_eq!(
        select_next_cursor_curve(&mut state, &mut host),
        DcCursorCurveOutcome::RemoteQueued
    );
    assert_eq!(host.0.last().map(String::as_str), Some("remote:1339:0:100"));
}

#[test]
fn cursor_on_toggle_changes_only_selected_cursor_and_refreshes() {
    let mut state = DcCursorCurveState {
        route: DcControlRoute::Local,
        selected_cursor: Some(DcCursorSelection::B),
        plot_state_code: 0,
        curve_count: 2,
        cursor_a_curve: Some(0),
        cursor_b_curve: None,
        cursor_a_active: true,
        cursor_b_active: false,
        readout_revision: 1,
    };
    let mut host = CursorToggleHost::default();

    assert_eq!(
        set_selected_cursor_enabled(&mut state, true, &mut host),
        DcCursorToggleOutcome::Enabled(DcCursorSelection::B)
    );
    assert!(state.cursor_a_active);
    assert!(state.cursor_b_active);
    assert_eq!(host.0, vec!["create:B", "refresh"]);

    assert_eq!(
        set_selected_cursor_enabled(&mut state, true, &mut host),
        DcCursorToggleOutcome::Unchanged
    );
    assert_eq!(host.0.last().map(String::as_str), Some("refresh"));

    state.selected_cursor = None;
    assert_eq!(
        set_selected_cursor_enabled(&mut state, false, &mut host),
        DcCursorToggleOutcome::RefreshedWithoutSelection
    );
    assert_eq!(state.readout_revision, 4);
}

#[test]
fn cursor_on_toggle_remote_route_has_no_local_effect() {
    let mut state = DcCursorCurveState {
        route: DcControlRoute::Remote,
        selected_cursor: Some(DcCursorSelection::A),
        plot_state_code: 0,
        curve_count: 1,
        cursor_a_curve: Some(0),
        cursor_b_curve: None,
        cursor_a_active: false,
        cursor_b_active: false,
        readout_revision: 8,
    };
    let original = state;
    let mut host = CursorToggleHost::default();

    assert_eq!(
        set_selected_cursor_enabled(&mut state, true, &mut host),
        DcCursorToggleOutcome::RemoteQueued
    );
    assert_eq!(state, original);
    assert_eq!(host.0, vec!["remote:1338:true:100"]);
}

#[test]
fn cursor_a_selection_mirrors_active_state_without_cursor_work() {
    let mut state = DcCursorCurveState {
        route: DcControlRoute::Local,
        selected_cursor: Some(DcCursorSelection::B),
        plot_state_code: 0,
        curve_count: 1,
        cursor_a_curve: Some(0),
        cursor_b_curve: Some(0),
        cursor_a_active: true,
        cursor_b_active: false,
        readout_revision: 3,
    };
    let mut host = CursorSelectionHost::default();

    assert_eq!(
        select_cursor_a(&mut state, false, &mut host),
        DcCursorSelectionOutcome::NotSelected
    );
    assert_eq!(state.selected_cursor, Some(DcCursorSelection::B));
    assert!(host.0.is_empty());

    assert_eq!(
        select_cursor_a(&mut state, true, &mut host),
        DcCursorSelectionOutcome::Synchronized
    );
    assert_eq!(state.selected_cursor, Some(DcCursorSelection::A));
    assert_eq!(state.readout_revision, 3);
    assert_eq!(host.0, vec![true]);
}

#[test]
fn cursor_b_selection_mirrors_active_state_without_cursor_work() {
    let mut state = DcCursorCurveState {
        route: DcControlRoute::Local,
        selected_cursor: Some(DcCursorSelection::A),
        plot_state_code: 0,
        curve_count: 1,
        cursor_a_curve: Some(0),
        cursor_b_curve: Some(0),
        cursor_a_active: true,
        cursor_b_active: false,
        readout_revision: 3,
    };
    let mut host = CursorSelectionHost::default();

    assert_eq!(
        select_cursor_b(&mut state, false, &mut host),
        DcCursorSelectionOutcome::NotSelected
    );
    assert_eq!(state.selected_cursor, Some(DcCursorSelection::A));
    assert!(host.0.is_empty());

    assert_eq!(
        select_cursor_b(&mut state, true, &mut host),
        DcCursorSelectionOutcome::Synchronized
    );
    assert_eq!(state.selected_cursor, Some(DcCursorSelection::B));
    assert_eq!(state.readout_revision, 3);
    assert_eq!(host.0, vec![false]);
}

#[test]
fn x_source_selection_stops_and_synchronizes_a_new_source() {
    let mut sources = vec![
        DcXSource {
            id: DcXSourceId(10),
            active: false,
            measurement_mode: 0,
            unit_kind: 0,
            sensitivity: 1.0,
            horizontal_position: 2.0,
        },
        DcXSource {
            id: DcXSourceId(11),
            active: false,
            measurement_mode: 2,
            unit_kind: 3,
            sensitivity: 0.25,
            horizontal_position: -1.5,
        },
    ];
    let mut state = DcXSourceSelectionState {
        selected_source: Some(DcXSourceId(10)),
        stop_button_down: false,
        displayed_measurement_mode: Some(0),
        source_controls_enabled: false,
        displayed_sensitivity: 1.0,
        displayed_horizontal_position: 2.0,
        sweep_measurement_unit: "V",
    };
    let mut host = XSourceSelectionHost::default();

    assert_eq!(
        select_x_source(
            &mut sources,
            Some(1),
            DcSweepEndpoint::Start,
            &mut state,
            &mut host,
        ),
        DcXSourceSelectionOutcome::Selected(DcXSourceId(11))
    );
    assert!(state.stop_button_down);
    assert_eq!(state.selected_source, Some(DcXSourceId(11)));
    assert_eq!(state.displayed_measurement_mode, Some(2));
    assert!(state.source_controls_enabled);
    assert_close(state.displayed_sensitivity, 0.25);
    assert_close(state.displayed_horizontal_position, -1.5);
    assert_eq!(state.sweep_measurement_unit, "A");
    assert!(sources[1].active);
    assert_eq!(
        host.0,
        vec![
            "stop",
            "controller:1",
            "mode:2",
            "controls:true",
            "sensitivity:0.25",
            "position:-1.5",
            "unit:A",
            "endpoint:Start:1",
        ]
    );
}

#[test]
fn x_source_selection_only_refreshes_endpoint_for_current_source() {
    let mut sources = vec![DcXSource {
        id: DcXSourceId(10),
        active: true,
        measurement_mode: 0,
        unit_kind: 0,
        sensitivity: 1.0,
        horizontal_position: 2.0,
    }];
    let mut state = DcXSourceSelectionState {
        selected_source: Some(DcXSourceId(10)),
        stop_button_down: false,
        displayed_measurement_mode: Some(0),
        source_controls_enabled: false,
        displayed_sensitivity: 1.0,
        displayed_horizontal_position: 2.0,
        sweep_measurement_unit: "V",
    };
    let original = state;
    let mut host = XSourceSelectionHost::default();

    assert_eq!(
        select_x_source(
            &mut sources,
            Some(0),
            DcSweepEndpoint::Stop,
            &mut state,
            &mut host,
        ),
        DcXSourceSelectionOutcome::RefreshedCurrent(DcXSourceId(10))
    );
    assert_eq!(state, original);
    assert_eq!(host.0, vec!["endpoint:Stop:0"]);

    host.0.clear();
    assert_eq!(
        select_x_source(
            &mut sources,
            None,
            DcSweepEndpoint::Stop,
            &mut state,
            &mut host,
        ),
        DcXSourceSelectionOutcome::NoSelection
    );
    assert!(host.0.is_empty());
}

#[test]
fn dc_data_load_is_an_explicit_disabled_command() {
    assert_eq!(load_dc_measurement_data(), DcDataLoadOutcome::Disabled);
}

#[test]
fn dc_close_query_blocks_only_active_instrument_during_application_exit() {
    assert_eq!(
        query_dc_parameter_analyzer_close(false, AcquisitionState::Active, true),
        DcCloseQueryResult {
            allow_close: true,
            block: None,
        }
    );
    assert_eq!(
        query_dc_parameter_analyzer_close(true, AcquisitionState::Active, true),
        DcCloseQueryResult {
            allow_close: false,
            block: Some(DcCloseQueryBlock::ActiveMeasurementInstrument),
        }
    );
    assert_eq!(
        query_dc_parameter_analyzer_close(true, AcquisitionState::Inactive, false),
        DcCloseQueryResult {
            allow_close: true,
            block: None,
        }
    );
}

#[test]
fn auto_range_updates_eligible_curves_and_centered_horizontal_range() {
    let mut curves = vec![
        DcAutoRangeCurve {
            has_data: true,
            has_provider: true,
            sensitivity_index: 1,
            sensitivity: 1.0,
            vertical_position: 4.0,
        },
        DcAutoRangeCurve {
            has_data: false,
            has_provider: true,
            sensitivity_index: 2,
            sensitivity: 2.0,
            vertical_position: 5.0,
        },
        DcAutoRangeCurve {
            has_data: true,
            has_provider: true,
            sensitivity_index: 3,
            sensitivity: 3.0,
            vertical_position: 6.0,
        },
    ];
    let mut state = DcAutoRangeState {
        volts_per_division_mode: true,
        selected_curve: Some(2),
        horizontal_sensitivity_index: 4,
        horizontal_sensitivity: 5.0,
        horizontal_position: 6.0,
    };
    let mut host = AutoRangeHost {
        ranges: vec![
            DcCurveRange {
                horizontal_minimum: -20.0,
                horizontal_maximum: 8.0,
                vertical_minimum: -10.0,
                vertical_maximum: 4.0,
            },
            DcCurveRange {
                horizontal_minimum: 0.0,
                horizontal_maximum: 0.0,
                vertical_minimum: 0.0,
                vertical_maximum: 0.0,
            },
            DcCurveRange {
                horizontal_minimum: -3.0,
                horizontal_maximum: 12.0,
                vertical_minimum: -6.0,
                vertical_maximum: 2.0,
            },
        ],
        events: Vec::new(),
    };

    assert_eq!(
        auto_range_measurement_curves(&mut curves, &mut state, &mut host),
        DcAutoRangeOutcome {
            ranged_curve_count: 2,
            horizontal_range_updated: true,
        }
    );
    assert_eq!(curves[0].sensitivity_index, 10);
    assert_close(curves[0].sensitivity, 4.0);
    assert_close(curves[0].vertical_position, 0.0);
    assert_eq!(curves[1].sensitivity_index, 2);
    assert_eq!(curves[2].sensitivity_index, 12);
    assert_close(curves[2].sensitivity, 2.4);
    assert_close(state.horizontal_sensitivity, 8.0);
    assert_eq!(state.horizontal_sensitivity_index, 99);
    assert_close(state.horizontal_position, 0.0);
    assert_eq!(
        host.events,
        vec![
            "read:0:true",
            "normalize:Vertical(0):2",
            "read:2:true",
            "normalize:Vertical(2):1.2",
            "y:2.4:0",
            "normalize:Horizontal:4",
            "x:8:0",
            "plot:false",
            "selector",
            "refresh:true:true",
        ]
    );
}

#[test]
fn auto_range_empty_time_mode_keeps_horizontal_state_and_refreshes() {
    let mut curves = Vec::new();
    let mut state = DcAutoRangeState {
        volts_per_division_mode: false,
        selected_curve: None,
        horizontal_sensitivity_index: 4,
        horizontal_sensitivity: 5.0,
        horizontal_position: 6.0,
    };
    let original = state;
    let mut host = AutoRangeHost {
        ranges: Vec::new(),
        events: Vec::new(),
    };

    assert_eq!(
        auto_range_measurement_curves(&mut curves, &mut state, &mut host),
        DcAutoRangeOutcome {
            ranged_curve_count: 0,
            horizontal_range_updated: false,
        }
    );
    assert_eq!(state, original);
    assert_eq!(
        host.events,
        vec!["plot:false", "selector", "refresh:true:true"]
    );
}

#[test]
fn vertical_position_up_snaps_and_mirrors_selected_channel_value() {
    let mut channels = vec![channel()];
    channels[0].unit_per_division = 2.0;
    channels[0].position = 0.6;
    let mut selection = DcChannelSelectionState {
        selected_channel: Some(0),
        displayed_unit_per_division: 2.0,
        displayed_position: 0.6,
        on_button_down: true,
    };

    assert_eq!(
        increase_y_position(&mut channels, &mut selection),
        VerticalPositionChangeOutcome::Updated
    );
    assert_close(channels[0].position, 1.0);
    assert_close(selection.displayed_position, 1.0);

    selection.selected_channel = None;
    assert_eq!(
        increase_y_position(&mut channels, &mut selection),
        VerticalPositionChangeOutcome::NoSelection
    );
}

#[test]
fn vertical_position_down_snaps_and_mirrors_selected_channel_value() {
    let mut channels = vec![channel()];
    channels[0].unit_per_division = 2.0;
    channels[0].position = -0.6;
    let mut selection = DcChannelSelectionState {
        selected_channel: Some(0),
        displayed_unit_per_division: 2.0,
        displayed_position: -0.6,
        on_button_down: true,
    };

    assert_eq!(
        decrease_y_position(&mut channels, &mut selection),
        VerticalPositionChangeOutcome::Updated
    );
    assert_close(channels[0].position, -1.0);
    assert_close(selection.displayed_position, -1.0);
}

#[test]
fn vertical_position_end_applies_all_displayed_sources_then_redraws() {
    let mut channels = vec![channel()];
    channels[0].position = -1.25;
    channels[0].subtraces = vec![TraceSourceId(20), TraceSourceId(21)];
    let mut host = PositionCommitHost::default();

    assert_eq!(
        commit_y_position(&channels, Some(0), &mut host),
        VerticalPositionCommitOutcome::Committed { source_count: 2 }
    );
    assert_eq!(
        host.requests,
        vec![
            ApplyVerticalPositionRequest {
                channel: ChannelId(7),
                source: TraceSourceId(20),
                position: -1.25,
                flags: TraceAttachFlags {
                    first: true,
                    second: true,
                },
            },
            ApplyVerticalPositionRequest {
                channel: ChannelId(7),
                source: TraceSourceId(21),
                position: -1.25,
                flags: TraceAttachFlags {
                    first: true,
                    second: true,
                },
            },
        ]
    );
    assert_eq!(host.redraws, vec![false]);
}

#[test]
fn vertical_position_end_uses_primary_source_and_rejects_no_selection() {
    let channels = vec![channel()];
    let mut host = PositionCommitHost::default();

    assert_eq!(
        commit_y_position(&channels, Some(0), &mut host),
        VerticalPositionCommitOutcome::Committed { source_count: 1 }
    );
    assert_eq!(host.requests[0].source, TraceSourceId(10));
    assert_eq!(host.redraws, vec![false]);

    assert_eq!(
        commit_y_position(&channels, None, &mut host),
        VerticalPositionCommitOutcome::NoSelection
    );
    assert_eq!(host.redraws, vec![false]);
}

#[test]
fn sweep_start_prefers_normalized_primary_unit_then_uses_secondary() {
    use tiara_core::source_ranges::SourceRange;

    let mut ranges = SourceRanges {
        primary: Some(SourceRange {
            start: -2.0,
            stop: 3.0,
            numeric_format: 1,
            unit: "Voltage : primary » details".into(),
        }),
        secondary: Some(SourceRange {
            start: 0.25,
            stop: 0.75,
            numeric_format: 2,
            unit: "Current: secondary".into(),
        }),
    };
    let mut host = SweepAmplitudeHost::default();

    assert_eq!(
        select_sweep_start_amplitude(&ranges, "Voltage", &mut host),
        SweepEndpointSelectionOutcome::Primary(-2.0)
    );
    assert_eq!(host.0, vec!["enabled:true", "value:-2"]);

    ranges.primary = None;
    host.0.clear();
    assert_eq!(
        select_sweep_start_amplitude(&ranges, "Current", &mut host),
        SweepEndpointSelectionOutcome::Secondary(0.25)
    );
    assert_eq!(host.0, vec!["enabled:true", "value:0.25"]);
}

#[test]
fn sweep_start_disables_editor_without_overwriting_unsupported_unit() {
    let ranges = SourceRanges::default();
    let mut host = SweepAmplitudeHost::default();

    assert_eq!(
        select_sweep_start_amplitude(&ranges, "Resistance", &mut host),
        SweepEndpointSelectionOutcome::UnsupportedUnit
    );
    assert_eq!(host.0, vec!["enabled:true", "enabled:false"]);
}

#[test]
fn sweep_stop_selects_matched_stop_field_and_preserves_range_priority() {
    use tiara_core::source_ranges::SourceRange;

    let ranges = SourceRanges {
        primary: Some(SourceRange {
            start: -2.0,
            stop: 3.0,
            numeric_format: 1,
            unit: "Voltage : primary » details".into(),
        }),
        secondary: Some(SourceRange {
            start: 0.25,
            stop: 0.75,
            numeric_format: 2,
            unit: "Voltage: secondary".into(),
        }),
    };
    let mut host = SweepAmplitudeHost::default();

    assert_eq!(
        select_sweep_stop_amplitude(&ranges, "Voltage", &mut host),
        SweepEndpointSelectionOutcome::Primary(3.0)
    );
    assert_eq!(host.0, vec!["enabled:true", "value:3"]);
}

#[test]
fn sweep_amplitude_change_selects_current_or_voltage_unit_caption() {
    let mut host = SweepUnitHost::default();

    assert_eq!(refresh_sweep_amplitude_unit(3, &mut host), "A");
    assert_eq!(refresh_sweep_amplitude_unit(2, &mut host), "V");
    assert_eq!(host.0, vec!["A", "V"]);
}

#[test]
fn sweep_measurement_unit_click_uses_shared_caption_mapping() {
    let mut host = SweepUnitHost::default();

    assert_eq!(refresh_sweep_measurement_unit_caption(3, &mut host), "A");
    assert_eq!(refresh_sweep_measurement_unit_caption(0, &mut host), "V");
    assert_eq!(host.0, vec!["A", "V"]);
}

#[test]
fn channel_toggle_always_synchronizes_then_changes_plot_only_when_needed() {
    let mut channels = vec![channel()];
    let mut host = ToggleHost {
        events: Vec::new(),
        detach_changed: true,
    };

    assert_eq!(
        set_selected_channel_enabled(&mut channels, Some(0), true, &mut host),
        ChannelToggleOutcome::Synchronized
    );
    assert_eq!(host.events, vec!["sync:0:true"]);

    host.events.clear();
    assert_eq!(
        set_selected_channel_enabled(&mut channels, Some(0), false, &mut host),
        ChannelToggleOutcome::Detached {
            graph_changed: true,
        }
    );
    assert!(!channels[0].enabled);
    assert_eq!(host.events, vec!["sync:0:false", "detach:7", "redraw:true"]);

    host.events.clear();
    assert_eq!(
        set_selected_channel_enabled(&mut channels, Some(0), true, &mut host),
        ChannelToggleOutcome::Attached
    );
    assert!(channels[0].enabled);
    assert_eq!(host.events, vec!["sync:0:true", "attach:7"]);
}
