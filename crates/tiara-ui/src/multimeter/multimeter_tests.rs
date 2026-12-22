use std::cell::Cell;

use super::*;

#[test]
fn update_routes_valid_and_invalid_basic_control_indexes() {
    let mut window = Window::default();
    window.update(Message::TextChanged(0, "1".to_owned()));
    window.update(Message::TextChanged(usize::MAX, "ignored".to_owned()));
    window.update(Message::OptionSelected(0, "Auto"));
    window.update(Message::OptionSelected(usize::MAX, "ignored"));
    window.update(Message::NoOp);
    assert_eq!(window.values[0], "1");
    assert_eq!(window.selections[0], Some("Auto"));
}

#[derive(Default)]
struct ModeRenderHost {
    controls: Option<VoltmeterModeControls>,
    panel_ready: bool,
    panel_ready_checks: Cell<usize>,
    panel_refreshes: Vec<bool>,
}

#[derive(Default)]
struct SelfTestHost {
    enabled: bool,
    events: Vec<String>,
    settles: Vec<u64>,
    samples: Vec<VoltmeterSelfTestSample>,
}

struct ModeRequestHost {
    events: Vec<String>,
    response: VoltmeterBackendModeResponse,
    actual_mode: u8,
    supported_modes: Vec<u8>,
    controls: Option<VoltmeterModeControls>,
}

struct CloseHost {
    mode: u8,
    force_hide: bool,
    session_active: bool,
    fixture_available: bool,
    events: Vec<String>,
}

struct HighInputHost {
    selected: Option<usize>,
    input: Option<u8>,
    primary_low: Option<usize>,
    fallback_low: Option<usize>,
    actual_mode: u8,
    events: Vec<String>,
    controls: Option<VoltmeterModeControls>,
}

struct LowInputHost {
    selected_low: Option<usize>,
    low_input: Option<u8>,
    low_text: String,
    high_inputs: Vec<(u8, String)>,
    primary_high: Option<usize>,
    selected_high: Option<usize>,
    events: Vec<String>,
}

#[derive(Default)]
struct RangeStepHost {
    events: Vec<String>,
}

struct DestroyHost {
    backend_present: bool,
    events: Vec<String>,
}

struct CloseQueryHost {
    exiting: bool,
    force_hide: bool,
    session_active: bool,
    warnings: Vec<&'static str>,
}

struct ShowHost {
    instrument_kind: u8,
    backend_name: &'static str,
    events: Vec<String>,
}

impl VoltmeterShowHost for ShowHost {
    fn rebuild_input_state(&mut self) {
        self.events.push("rebuild".to_owned());
    }

    fn instrument_kind(&self) -> u8 {
        self.instrument_kind
    }

    fn backend_name(&self) -> &str {
        self.backend_name
    }

    fn set_labxplorer_control_enabled(&mut self, enabled: bool) {
        self.events.push(format!("control:{enabled}"));
    }

    fn show_shared_form(&mut self) {
        self.events.push("show-shared".to_owned());
    }

    fn send_show_notification(&mut self, event: u16, timeout_milliseconds: u64) {
        self.events
            .push(format!("notify:{event}:{timeout_milliseconds}"));
    }
}

impl VoltmeterCloseQueryHost for CloseQueryHost {
    fn application_exit_is_in_progress(&self) -> bool {
        self.exiting
    }

    fn force_hide_path(&self) -> bool {
        self.force_hide
    }

    fn backend_session_is_active(&self) -> bool {
        self.session_active
    }

    fn show_close_instruments_warning(&mut self, message: &'static str) {
        self.warnings.push(message);
    }
}

impl VoltmeterDestroyHost for DestroyHost {
    fn backend_is_present(&self) -> bool {
        self.backend_present
    }

    fn stop_backend(&mut self) {
        self.events.push("stop".to_owned());
    }

    fn destroy_backend(&mut self) {
        self.events.push("destroy-backend".to_owned());
    }

    fn clear_backend(&mut self) {
        self.events.push("clear-backend".to_owned());
        self.backend_present = false;
    }

    fn destroy_shared_form_resources(&mut self) {
        self.events.push("destroy-shared".to_owned());
    }
}

impl VoltmeterRangeStepHost for RangeStepHost {
    fn set_range_format_code(&mut self, code: u16) {
        self.events.push(format!("format-code:{code}"));
    }

    fn set_auto_range_down(&mut self, down: bool) {
        self.events.push(format!("auto:{down}"));
    }

    fn set_backend_command(&mut self, command: u8) {
        self.events.push(format!("command:{command}"));
    }

    fn store_selected_range(&mut self, range: u8) {
        self.events.push(format!("store:{range}"));
    }

    fn select_backend_range(&mut self, range: u8) {
        self.events.push(format!("backend-range:{range}"));
    }

    fn format_active_range(&mut self, range: u8, format_code: u16) -> String {
        self.events.push(format!("format:{range}:{format_code}"));
        format!("{range} V")
    }

    fn set_range_label(&mut self, label: &str) {
        self.events.push(format!("label:{label}"));
    }
}

impl VoltmeterAutoRangeHost for RangeStepHost {
    fn set_backend_command(&mut self, command: u8) {
        self.events.push(format!("command:{command}"));
    }
}

impl VoltmeterLowInputHost for LowInputHost {
    type InputHandle = u8;

    fn selected_low_input_index(&self) -> Option<usize> {
        self.selected_low
    }

    fn low_input(&self, _index: usize) -> Option<Self::InputHandle> {
        self.low_input
    }

    fn selected_low_input_text(&self) -> &str {
        &self.low_text
    }

    fn high_input_count(&self) -> usize {
        self.high_inputs.len()
    }

    fn high_input(&self, index: usize) -> Self::InputHandle {
        self.high_inputs[index].0
    }

    fn high_input_matches_text(&self, input: Self::InputHandle, text: &str) -> bool {
        self.high_inputs
            .iter()
            .any(|(handle, identity)| *handle == input && identity == text)
    }

    fn mark_low_input_active(&mut self, input: Self::InputHandle) {
        self.events.push(format!("activate:{input}"));
    }

