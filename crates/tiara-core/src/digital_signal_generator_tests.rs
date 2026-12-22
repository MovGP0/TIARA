use std::cell::RefCell;

use super::*;

#[derive(Default)]
struct SimulatorMock {
    prepare_result: bool,
    prepared: usize,
    captured: usize,
}

impl SimulatorRuntime for SimulatorMock {
    fn prepare(&mut self) -> bool {
        self.prepared += 1;
        self.prepare_result
    }

    fn capture_generated_time(&mut self, generated_time: &mut f64) {
        self.captured += 1;
        *generated_time = 2.5;
    }
}

#[derive(Default)]
struct SinkMock(Vec<u32>);

impl SimulatorCommandSink for SinkMock {
    fn send(&mut self, command: u32) {
        self.0.push(command);
    }
}

#[derive(Default)]
struct SettingsMock {
    trigger: Option<u32>,
    clock: Option<u32>,
    threshold: Option<u32>,
    writes: Vec<(&'static str, u32)>,
}

impl HardwareSettingsAdapter for SettingsMock {
    fn trigger_source(&mut self) -> Option<u32> {
        self.trigger
    }

    fn set_trigger_source(&mut self, source: u32) {
        self.writes.push(("trigger", source));
    }

    fn clock_source(&mut self) -> Option<u32> {
        self.clock
    }

    fn set_clock_source(&mut self, source: u32) {
        self.writes.push(("clock", source));
    }

    fn threshold_mode(&mut self) -> Option<u32> {
        self.threshold
    }

    fn set_threshold_mode(&mut self, mode: u32) {
        self.writes.push(("threshold", mode));
    }
}

struct RunMock {
    pattern: Vec<u32>,
    measurement_length: Option<u32>,
    active_steps: Vec<Option<u32>>,
    active_index: usize,
    step_result: bool,
    start_result: bool,
    step_calls: usize,
    start_calls: usize,
}

impl RunMock {
    fn with_steps(active_steps: Vec<Option<u32>>) -> Self {
        Self {
            pattern: Vec::new(),
            measurement_length: Some(3),
            active_steps,
            active_index: 0,
            step_result: true,
            start_result: true,
            step_calls: 0,
            start_calls: 0,
        }
    }
}

impl HardwareRunAdapter for RunMock {
    fn set_data_pattern(&mut self, words: &[u32]) {
        self.pattern = words.to_vec();
    }

    fn measurement_length(&mut self) -> Option<u32> {
        self.measurement_length
    }

    fn step(&mut self) -> bool {
        self.step_calls += 1;
        self.step_result
    }

    fn start(&mut self) -> bool {
        self.start_calls += 1;
        self.start_result
    }

