use super::*;

#[derive(Default)]
struct SettingsMock {
    writes: Vec<(SettingCategory, u32)>,
}

impl GeneratorSettingsAdapter for SettingsMock {
    fn choices(&mut self, category: SettingCategory) -> Vec<String> {
        vec![format!("{category:?} 0"), format!("{category:?} 1")]
    }

    fn current_index(&mut self, _category: SettingCategory) -> Option<u32> {
        Some(1)
    }

    fn set_index(&mut self, category: SettingCategory, index: u32) {
        self.writes.push((category, index));
    }
}

#[test]
fn settings_display_has_a_down_guard_and_selection_routes_to_all_down_categories() {
    let mut model = SettingsControlModel::default();
    let mut adapter = SettingsMock::default();

    assert!(!model.show_clock(false, &mut adapter));
    assert!(model.items().is_empty());
    assert!(model.show_clock(true, &mut adapter));
    model.set_down(SettingCategory::ThresholdMode, true);
    assert!(model.apply_selection(Some(3), &mut adapter));

    assert_eq!(model.selected(), Some(1));
    assert_eq!(
        adapter.writes,
        [
            (SettingCategory::ClockSource, 3),
            (SettingCategory::ThresholdMode, 3),
        ]
    );
}

#[derive(Default)]
struct WaveformMock {
    applied: Vec<(usize, WaveformEditOperation, Vec<u8>)>,
    rebuilds: usize,
    refreshes: usize,
}

impl WaveformEditAdapter for WaveformMock {
    fn parse_pattern(&mut self, pattern: &str) -> Vec<u8> {
        pattern.bytes().collect()
    }

    fn apply(&mut self, channel_index: usize, operation: WaveformEditOperation, pattern: &[u8]) {
        self.applied
            .push((channel_index, operation, pattern.to_vec()));
    }

    fn rebuild_plot_data(&mut self) {
        self.rebuilds += 1;
    }

    fn refresh_active_channels(&mut self) {
        self.refreshes += 1;
    }
}

#[test]
fn waveform_dispatch_uses_inclusive_group_order_and_wrappers_refresh() {
    let mut model = WaveformEditModel::default();
    model.select_group(Some((1, 2)));
    let mut adapter = WaveformMock::default();

    model.set("HL".to_owned(), &mut adapter);

    assert_eq!(adapter.applied.len(), 2);
    assert_eq!(adapter.applied[0].0, 1);
    assert_eq!(adapter.applied[1].0, 2);
    assert_eq!(adapter.applied[0].1, WaveformEditOperation::Set);
    assert_eq!(adapter.rebuilds, 1);
    assert_eq!(adapter.refreshes, 1);
}

#[test]
fn waveform_dispatch_without_a_group_only_rebuilds_plot_data() {
    let model = WaveformEditModel::default();
    let mut adapter = WaveformMock::default();

    model.dispatch(WaveformEditOperation::Delete, &mut adapter);

    assert!(adapter.applied.is_empty());
    assert_eq!(adapter.rebuilds, 1);
    assert_eq!(adapter.refreshes, 0);
}

fn transition(time: f64, state: u8) -> DigitalTransition {
    DigitalTransition { time, state }
}

fn waveform() -> DigitalTransitionList {
    DigitalTransitionList::new(vec![
        transition(0.0, 0),
        transition(2.0, 1),
        transition(4.0, 0),
        transition(6.0, 1),
        transition(10.0, 0),
    ])
}

#[test]
fn insert_shifts_later_transitions_and_restores_the_anchor_state() {
    let mut waveform = waveform();

    waveform.insert_interval(3.0, 5.0, 0);

    assert_eq!(
        waveform.transitions(),
        [
            transition(0.0, 0),
            transition(2.0, 1),
            transition(3.0, 0),
            transition(5.0, 1),
            transition(6.0, 0),
            transition(8.0, 1),
            transition(12.0, 0),
        ]
    );
}

#[test]
fn insert_with_the_anchor_state_only_creates_time() {
    let mut waveform = waveform();

    waveform.insert_interval(3.0, 5.0, 1);

    assert_eq!(
        waveform.transitions(),
        [
            transition(0.0, 0),
            transition(2.0, 1),
            transition(6.0, 0),
            transition(8.0, 1),
            transition(12.0, 0),
        ]
    );
}

#[test]
fn set_replaces_interior_transitions_and_preserves_the_end_state() {
    let mut waveform = waveform();

    waveform.set_interval(1.0, 5.0, 1);

    assert_eq!(
        waveform.transitions(),
        [
            transition(0.0, 0),
            transition(1.0, 1),
            transition(5.0, 0),
            transition(6.0, 1),
            transition(10.0, 0),
        ]
    );
}

#[test]
fn reversed_set_handles_equal_and_different_boundary_states() {
    let mut equal_unchanged = waveform();
    equal_unchanged.set_interval(5.0, 1.0, 0);
    assert_eq!(equal_unchanged, waveform());

    let mut equal_changed = waveform();
    equal_changed.set_interval(5.0, 1.0, 1);
    assert!(
        equal_changed
            .transitions()
            .iter()
            .any(|transition| (transition.time - 5.0).abs() < f64::EPSILON)
    );

    let mut different_matching = waveform();
    different_matching.set_interval(3.0, 1.0, 1);
    assert!(
        different_matching
            .transitions()
            .iter()
            .any(|transition| (transition.time - 1.0).abs() < f64::EPSILON)
    );

    let mut different_replaced = waveform();
    different_replaced.set_interval(3.0, 1.0, 0);
    assert!(
        different_replaced
            .transitions()
            .iter()
            .any(|transition| (transition.time - 3.0).abs() < f64::EPSILON)
    );
}