    fn primary_high_input_index(&self, _input: Self::InputHandle) -> Option<usize> {
        self.primary_high
    }

    fn select_high_input(&mut self, index: Option<usize>) {
        self.events.push(format!("high:{index:?}"));
        self.selected_high = index;
    }

    fn selected_high_input_index(&self) -> Option<usize> {
        self.selected_high
    }

    fn select_backend_high_input(&mut self, index: usize) {
        self.events.push(format!("backend:{index}"));
    }
}

impl VoltmeterModeRenderHost for HighInputHost {
    fn apply_mode_controls(&mut self, controls: VoltmeterModeControls) {
        self.events.push("render".to_owned());
        self.controls = Some(controls);
    }

    fn related_panel_is_ready(&self) -> bool {
        true
    }

    fn refresh_related_panel(&mut self, active: bool) {
        self.events.push(format!("refresh:{active}"));
    }
}

impl VoltmeterHighInputHost for HighInputHost {
    type InputHandle = u8;

    fn selected_high_input_index(&self) -> Option<usize> {
        self.selected
    }

    fn high_input(&self, _index: usize) -> Option<Self::InputHandle> {
        self.input
    }

    fn select_backend_high_input(&mut self, index: usize) {
        self.events.push(format!("backend-high:{index}"));
    }

    fn mark_high_input_active(&mut self, input: Self::InputHandle) {
        self.events.push(format!("activate:{input}"));
    }

    fn primary_low_input_index(&self, _input: Self::InputHandle) -> Option<usize> {
        self.primary_low
    }

    fn fallback_low_input_index(&self, _input: Self::InputHandle) -> Option<usize> {
        self.fallback_low
    }

    fn select_low_input(&mut self, index: Option<usize>) {
        self.events.push(format!("low:{index:?}"));
    }

    fn rebuild_input_state(&mut self) {
        self.events.push("rebuild".to_owned());
    }

    fn read_backend_mode(&mut self) -> u8 {
        self.events.push("read-mode".to_owned());
        self.actual_mode
    }
}

impl VoltmeterCloseHost for CloseHost {
    fn read_backend_mode(&mut self) -> u8 {
        self.events.push("read-mode".to_owned());
        self.mode
    }

    fn force_hide_path(&self) -> bool {
        self.force_hide
    }

    fn backend_session_is_active(&self) -> bool {
        self.session_active
    }

    fn post_close_notification(&mut self, event: u16) {
        self.events.push(format!("notify:{event}"));
    }

    fn ensure_test_fixture(&mut self) -> bool {
        self.events.push("ensure-fixture".to_owned());
        self.fixture_available
    }

    fn stop_test_fixture(&mut self) {
        self.events.push("stop-fixture".to_owned());
    }

    fn close_test_fixture(&mut self) {
        self.events.push("close-fixture".to_owned());
    }

    fn mark_hidden_close(&mut self) {
        self.events.push("mark-hidden".to_owned());
    }

    fn finalize_hidden_close(&mut self) {
        self.events.push("finalize-hidden".to_owned());
    }
}

impl VoltmeterModeRenderHost for ModeRequestHost {
    fn apply_mode_controls(&mut self, controls: VoltmeterModeControls) {
        self.events.push("render".to_owned());
        self.controls = Some(controls);
    }

    fn related_panel_is_ready(&self) -> bool {
        true
    }

    fn refresh_related_panel(&mut self, active: bool) {
        self.events.push(format!("refresh:{active}"));
    }
}

impl VoltmeterModeRequestHost for ModeRequestHost {
    fn end_passive_measurement(&mut self) {
        self.events.push("end-passive".to_owned());
    }

    fn close_passive_measurement_windows(&mut self) {
        self.events.push("close-passive-windows".to_owned());
    }

    fn request_backend_mode(&mut self, requested_mode: u8) -> VoltmeterBackendModeResponse {
        self.events.push(format!("request:{requested_mode}"));
        self.response
    }

    fn store_mode(&mut self, mode: u8) {
        self.events.push(format!("store:{mode}"));
    }

    fn dispatch_mode_change(&mut self, event: u16, mode: u8) {
        self.events.push(format!("dispatch:{event}:{mode}"));
    }
}

impl VoltmeterModeSelectionHost for ModeRequestHost {
    fn read_backend_mode(&mut self) -> u8 {
        self.events.push("read-actual".to_owned());
        self.actual_mode
    }
}

impl VoltmeterFrequencySelectionHost for ModeRequestHost {
    fn frequency_mode_is_supported(&mut self, mode: u8) -> bool {
        self.events.push(format!("supported:{mode}"));
        self.supported_modes.contains(&mode)
    }
}

impl VoltmeterSelfTestHost for SelfTestHost {
    fn test_is_enabled(&self) -> bool {
        self.enabled
    }

    fn ensure_test_fixture(&mut self) {
        self.events.push("ensure".to_owned());
    }

    fn prepare_test_fixture(&mut self) {
        self.events.push("prepare".to_owned());
    }

    fn open_report(&mut self, directory: &'static str, file_name: &'static str) {
        self.events.push(format!("open:{directory}:{file_name}"));
    }

    fn begin_phase(&mut self, phase: VoltmeterSelfTestPhase) {
        self.events.push(format!("phase:{phase:?}"));
    }

    fn select_meter_mode(&mut self, mode: u8) {
        self.events.push(format!("meter:{mode}"));
    }

    fn set_fixture_mode(&mut self, mode: u8) {
        self.events.push(format!("fixture:{mode}"));
    }

    fn configure_series(&mut self, phase: VoltmeterSelfTestPhase, series_index: usize) {
        self.events.push(format!("series:{phase:?}:{series_index}"));
    }

    fn stimulus(
        &self,
        _phase: VoltmeterSelfTestPhase,
        _series_index: usize,
        point_index: usize,
    ) -> f64 {
        102.0 * f64::from(u32::try_from(point_index + 1).expect("test index must fit"))
    }

    fn apply_stimulus(&mut self, _phase: VoltmeterSelfTestPhase, _stimulus: f64) {}