    fn active_step(&mut self) -> Option<u32> {
        let value = self.active_steps.get(self.active_index).copied().flatten();
        self.active_index += 1;
        value
    }
}

fn hardware_model() -> HardwareGeneratorModel {
    HardwareGeneratorModel::new(
        vec!["T0".to_owned(), "T1".to_owned()],
        vec!["C0".to_owned(), "C1".to_owned()],
        vec!["L0".to_owned(), "L1".to_owned()],
        0.5,
        2,
    )
}

#[test]
fn local_threshold_accessors_keep_the_value_in_memory() {
    let mut model = LocalGeneratorModel::new(vec!["CMOS".to_owned(), "TTL".to_owned()]);

    model.set_threshold_mode(1);

    assert_eq!(model.threshold_modes(), ["CMOS", "TTL"]);
    assert_eq!(model.threshold_mode(), 1);
}

#[test]
fn generator_models_start_in_the_recovered_burst_mode() {
    let local = LocalGeneratorModel::new(Vec::new());
    let hardware = hardware_model();

    assert_eq!(local.mode(), GenerationMode::Burst);
    assert_eq!(hardware.mode(), GenerationMode::Burst);
    assert_eq!(GenerationMode::default(), GenerationMode::Burst);
}

#[test]
fn first_local_step_prepares_and_later_step_captures_time() {
    let mut model = LocalGeneratorModel::new(Vec::new());
    model.set_mode(GenerationMode::Step);
    let mut runtime = SimulatorMock {
        prepare_result: true,
        ..SimulatorMock::default()
    };
    let mut sink = SinkMock::default();

    assert!(model.dispatch_simulator(&mut runtime, Some(&mut sink)));
    assert!(model.dispatch_simulator(&mut runtime, Some(&mut sink)));

    assert_eq!(runtime.prepared, 1);
    assert_eq!(runtime.captured, 1);
    assert_eq!(sink.0, [SIMULATOR_RUN_COMMAND, SIMULATOR_STEP_COMMAND]);
    assert!((model.generated_time() - 2.5).abs() < f64::EPSILON);
    assert!(!model.reset_pending());
}

#[test]
fn failed_local_prepare_clears_reset_but_sends_no_command() {
    let mut model = LocalGeneratorModel::new(Vec::new());
    model.set_mode(GenerationMode::Step);
    let mut runtime = SimulatorMock::default();
    let mut sink = SinkMock::default();

    let status = model.dispatch_simulator(&mut runtime, Some(&mut sink));

    assert!(!status);
    assert!(sink.0.is_empty());
    assert!(!model.reset_pending());
    assert!(model.generated_time().abs() < f64::EPSILON);
}

#[test]
fn burst_sends_run_without_preparing_the_simulator() {
    let mut model = LocalGeneratorModel::new(Vec::new());
    model.set_mode(GenerationMode::Burst);
    let mut runtime = SimulatorMock::default();
    let mut sink = SinkMock::default();

    let status = model.dispatch_simulator(&mut runtime, Some(&mut sink));

    assert!(status);
    assert_eq!(runtime.prepared, 0);
    assert_eq!(runtime.captured, 0);
    assert_eq!(sink.0, [SIMULATOR_RUN_COMMAND]);
}

#[test]
fn hardware_setting_methods_return_lists_and_forward_indices() {
    let model = hardware_model();
    let mut adapter = SettingsMock {
        trigger: Some(2),
        clock: None,
        threshold: Some(4),
        ..SettingsMock::default()
    };

    assert_eq!(model.trigger_sources(), ["T0", "T1"]);
    assert_eq!(model.clock_sources(), ["C0", "C1"]);
    assert_eq!(model.threshold_modes(), ["L0", "L1"]);
    assert_eq!(model.trigger_source(&mut adapter), Some(2));
    assert_eq!(model.clock_source(&mut adapter), None);
    assert_eq!(model.threshold_mode(&mut adapter), Some(4));
    model.set_trigger_source(&mut adapter, 7);
    model.set_clock_source(&mut adapter, 8);
    model.set_threshold_mode(&mut adapter, 9);

    assert_eq!(
        adapter.writes,
        [("trigger", 7), ("clock", 8), ("threshold", 9)]
    );
}

#[test]
fn output_packer_samples_inside_each_step_and_uses_two_bits_per_channel() {
    let moments = RefCell::new(Vec::new());
    let first = |moment| {
        moments.borrow_mut().push(moment);
        0
    };
    let second = |_| 1;
    let channels: [Option<&dyn DigitalWaveform>; 3] = [Some(&first), Some(&second), None];

    let words = pack_output_words(2, 100.0, &channels, &|raw| raw + 1);

    assert_eq!(words, [9, 9]);
    assert_eq!(*moments.borrow(), [1.0, 101.0]);
}

#[test]
fn hardware_step_submits_dirty_pattern_and_records_progress_time() {
    let mut model = hardware_model();
    model.set_mode(GenerationMode::Step);
    let channel = |_| 0;
    let channels: [Option<&dyn DigitalWaveform>; 1] = [Some(&channel)];
    let mut adapter = RunMock::with_steps(vec![Some(2)]);
    let mut no_events = || true;

    let status = model.run(
        &mut adapter,
        &channels,
        &|raw| raw + 1,
        false,
        &mut no_events,
    );

    assert_eq!(status, Ok(true));
    assert_eq!(adapter.pattern, [1, 1]);
    assert_eq!(adapter.step_calls, 1);
    assert_eq!(adapter.start_calls, 0);
    assert!(!model.pattern_dirty());
    assert!(model.running());
    assert!((model.generated_time() - 1.0).abs() < f64::EPSILON);
}

#[test]
fn hardware_burst_pumps_until_the_last_measurement_step() {
    let mut model = hardware_model();
    model.set_mode(GenerationMode::Burst);
    let mut adapter = RunMock::with_steps(vec![Some(0), Some(1), Some(2)]);
    let mut pumps = 0;
    let mut process_events = || {
        pumps += 1;
        true
    };

    let status = model.run(&mut adapter, &[], &|raw| raw, true, &mut process_events);

    assert_eq!(status, Ok(true));
    assert_eq!(adapter.start_calls, 1);
    assert_eq!(pumps, 2);
    assert!(!model.running());
    assert!((model.generated_time() - 1.0).abs() < f64::EPSILON);
}

#[test]
fn hardware_burst_observes_stop_after_pumping_one_more_progress_value() {
    let mut model = hardware_model();
    model.set_mode(GenerationMode::Burst);
    let mut adapter = RunMock::with_steps(vec![Some(0), Some(1)]);
    let mut process_events = || false;

    let status = model.run(&mut adapter, &[], &|raw| raw, true, &mut process_events);

    assert_eq!(status, Ok(true));
    assert_eq!(adapter.active_index, 2);
    assert!(!model.running());
    assert!((model.generated_time() - 0.5).abs() < f64::EPSILON);
}

#[test]
fn missing_hardware_telemetry_is_an_explicit_error() {
    let mut model = hardware_model();
    let mut adapter = RunMock::with_steps(vec![Some(0)]);
    adapter.measurement_length = None;
    let mut no_events = || true;

    let result = model.run(&mut adapter, &[], &|raw| raw, false, &mut no_events);

    assert_eq!(result, Err(HardwareRunError::MissingMeasurementLength));
    assert!(!model.running());
    assert!(!model.pattern_dirty());
}

#[derive(Default)]
struct RoutingMock {
    activated: Vec<usize>,
    detached: Vec<usize>,
    applied_states: Vec<bool>,
}

impl ChannelRoutingAdapter for RoutingMock {
    fn detach_channel(&mut self, channel_index: usize) {
        self.detached.push(channel_index);
    }