#[test]
fn delete_closes_the_time_gap_without_a_redundant_boundary() {
    let mut waveform = waveform();

    waveform.delete_interval(1.0, 5.0);

    assert_eq!(
        waveform.transitions(),
        [transition(0.0, 0), transition(2.0, 1), transition(6.0, 0),]
    );
}

#[test]
fn delete_preserves_a_different_end_state_at_the_start() {
    let mut waveform = waveform();

    waveform.delete_interval(1.0, 3.0);

    assert_eq!(
        waveform.transitions(),
        [
            transition(0.0, 0),
            transition(1.0, 1),
            transition(2.0, 0),
            transition(4.0, 1),
            transition(8.0, 0),
        ]
    );
}

#[test]
fn repeat_copies_segments_and_clips_at_the_measurement_end() {
    let mut waveform = DigitalTransitionList::new(vec![
        transition(0.0, 0),
        transition(2.0, 1),
        transition(4.0, 0),
        transition(8.0, 1),
    ]);

    waveform.repeat_interval(0.0, 4.0, 10.0, 2);

    assert_eq!(
        waveform.transitions(),
        [
            transition(0.0, 0),
            transition(2.0, 1),
            transition(4.0, 0),
            transition(6.0, 1),
            transition(8.0, 0),
            transition(8.0, 1),
            transition(8.0, 0),
            transition(10.0, 1),
        ]
    );
}

#[test]
fn missing_anchors_ignored_state_and_zero_repeat_are_no_ops() {
    let original = waveform();
    let mut changed = original.clone();
    changed.insert_interval(-2.0, -1.0, 1);
    changed.insert_interval(1.0, 2.0, IGNORED_LOGIC_STATE);
    changed.set_interval(1.0, 2.0, IGNORED_LOGIC_STATE);
    changed.repeat_interval(0.0, 2.0, 10.0, 0);
    assert_eq!(changed, original);
}

#[derive(Default)]
struct AxisMock {
    labels: Vec<(&'static str, &'static str)>,
    rebuilds: usize,
    applies: usize,
}

impl AxisDisplayAdapter for AxisMock {
    fn rebuild_channel_plots(&mut self, _mode: AxisMode, _period: f64) {
        self.rebuilds += 1;
    }

    fn set_axis_label(&mut self, title: &'static str, unit: &'static str) {
        self.labels.push((title, unit));
    }

    fn reindex_and_apply_channels(&mut self) {
        self.applies += 1;
    }
}

#[test]
fn axis_modes_scale_bounds_and_cursors_only_on_a_real_transition() {
    let mut model = AxisModeModel::new(AxisMode::Click, 1.0, 4.0, 2.0, 3.0);
    let mut display = AxisMock::default();

    assert!(model.switch_to_time(true, 0.5, &mut display));
    assert!(!model.switch_to_time(true, 0.5, &mut display));
    assert!((model.right - 2.0).abs() < f64::EPSILON);
    assert!(model.switch_to_click(true, 0.5, &mut display));
    assert!((model.right - 4.0).abs() < f64::EPSILON);
    assert_eq!(display.labels, [("Time", "[s]"), ("Click", "")]);
    assert_eq!(display.applies, 2);
}

struct ExecutionMock {
    mode: GenerationMode,
    status: bool,
    generated_time: f64,
    stops: usize,
}

impl GeneratorExecutionAdapter for ExecutionMock {
    fn mode(&self) -> GenerationMode {
        self.mode
    }

    fn start(&mut self) -> bool {
        self.status
    }

    fn stop(&mut self) {
        self.stops += 1;
    }

    fn generated_time(&self) -> f64 {
        self.generated_time
    }

    fn period(&self) -> f64 {
        0.5
    }

    fn length(&self) -> u32 {
        4
    }
}

#[derive(Default)]
struct RunUiMock {
    pumps: usize,
    completions: usize,
}

impl RunUiAdapter for RunUiMock {
    fn copy_current_interval_to_trace(&mut self, _generated_time: f64) {}

    fn pump_for_ten_milliseconds(&mut self) {
        self.pumps += 1;
    }

    fn complete_run(&mut self) {
        self.completions += 1;
    }
}

#[test]
fn step_below_the_time_bound_uses_the_short_path_and_clears_run_state() {
    let mut coordinator = RunCoordinator::default();
    let mut backend = ExecutionMock {
        mode: GenerationMode::Step,
        status: true,
        generated_time: 1.5,
        stops: 0,
    };
    let mut ui = RunUiMock::default();

    let outcome = coordinator.start_or_step(&mut backend, &mut ui);

    assert_eq!(outcome, RunOutcome::StepContinues);
    assert!(!coordinator.running());
    assert_eq!(ui.pumps, 1);
    assert_eq!(ui.completions, 0);
}

#[test]
fn stop_is_guarded_by_run_state_but_always_changes_button_policy() {
    let mut coordinator = RunCoordinator::default();
    let mut backend = ExecutionMock {
        mode: GenerationMode::Burst,
        status: true,
        generated_time: 0.0,
        stops: 0,
    };

    assert!(!coordinator.request_stop(&mut backend));

    assert!(!coordinator.buttons().stop_allows_all_up);
    assert_eq!(backend.stops, 0);
}