    fn settle(&mut self, milliseconds: u64) {
        self.settles.push(milliseconds);
    }

    fn read_measurement(&mut self) -> f64 {
        2.0
    }

    fn write_sample(&mut self, sample: VoltmeterSelfTestSample) {
        self.samples.push(sample);
    }

    fn finish_test_fixture(&mut self) {
        self.events.push("finish-fixture".to_owned());
    }

    fn show_test_finished(&mut self) {
        self.events.push("show-finished".to_owned());
    }

    fn close_report(&mut self) {
        self.events.push("close".to_owned());
    }
}

impl VoltmeterModeRenderHost for ModeRenderHost {
    fn apply_mode_controls(&mut self, controls: VoltmeterModeControls) {
        self.controls = Some(controls);
    }

    fn related_panel_is_ready(&self) -> bool {
        self.panel_ready_checks
            .set(self.panel_ready_checks.get() + 1);
        self.panel_ready
    }

    fn refresh_related_panel(&mut self, active: bool) {
        self.panel_refreshes.push(active);
    }
}

struct CreationHost {
    events: Vec<String>,
    test_available: bool,
    backend_available: bool,
    startup: VoltmeterBackendStartup,
    normalized_range: u8,
}

impl VoltmeterCreationHost for CreationHost {
    fn initialize_common_form(&mut self, form_kind: u16) {
        self.events.push(format!("common:{form_kind}"));
    }

    fn initialize_measurement_form(&mut self) {
        self.events.push("measurement".to_owned());
    }

    fn select_bitmap_resource(&mut self, resource: &'static str) {
        self.events.push(format!("bitmap:{resource}"));
    }

    fn finish_form_layout(&mut self) {
        self.events.push("layout".to_owned());
    }

    fn diagnostic_test_available(&mut self, fixture: &'static str) -> bool {
        self.events.push(format!("test:{fixture}"));
        self.test_available
    }

    fn fit_window_to_control_panel(&mut self) {
        self.events.push("fit".to_owned());
    }

    fn initialize_shared_instrument_form(&mut self) {
        self.events.push("shared".to_owned());
    }

    fn create_backend(&mut self, model_kind: VoltmeterModelKind) -> bool {
        self.events.push(format!("backend:{model_kind:?}"));
        self.backend_available
    }

    fn prepare_alternate_backend(&mut self) {
        self.events.push("prepare-alternate".to_owned());
    }

    fn configure_backend(&mut self) {
        self.events.push("configure".to_owned());
    }

    fn set_title_from_backend(&mut self) {
        self.events.push("title".to_owned());
    }

    fn initialize_ranges(&mut self) {
        self.events.push("ranges".to_owned());
    }

    fn initialize_display(&mut self) {
        self.events.push("display".to_owned());
    }

    fn read_backend_startup(&mut self) -> VoltmeterBackendStartup {
        self.events.push("read".to_owned());
        self.startup
    }

    fn configure_range_selector(&mut self, selected: u8, range_count: u8) -> u8 {
        self.events
            .push(format!("range-selector:{selected}:{range_count}"));
        self.normalized_range
    }

    fn select_backend_range(&mut self, selected: u8) {
        self.events.push(format!("range:{selected}"));
    }

    fn set_backend_command(&mut self, command: u8) {
        self.events.push(format!("command:{command}"));
    }

    fn render_mode(&mut self, mode: u8) {
        self.events.push(format!("render:{mode}"));
    }

    fn synchronize_mode(&mut self, mode: u8) {
        self.events.push(format!("synchronize:{mode}"));
    }
}

fn creation_host() -> CreationHost {
    CreationHost {
        events: Vec::new(),
        test_available: false,
        backend_available: true,
        startup: VoltmeterBackendStartup {
            mode: 3,
            range_count: 5,
        },
        normalized_range: 3,
    }
}

#[test]
fn create_alternate_voltmeter_enables_test_and_initializes_backend_state() {
    let mut host = creation_host();
    host.test_available = true;

    let outcome = create_voltmeter(VoltmeterModelKind::Alternate, &mut host);

    assert_eq!(
        outcome,
        VoltmeterCreationOutcome::Initialized(VoltmeterCreationState {
            initializing: true,
            test_enabled: true,
            model_kind: VoltmeterModelKind::Alternate,
            mode: 3,
            range_count: 5,
            selected_range: 3,
        })
    );
    assert_eq!(
        host.events,
        vec![
            "common:3501",
            "measurement",
            "bitmap:bmVoltMet",
            "layout",
            "test:MM2_TEST",
            "shared",
            "backend:Alternate",
            "prepare-alternate",
            "configure",
            "title",
            "ranges",
            "display",
            "read",
            "range-selector:3:5",
            "range:3",
            "command:110",
            "render:3",
            "synchronize:3",
        ]
    );
}

#[test]
fn create_standard_voltmeter_fits_window_when_test_is_not_available() {
    let mut host = creation_host();

    let outcome = create_voltmeter(VoltmeterModelKind::Standard, &mut host);

    let VoltmeterCreationOutcome::Initialized(state) = outcome else {
        panic!("standard backend must initialize");
    };
    assert!(!state.test_enabled);
    assert!(host.events.iter().any(|event| event == "fit"));
    assert!(!host.events.iter().any(|event| event.starts_with("test:")));
    assert!(!host.events.iter().any(|event| event == "prepare-alternate"));
}

#[test]
fn create_voltmeter_reports_unsupported_and_unavailable_backends() {
    let mut unsupported_host = creation_host();
    assert!(matches!(
        create_voltmeter(VoltmeterModelKind::Unsupported(9), &mut unsupported_host),
        VoltmeterCreationOutcome::UnsupportedModel(_)
    ));
    assert!(
        !unsupported_host
            .events
            .iter()
            .any(|event| event.starts_with("backend:"))
    );

    let mut unavailable_host = creation_host();
    unavailable_host.backend_available = false;
    assert!(matches!(
        create_voltmeter(VoltmeterModelKind::Standard, &mut unavailable_host),
        VoltmeterCreationOutcome::BackendUnavailable(_)
    ));
    assert!(
        !unavailable_host
            .events
            .iter()
            .any(|event| event == "configure")
    );
}