    fn activate_channel(&mut self, channel_index: usize) {
        self.activated.push(channel_index);
    }

    fn apply_all_channels(&mut self, channels: &[GeneratorChannel]) {
        self.applied_states = channels.iter().map(GeneratorChannel::enabled).collect();
    }
}

#[derive(Default)]
struct DisplayMock(Vec<DisplayScroll>);

impl SignalDisplayAdapter for DisplayMock {
    fn scroll(&mut self, direction: DisplayScroll) {
        self.0.push(direction);
    }
}

#[derive(Default)]
struct EditorMock(Option<f64>);

impl CoordinateEditorAdapter for EditorMock {
    fn set_value(&mut self, value: f64) {
        self.0 = Some(value);
    }
}

#[test]
fn active_indexes_count_only_prior_enabled_channels() {
    let mut channels = [
        GeneratorChannel::new(true),
        GeneratorChannel::new(false),
        GeneratorChannel::new(true),
        GeneratorChannel::new(true),
    ];

    recompute_active_channel_indexes(&mut channels);

    let indexes: Vec<_> = channels
        .iter()
        .map(GeneratorChannel::active_index)
        .collect();
    assert_eq!(indexes, [0, 1, 1, 2]);
}

#[test]
fn channel_toggle_without_a_selection_is_a_complete_no_op() {
    let mut model = ChannelControlModel::new(
        vec![GeneratorChannel::new(true), GeneratorChannel::new(false)],
        Vec::new(),
    );
    let mut routing = RoutingMock::default();

    let changed = model.apply_enabled(false, &mut routing);

    assert_eq!(changed, Ok(false));
    assert!(model.channels()[0].enabled());
    assert!(routing.activated.is_empty());
    assert!(routing.detached.is_empty());
    assert!(routing.applied_states.is_empty());
}

#[test]
fn single_channel_toggle_reindexes_and_forwards_only_that_state() {
    let mut model = ChannelControlModel::new(
        vec![GeneratorChannel::new(true), GeneratorChannel::new(true)],
        Vec::new(),
    );
    model.select_channel(Some(0));
    let mut routing = RoutingMock::default();

    let changed = model.apply_enabled(false, &mut routing);

    assert_eq!(changed, Ok(true));
    assert!(!model.channels()[0].enabled());
    assert_eq!(model.channels()[1].active_index(), 0);
    assert_eq!(routing.detached, [0]);
    assert!(routing.activated.is_empty());
    assert!(routing.applied_states.is_empty());
}

#[test]
fn group_toggle_uses_the_inclusive_range_and_applies_all_channels() {
    let mut model = ChannelControlModel::new(
        vec![
            GeneratorChannel::new(true),
            GeneratorChannel::new(false),
            GeneratorChannel::new(false),
            GeneratorChannel::new(true),
        ],
        vec![ChannelGroup::new(1, 2, false)],
    );
    model.select_group(Some(0));
    let mut routing = RoutingMock::default();

    let changed = model.apply_enabled(true, &mut routing);

    assert_eq!(changed, Ok(true));
    assert!(model.groups()[0].enabled());
    assert_eq!(routing.applied_states, [true, true, true, true]);
    assert_eq!(model.channels()[3].active_index(), 3);
    assert!(routing.activated.is_empty());
    assert!(routing.detached.is_empty());
}

#[test]
fn empty_group_range_still_updates_the_group_and_bulk_routing() {
    let mut model = ChannelControlModel::new(
        vec![GeneratorChannel::new(true)],
        vec![ChannelGroup::new(1, 0, false)],
    );
    model.select_group(Some(0));
    let mut routing = RoutingMock::default();

    let changed = model.apply_enabled(true, &mut routing);

    assert_eq!(changed, Ok(true));
    assert!(model.groups()[0].enabled());
    assert_eq!(routing.applied_states, [true]);
}

#[test]
fn display_scroll_bridges_forward_each_direction_once() {
    let model = DisplayControlModel::new(1.25, 8.5);
    let mut display = DisplayMock::default();

    model.scroll_up(&mut display);
    model.scroll_down(&mut display);
    model.scroll_right(&mut display);
    model.scroll_left(&mut display);

    assert_eq!(
        display.0,
        [
            DisplayScroll::Up,
            DisplayScroll::Down,
            DisplayScroll::Right,
            DisplayScroll::Left,
        ]
    );
}

#[test]
fn coordinate_buttons_forward_the_stored_bound_unchanged() {
    let model = DisplayControlModel::new(1.25, 8.5);
    let mut editor = EditorMock::default();

    model.show_left_bound(&mut editor);
    assert!(matches!(editor.0, Some(value) if (value - 1.25).abs() < f64::EPSILON));
    model.show_right_bound(&mut editor);
    assert!(matches!(editor.0, Some(value) if (value - 8.5).abs() < f64::EPSILON));
}