#[test]
fn render_voltmeter_mode_selects_each_dedicated_button() {
    let cases = [
        (0, VoltmeterModeButton::DcVoltage),
        (1, VoltmeterModeButton::AcVoltage),
        (2, VoltmeterModeButton::DcCurrent),
        (3, VoltmeterModeButton::AcCurrent),
        (4, VoltmeterModeButton::Resistance),
        (11, VoltmeterModeButton::Capacitance),
        (12, VoltmeterModeButton::Inductance),
        (13, VoltmeterModeButton::Impedance),
    ];

    for (mode, expected_button) in cases {
        let mut host = ModeRenderHost {
            panel_ready: true,
            ..ModeRenderHost::default()
        };

        render_voltmeter_mode(mode, &mut host);

        let controls = host.controls.expect("mode controls must be applied");
        assert_eq!(controls.selected_button, Some(expected_button));
        assert_eq!(host.panel_refreshes, vec![true]);
    }
}

#[test]
fn render_voltmeter_mode_updates_each_frequency_family_caption() {
    let cases = [
        (5, VoltmeterFrequencyCaption::Frequency),
        (6, VoltmeterFrequencyCaption::RecoveredMode6),
        (7, VoltmeterFrequencyCaption::RecoveredMode7),
        (8, VoltmeterFrequencyCaption::RecoveredMode8),
        (9, VoltmeterFrequencyCaption::RecoveredMode9),
        (10, VoltmeterFrequencyCaption::Diode),
    ];

    for (mode, caption) in cases {
        let mut host = ModeRenderHost::default();

        render_voltmeter_mode(mode, &mut host);

        let controls = host.controls.expect("mode controls must be applied");
        assert_eq!(
            controls.selected_button,
            Some(VoltmeterModeButton::FrequencyFamily)
        );
        assert_eq!(controls.frequency_caption_update, Some(caption));
    }
}

#[test]
fn render_inactive_voltmeter_mode_clears_buttons_and_panel() {
    let mut host = ModeRenderHost {
        panel_ready: true,
        ..ModeRenderHost::default()
    };

    render_voltmeter_mode(VOLTMETER_INITIAL_MODE, &mut host);

    let controls = host.controls.expect("mode controls must be applied");
    assert!(controls.dc_voltage_allows_no_selection);
    assert_eq!(controls.selected_button, None);
    assert_eq!(controls.frequency_caption_update, None);
    assert_eq!(host.panel_ready_checks.get(), 0);
    assert_eq!(host.panel_refreshes, vec![false]);
}

#[test]
fn disabled_voltmeter_self_test_has_no_effect() {
    let mut host = SelfTestHost::default();

    let outcome = run_voltmeter_self_test(&mut host);

    assert_eq!(outcome, VoltmeterSelfTestOutcome::Disabled);
    assert!(host.events.is_empty());
    assert!(host.samples.is_empty());
}

#[test]
fn voltmeter_self_test_runs_all_recovered_phases_and_restores_ac_voltage() {
    let mut host = SelfTestHost {
        enabled: true,
        ..SelfTestHost::default()
    };

    let outcome = run_voltmeter_self_test(&mut host);

    assert_eq!(outcome, VoltmeterSelfTestOutcome::Completed);
    assert_eq!(host.samples.len(), 139);
    assert_eq!(host.settles.iter().sum::<u64>(), 556_000);
    assert_eq!(
        &host.events[..3],
        ["ensure", "prepare", "open:MM2_TEST:MM2TestValues.txt"]
    );
    assert_eq!(
        &host.events[host.events.len() - 5..],
        [
            "finish-fixture",
            "meter:1",
            "fixture:0",
            "show-finished",
            "close",
        ]
    );
    for (phase, count) in [
        (VoltmeterSelfTestPhase::DcVoltage, 20),
        (VoltmeterSelfTestPhase::AcVoltage, 95),
        (VoltmeterSelfTestPhase::DcCurrent47OhmOutput, 11),
        (VoltmeterSelfTestPhase::DcCurrent33OhmFiveVolt, 1),
        (VoltmeterSelfTestPhase::DcCurrent47OhmFiveVolt, 1),
        (VoltmeterSelfTestPhase::AcCurrent47OhmOutput, 11),
    ] {
        assert_eq!(
            host.samples
                .iter()
                .filter(|sample| sample.phase == phase)
                .count(),
            count
        );
    }
}

#[test]
fn voltmeter_self_test_applies_recovered_measurement_scaling() {
    let mut host = SelfTestHost {
        enabled: true,
        ..SelfTestHost::default()
    };

    run_voltmeter_self_test(&mut host);

    let first_expected = |phase| {
        host.samples
            .iter()
            .find(|sample| sample.phase == phase)
            .expect("phase must have samples")
            .expected
    };
    assert!((first_expected(VoltmeterSelfTestPhase::DcVoltage) - 102.0).abs() < f64::EPSILON);
    assert!(
        (first_expected(VoltmeterSelfTestPhase::AcVoltage) - 102.0 / std::f64::consts::SQRT_2)
            .abs()
            < f64::EPSILON
    );
    assert!(
        (first_expected(VoltmeterSelfTestPhase::DcCurrent47OhmOutput) - 1.0).abs() < f64::EPSILON
    );
    assert!(
        (first_expected(VoltmeterSelfTestPhase::AcCurrent47OhmOutput)
            - 1.0 / std::f64::consts::SQRT_2)
            .abs()
            < f64::EPSILON
    );
}

#[test]
fn accepted_voltmeter_mode_is_stored_and_rendered() {
    let mut host = ModeRequestHost {
        events: Vec::new(),
        response: VoltmeterBackendModeResponse {
            accepted: true,
            mode: 1,
        },
        actual_mode: 1,
        supported_modes: Vec::new(),
        controls: None,
    };

    let outcome = request_voltmeter_mode(1, &mut host);

    assert_eq!(outcome, VoltmeterModeRequestOutcome::Accepted(1));
    assert_eq!(
        host.events,
        ["request:1", "store:1", "render", "refresh:true"]
    );
    assert_eq!(
        host.controls
            .expect("accepted mode must render")
            .selected_button,
        Some(VoltmeterModeButton::AcVoltage)
    );
}

#[test]
fn passive_voltmeter_mode_cleans_up_before_backend_request() {
    let mut host = ModeRequestHost {
        events: Vec::new(),
        response: VoltmeterBackendModeResponse {
            accepted: true,
            mode: 12,
        },
        actual_mode: 12,
        supported_modes: Vec::new(),
        controls: None,
    };

    let outcome = request_voltmeter_mode(11, &mut host);

    assert_eq!(outcome, VoltmeterModeRequestOutcome::Accepted(12));
    assert_eq!(
        host.events,
        [
            "end-passive",
            "close-passive-windows",
            "request:11",
            "store:12",
            "render",
            "refresh:true",
        ]
    );
}

#[test]
fn rejected_voltmeter_mode_dispatches_event_without_local_update() {
    let mut host = ModeRequestHost {
        events: Vec::new(),
        response: VoltmeterBackendModeResponse {
            accepted: false,
            mode: 9,
        },
        actual_mode: 9,
        supported_modes: Vec::new(),
        controls: None,
    };

    let outcome = request_voltmeter_mode(8, &mut host);

    assert_eq!(outcome, VoltmeterModeRequestOutcome::Dispatched(9));
    assert_eq!(host.events, ["request:8", "dispatch:1335:9"]);
    assert_eq!(host.controls, None);
}

#[test]
fn dc_voltage_selector_renders_actual_mode_after_rejected_request() {
    let mut host = ModeRequestHost {
        events: Vec::new(),
        response: VoltmeterBackendModeResponse {
            accepted: false,
            mode: 0,
        },
        actual_mode: 3,
        supported_modes: Vec::new(),
        controls: None,
    };

    let outcome = select_dc_voltage_mode(&mut host);

    assert_eq!(
        outcome,
        VoltmeterModeSelectionOutcome {
            request: VoltmeterModeRequestOutcome::Dispatched(0),
            actual_mode: 3,
        }
    );
    assert_eq!(
        host.events,
        [
            "request:0",
            "dispatch:1335:0",
            "read-actual",
            "render",
            "refresh:true",
        ]
    );
    assert_eq!(
        host.controls
            .expect("actual mode must render")
            .selected_button,
        Some(VoltmeterModeButton::AcCurrent)
    );
}

#[test]
fn ac_voltage_selector_requests_mode_one_and_renders_actual_mode() {
    let mut host = ModeRequestHost {
        events: Vec::new(),
        response: VoltmeterBackendModeResponse {
            accepted: true,
            mode: 1,
        },
        actual_mode: 1,
        supported_modes: Vec::new(),
        controls: None,
    };

    let outcome = select_ac_voltage_mode(&mut host);

    assert_eq!(outcome.actual_mode, 1);
    assert_eq!(
        host.events,
        [
            "request:1",
            "store:1",
            "render",
            "refresh:true",
            "read-actual",
            "render",
            "refresh:true",
        ]
    );
}

#[test]
fn active_voltmeter_session_posts_notification_and_frees_window() {
    let mut host = CloseHost {
        mode: 0,
        force_hide: false,
        session_active: true,
        fixture_available: false,
        events: Vec::new(),
    };

    let action = close_voltmeter(&mut host);

    assert_eq!(action, VoltmeterCloseAction::Free);
    assert_eq!(host.events, ["read-mode", "notify:1328"]);
}

#[test]
fn passive_mode_stops_fixture_before_hiding_voltmeter() {
    let mut host = CloseHost {
        mode: 13,
        force_hide: true,
        session_active: true,
        fixture_available: true,
        events: Vec::new(),
    };

    let action = close_voltmeter(&mut host);

    assert_eq!(action, VoltmeterCloseAction::Hide);
    assert_eq!(
        host.events,
        [
            "read-mode",
            "ensure-fixture",
            "stop-fixture",
            "close-fixture",
            "mark-hidden",
            "finalize-hidden",
        ]
    );
}

#[test]
fn ordinary_hidden_close_does_not_create_test_fixture() {
    let mut host = CloseHost {
        mode: 4,
        force_hide: false,
        session_active: false,
        fixture_available: true,
        events: Vec::new(),
    };

    let action = close_voltmeter(&mut host);

    assert_eq!(action, VoltmeterCloseAction::Hide);
    assert_eq!(host.events, ["read-mode", "mark-hidden", "finalize-hidden"]);
}

#[test]
fn ac_current_selector_requests_mode_three() {
    let mut host = ModeRequestHost {
        events: Vec::new(),
        response: VoltmeterBackendModeResponse {
            accepted: true,
            mode: 3,
        },
        actual_mode: 3,
        supported_modes: Vec::new(),
        controls: None,
    };

    let outcome = select_ac_current_mode(&mut host);

    assert_eq!(outcome.actual_mode, 3);
    assert_eq!(host.events.first().map(String::as_str), Some("request:3"));
    assert_eq!(
        host.controls
            .expect("actual mode must render")
            .selected_button,
        Some(VoltmeterModeButton::AcCurrent)
    );
}

#[test]
fn high_input_change_ignores_missing_selection_and_input() {
    let mut no_selection = HighInputHost {
        selected: None,
        input: Some(7),
        primary_low: Some(2),
        fallback_low: Some(3),
        actual_mode: 0,
        events: Vec::new(),
        controls: None,
    };
    assert_eq!(
        change_voltmeter_high_input(&mut no_selection),
        VoltmeterHighInputOutcome::NoSelection
    );
    assert!(no_selection.events.is_empty());

    let mut missing_input = HighInputHost {
        selected: Some(4),
        input: None,
        ..no_selection
    };
    assert_eq!(
        change_voltmeter_high_input(&mut missing_input),
        VoltmeterHighInputOutcome::MissingInput
    );
    assert!(missing_input.events.is_empty());
}

#[test]
fn high_input_change_uses_primary_low_input_and_renders_mode() {
    let mut host = HighInputHost {
        selected: Some(4),
        input: Some(7),
        primary_low: Some(2),
        fallback_low: Some(3),
        actual_mode: 12,
        events: Vec::new(),
        controls: None,
    };

    let outcome = change_voltmeter_high_input(&mut host);

    assert_eq!(
        outcome,
        VoltmeterHighInputOutcome::Updated {
            low_input_index: Some(2),
            actual_mode: 12,
        }
    );
    assert_eq!(
        host.events,
        [
            "backend-high:4",
            "activate:7",
            "low:Some(2)",
            "rebuild",
            "read-mode",
            "render",
            "refresh:true",
        ]
    );
}

#[test]
fn high_input_change_uses_fallback_after_primary_lookup_misses() {
    let mut host = HighInputHost {
        selected: Some(4),
        input: Some(7),
        primary_low: None,
        fallback_low: Some(3),
        actual_mode: 0,
        events: Vec::new(),
        controls: None,
    };

    let outcome = change_voltmeter_high_input(&mut host);

    assert_eq!(
        outcome,
        VoltmeterHighInputOutcome::Updated {
            low_input_index: Some(3),
            actual_mode: 0,
        }
    );
    assert_eq!(&host.events[2..4], ["low:None", "low:Some(3)"]);
}

#[test]
fn low_input_change_ignores_no_selection() {
    let mut host = LowInputHost {
        selected_low: None,
        low_input: None,
        low_text: String::new(),
        high_inputs: Vec::new(),
        primary_high: None,
        selected_high: None,
        events: Vec::new(),
    };

    let outcome = change_voltmeter_low_input(&mut host);

    assert_eq!(outcome, VoltmeterLowInputOutcome::NoSelection);
    assert!(host.events.is_empty());
}

#[test]
fn typed_low_input_activates_and_maps_to_high_input() {
    let mut host = LowInputHost {
        selected_low: Some(2),
        low_input: Some(7),
        low_text: "#2".to_owned(),
        high_inputs: vec![(4, "#1".to_owned()), (7, "#2".to_owned())],
        primary_high: Some(1),
        selected_high: None,
        events: Vec::new(),
    };

    let outcome = change_voltmeter_low_input(&mut host);

    assert_eq!(
        outcome,
        VoltmeterLowInputOutcome::Updated {
            high_input_index: Some(1),
            used_fallback: false,
        }
    );
    assert_eq!(host.events, ["activate:7", "high:Some(1)", "backend:1"]);
}

#[test]
fn text_only_low_input_matches_ordinary_entry_or_uses_final_fallback() {
    let make_host = |text: &str| LowInputHost {
        selected_low: Some(0),
        low_input: None,
        low_text: text.to_owned(),
        high_inputs: vec![
            (4, "In".to_owned()),
            (7, "#1".to_owned()),
            (99, "fallback".to_owned()),
        ],
        primary_high: None,
        selected_high: None,
        events: Vec::new(),
    };
    let mut matching = make_host("#1");
    let mut fallback = make_host("Gnd");

    assert_eq!(
        change_voltmeter_low_input(&mut matching),
        VoltmeterLowInputOutcome::Updated {
            high_input_index: Some(1),
            used_fallback: false,
        }
    );
    assert_eq!(
        change_voltmeter_low_input(&mut fallback),
        VoltmeterLowInputOutcome::Updated {
            high_input_index: Some(2),
            used_fallback: true,
        }
    );
    assert_eq!(fallback.events, ["high:Some(2)", "backend:2"]);
}

#[test]
fn lower_range_switches_to_manual_and_decrements_available_range() {
    let mut host = RangeStepHost::default();

    let outcome = select_lower_voltmeter_range(3, &mut host);

    assert_eq!(
        outcome,
        VoltmeterRangeStepOutcome {
            selected_range: 2,
            changed: true,
            label: "Rng: 2 V".to_owned(),
        }
    );
    assert_eq!(
        host.events,
        [
            "format-code:4",
            "auto:false",
            "command:111",
            "store:2",
            "backend-range:2",
            "format:2:4",
            "label:Rng: 2 V",
        ]
    );
}

#[test]
fn lower_range_keeps_zero_but_refreshes_range_label() {
    let mut host = RangeStepHost::default();

    let outcome = select_lower_voltmeter_range(0, &mut host);

    assert!(!outcome.changed);
    assert_eq!(outcome.selected_range, 0);
    assert_eq!(outcome.label, "Rng: 0 V");
    assert!(!host.events.iter().any(|event| event.starts_with("store:")));
    assert!(
        !host
            .events
            .iter()
            .any(|event| event.starts_with("backend-range:"))
    );
    assert_eq!(
        &host.events[host.events.len() - 2..],
        ["format:0:4", "label:Rng: 0 V"]
    );
}

#[test]
fn higher_range_switches_to_manual_and_increments_available_range() {
    let mut host = RangeStepHost::default();

    let outcome = select_higher_voltmeter_range(2, 5, &mut host);

    assert_eq!(
        outcome,
        VoltmeterRangeStepOutcome {
            selected_range: 3,
            changed: true,
            label: "Rng: 3 V".to_owned(),
        }
    );
    assert_eq!(
        host.events,
        [
            "format-code:4",
            "auto:false",
            "command:111",
            "store:3",
            "backend-range:3",
            "format:3:4",
            "label:Rng: 3 V",
        ]
    );
}

#[test]
fn higher_range_keeps_upper_boundary_and_refreshes_label() {
    let mut host = RangeStepHost::default();

    let outcome = select_higher_voltmeter_range(4, 5, &mut host);

    assert!(!outcome.changed);
    assert_eq!(outcome.selected_range, 4);
    assert_eq!(outcome.label, "Rng: 4 V");
    assert!(!host.events.iter().any(|event| event.starts_with("store:")));
    assert!(
        !host
            .events
            .iter()
            .any(|event| event.starts_with("backend-range:"))
    );
    assert_eq!(
        &host.events[host.events.len() - 2..],
        ["format:4:4", "label:Rng: 4 V"]
    );
}

#[test]
fn auto_range_button_maps_down_state_to_backend_command() {
    let mut host = RangeStepHost::default();

    assert_eq!(update_voltmeter_auto_range(true, &mut host), 0x6e);
    assert_eq!(update_voltmeter_auto_range(false, &mut host), 0x6f);
    assert_eq!(host.events, ["command:110", "command:111"]);
}

#[test]
fn destroy_voltmeter_stops_and_clears_backend_before_shared_resources() {
    let mut host = DestroyHost {
        backend_present: true,
        events: Vec::new(),
    };

    let backend_destroyed = destroy_voltmeter(&mut host);

    assert!(backend_destroyed);
    assert!(!host.backend_present);
    assert_eq!(
        host.events,
        ["stop", "destroy-backend", "clear-backend", "destroy-shared"]
    );
}

#[test]
fn destroy_voltmeter_without_backend_still_destroys_shared_resources() {
    let mut host = DestroyHost {
        backend_present: false,
        events: Vec::new(),
    };

    let backend_destroyed = destroy_voltmeter(&mut host);

    assert!(!backend_destroyed);
    assert_eq!(host.events, ["destroy-shared"]);
}

#[test]
fn resistance_selector_requests_mode_four() {
    let mut host = ModeRequestHost {
        events: Vec::new(),
        response: VoltmeterBackendModeResponse {
            accepted: true,
            mode: 4,
        },
        actual_mode: 4,
        supported_modes: Vec::new(),
        controls: None,
    };

    let outcome = select_resistance_mode(&mut host);

    assert_eq!(outcome.actual_mode, 4);
    assert_eq!(host.events.first().map(String::as_str), Some("request:4"));
    assert_eq!(
        host.controls
            .expect("actual mode must render")
            .selected_button,
        Some(VoltmeterModeButton::Resistance)
    );
}

#[test]
fn dc_current_selector_requests_mode_two() {
    let mut host = ModeRequestHost {
        events: Vec::new(),
        response: VoltmeterBackendModeResponse {
            accepted: true,
            mode: 2,
        },
        actual_mode: 2,
        supported_modes: Vec::new(),
        controls: None,
    };

    let outcome = select_dc_current_mode(&mut host);

    assert_eq!(outcome.actual_mode, 2);
    assert_eq!(host.events.first().map(String::as_str), Some("request:2"));
    assert_eq!(
        host.controls
            .expect("actual mode must render")
            .selected_button,
        Some(VoltmeterModeButton::DcCurrent)
    );
}

#[test]
fn frequency_selector_starts_at_frequency_mode_outside_family() {
    let mut host = ModeRequestHost {
        events: Vec::new(),
        response: VoltmeterBackendModeResponse {
            accepted: true,
            mode: 5,
        },
        actual_mode: 3,
        supported_modes: Vec::new(),
        controls: None,
    };

    let outcome = select_next_frequency_mode(&mut host);

    assert_eq!(outcome.requested_mode, 5);
    assert!(
        !host
            .events
            .iter()
            .any(|event| event.starts_with("supported:"))
    );
    assert!(host.events.iter().any(|event| event == "request:5"));
}

#[test]
fn frequency_selector_skips_unsupported_modes() {
    let mut host = ModeRequestHost {
        events: Vec::new(),
        response: VoltmeterBackendModeResponse {
            accepted: true,
            mode: 8,
        },
        actual_mode: 6,
        supported_modes: vec![8],
        controls: None,
    };

    let outcome = select_next_frequency_mode(&mut host);

    assert_eq!(outcome.requested_mode, 8);
    assert_eq!(
        &host.events[..3],
        ["read-actual", "supported:7", "supported:8"]
    );
    assert!(host.events.iter().any(|event| event == "request:8"));
}

#[test]
fn frequency_selector_wraps_and_stops_after_full_unsupported_cycle() {
    let mut host = ModeRequestHost {
        events: Vec::new(),
        response: VoltmeterBackendModeResponse {
            accepted: true,
            mode: 10,
        },
        actual_mode: 10,
        supported_modes: Vec::new(),
        controls: None,
    };

    let outcome = select_next_frequency_mode(&mut host);

    assert_eq!(outcome.requested_mode, 10);
    assert_eq!(
        host.events
            .iter()
            .filter(|event| event.starts_with("supported:"))
            .count(),
        6
    );
    assert!(host.events.iter().any(|event| event == "supported:5"));
    assert!(host.events.iter().any(|event| event == "request:10"));
}

#[test]
fn capacitance_selector_requests_mode_eleven_after_passive_cleanup() {
    let mut host = ModeRequestHost {
        events: Vec::new(),
        response: VoltmeterBackendModeResponse {
            accepted: true,
            mode: 11,
        },
        actual_mode: 11,
        supported_modes: Vec::new(),
        controls: None,
    };

    let outcome = select_capacitance_mode(&mut host);

    assert_eq!(outcome.actual_mode, 11);
    assert_eq!(
        &host.events[..3],
        ["end-passive", "close-passive-windows", "request:11"]
    );
    assert_eq!(
        host.controls
            .expect("actual mode must render")
            .selected_button,
        Some(VoltmeterModeButton::Capacitance)
    );
}

#[test]
fn inductance_selector_requests_mode_twelve_after_passive_cleanup() {
    let mut host = ModeRequestHost {
        events: Vec::new(),
        response: VoltmeterBackendModeResponse {
            accepted: true,
            mode: 12,
        },
        actual_mode: 12,
        supported_modes: Vec::new(),
        controls: None,
    };

    let outcome = select_inductance_mode(&mut host);

    assert_eq!(outcome.actual_mode, 12);
    assert_eq!(
        &host.events[..3],
        ["end-passive", "close-passive-windows", "request:12"]
    );
    assert_eq!(
        host.controls
            .expect("actual mode must render")
            .selected_button,
        Some(VoltmeterModeButton::Inductance)
    );
}

#[test]
fn impedance_selector_requests_mode_thirteen_after_passive_cleanup() {
    let mut host = ModeRequestHost {
        events: Vec::new(),
        response: VoltmeterBackendModeResponse {
            accepted: true,
            mode: 13,
        },
        actual_mode: 13,
        supported_modes: Vec::new(),
        controls: None,
    };

    let outcome = select_impedance_mode(&mut host);

    assert_eq!(outcome.actual_mode, 13);
    assert_eq!(
        &host.events[..3],
        ["end-passive", "close-passive-windows", "request:13"]
    );
    assert_eq!(
        host.controls
            .expect("actual mode must render")
            .selected_button,
        Some(VoltmeterModeButton::Impedance)
    );
}

#[test]
fn close_query_is_unchanged_outside_application_exit() {
    let mut host = CloseQueryHost {
        exiting: false,
        force_hide: true,
        session_active: false,
        warnings: Vec::new(),
    };

    let outcome = query_voltmeter_close(&mut host);

    assert_eq!(outcome, VoltmeterCloseQueryOutcome::Unchanged);
    assert!(host.warnings.is_empty());
}

#[test]
fn close_query_allows_active_session_on_normal_close_path() {
    let mut host = CloseQueryHost {
        exiting: true,
        force_hide: false,
        session_active: true,
        warnings: Vec::new(),
    };

    let outcome = query_voltmeter_close(&mut host);

    assert_eq!(outcome, VoltmeterCloseQueryOutcome::Allowed);
    assert!(host.warnings.is_empty());
}

#[test]
fn close_query_blocks_exit_and_shows_recovered_warning() {
    let mut host = CloseQueryHost {
        exiting: true,
        force_hide: true,
        session_active: true,
        warnings: Vec::new(),
    };

    let outcome = query_voltmeter_close(&mut host);

    assert_eq!(outcome, VoltmeterCloseQueryOutcome::Blocked);
    assert_eq!(host.warnings, [VOLTMETER_EXIT_WARNING]);
}

#[test]
fn show_voltmeter_disables_labxplorer_control_for_kind_two() {
    let mut host = ShowHost {
        instrument_kind: 2,
        backend_name: "LabXplorer",
        events: Vec::new(),
    };

    let outcome = show_voltmeter(&mut host);

    assert!(outcome.labxplorer_control_disabled);
    assert_eq!(
        host.events,
        [
            "rebuild",
            "control:false",
            "show-shared",
            "notify:1328:1000",
        ]
    );
}

#[test]
fn show_voltmeter_keeps_control_for_other_kind_or_name() {
    for (instrument_kind, backend_name) in [(1, "LabXplorer"), (2, "labxplorer")] {
        let mut host = ShowHost {
            instrument_kind,
            backend_name,
            events: Vec::new(),
        };

        let outcome = show_voltmeter(&mut host);

        assert!(!outcome.labxplorer_control_disabled);
        assert_eq!(host.events, ["rebuild", "show-shared", "notify:1328:1000"]);
    }
}

#[test]
fn resize_voltmeter_delegates_to_shared_measurement_form() {
    struct ResizeHost(bool);

    impl VoltmeterResizeHost for ResizeHost {
        fn resize_shared_measurement_form(&mut self) {
            self.0 = true;
        }
    }

    let mut host = ResizeHost(false);
    resize_voltmeter(&mut host);
    assert!(host.0);
}

#[test]
fn hide_voltmeter_clears_visibility_without_a_window() {
    let mut visible = true;

    hide_voltmeter(&mut visible);

    assert!(!visible);
}

#[test]
fn can_resize_voltmeter_uses_shared_measurement_constraints() {
    let policy = ResizePolicy {
        current_width: 900,
        reference_width: 900,
        layout_top: 600,
        plot_top: 100,
        preserve_aspect: true,
    };

    let decision = can_resize_voltmeter(
        policy,
        ResizeRequest {
            width: 500,
            height: 1_000,
        },
        800,
    );

    assert_eq!(
        decision,
        ResizeDecision {
            allowed: true,
            request: ResizeRequest {
                width: 600,
                height: 567,
            },
        }
    );
}

#[test]
fn probe_toggle_preserves_editor_and_instrument_callback_paths() {
    struct ProbeHost {
        editor_available: bool,
        events: Vec<&'static str>,
    }

    impl VoltmeterProbeHost for ProbeHost {
        fn schematic_editor_is_available(&self) -> bool {
            self.editor_available
        }

        fn end_current_schematic_command(&mut self) {
            self.events.push("end");
        }

        fn install_voltmeter_probe_command(&mut self) {
            self.events.push("install");
        }

        fn activate_voltmeter_probe(&mut self) {
            self.events.push("activate");
        }

        fn deactivate_voltmeter_probe(&mut self) {
            self.events.push("deactivate");
        }
    }

    let mut active_host = ProbeHost {
        editor_available: true,
        events: Vec::new(),
    };
    let active = toggle_voltmeter_probe(true, &mut active_host);
    assert_eq!(active_host.events, ["end", "install", "activate"]);
    assert_eq!(
        active,
        VoltmeterProbeToggleOutcome {
            enabled: true,
            editor_command_ended: true,
            probe_command_installed: true,
        }
    );

    let mut inactive_host = ProbeHost {
        editor_available: true,
        events: Vec::new(),
    };
    let inactive = toggle_voltmeter_probe(false, &mut inactive_host);
    assert_eq!(inactive_host.events, ["end", "deactivate"]);
    assert_eq!(
        inactive,
        VoltmeterProbeToggleOutcome {
            enabled: false,
            editor_command_ended: true,
            probe_command_installed: false,
        }
    );

    let mut unavailable_host = ProbeHost {
        editor_available: false,
        events: Vec::new(),
    };
    let unavailable = toggle_voltmeter_probe(true, &mut unavailable_host);
    assert_eq!(unavailable_host.events, ["activate"]);
    assert_eq!(
        unavailable,
        VoltmeterProbeToggleOutcome {
            enabled: true,
            editor_command_ended: false,
            probe_command_installed: false,
        }
    );
}
