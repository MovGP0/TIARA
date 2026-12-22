use super::*;

#[test]
fn time_fields_have_stable_labels() {
    assert_eq!(
        TimeField::SimulationTimeUnit.to_string(),
        "Simulation time unit"
    );
    assert_eq!(
        TimeField::AnimationTimeUnit.to_string(),
        "Animation time unit"
    );
    assert_eq!(
        TimeField::SingleShotEndTime.to_string(),
        "Single-shot end time"
    );
}

#[derive(Default)]
struct RecordingRefresher {
    calls: Vec<(f64, f64)>,
    error: Option<String>,
}

impl RuntimeTimingRefresher for RecordingRefresher {
    fn refresh(
        &mut self,
        simulation_time_unit: f64,
        animation_time_unit: f64,
    ) -> Result<(), String> {
        self.calls.push((simulation_time_unit, animation_time_unit));
        self.error.clone().map_or(Ok(()), Err)
    }
}

fn settings() -> InteractiveModeSettings {
    InteractiveModeSettings {
        simulation_time_unit: 1.0,
        animation_time_unit: 2.0,
        single_shot_end_time: 3.0,
        sound_enabled: false,
        transient_initial_value_mode: 1,
    }
}

fn assert_close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() <= f64::EPSILON * expected.abs().max(1.0));
}

#[test]
fn form_create_loads_globals_inverse_mode_mapping_and_help_context() {
    let mut options = settings();

    for (stored, expected_index) in [(0, 2), (1, 0), (2, 1)] {
        options.transient_initial_value_mode = stored;
        let window = Window::new(options);

        assert_eq!(window.fields.simulation_time_unit_text, "1");
        assert_eq!(window.fields.animation_time_unit_text, "2");
        assert_eq!(window.fields.single_shot_end_time_text, "3");
        assert!(!window.fields.sound_enabled);
        assert_eq!(window.fields.transient_mode_index, Some(expected_index));
        assert_eq!(window.help_context, HELP_CONTEXT);
    }
}

#[test]
fn successful_ok_parses_engineering_values_maps_mode_and_refreshes() {
    let mut options = settings();
    let mut window = Window::new(options);
    window.update(Message::SimulationTimeUnitChanged("2m".into()));
    window.update(Message::AnimationTimeUnitChanged("500u".into()));
    window.update(Message::SingleShotEndTimeChanged("4k".into()));
    window.update(Message::SoundEnabledChanged(true));
    window.update(Message::TransientModeSelected(1));
    let mut parser = StandardFloatEditorParser;
    let mut refresher = RecordingRefresher::default();

    let result = window.commit(&mut options, &mut parser, &mut refresher);

    assert_eq!(result, Ok(()));
    assert_close(options.simulation_time_unit, 0.002);
    assert_close(options.animation_time_unit, 0.0005);
    assert_close(options.single_shot_end_time, 4_000.0);
    assert!(options.sound_enabled);
    assert_eq!(options.transient_initial_value_mode, 2);
    assert_eq!(refresher.calls.len(), 1);
    assert_close(refresher.calls[0].0, 0.002);
    assert_close(refresher.calls[0].1, 0.0005);
}

#[test]
fn second_parser_failure_preserves_the_first_immediate_write() {
    let mut options = settings();
    let mut window = Window::new(options);
    window.update(Message::SimulationTimeUnitChanged("10".into()));
    window.update(Message::AnimationTimeUnitChanged("not-a-time".into()));
    window.update(Message::SingleShotEndTimeChanged("30".into()));
    window.update(Message::SoundEnabledChanged(true));
    let mut parser = StandardFloatEditorParser;
    let mut refresher = RecordingRefresher::default();

    let result = window.commit(&mut options, &mut parser, &mut refresher);

    assert!(matches!(
        result,
        Err(CommitError::InvalidTime {
            field: TimeField::AnimationTimeUnit,
            ..
        })
    ));
    assert_close(options.simulation_time_unit, 10.0);
    assert_close(options.animation_time_unit, 2.0);
    assert_close(options.single_shot_end_time, 3.0);
    assert!(!options.sound_enabled);
    assert!(refresher.calls.is_empty());
}

#[test]
fn refresh_failure_occurs_after_all_option_writes() {
    let mut options = settings();
    let mut window = Window::new(options);
    window.update(Message::SimulationTimeUnitChanged("6".into()));
    window.update(Message::AnimationTimeUnitChanged("0".into()));
    window.update(Message::SingleShotEndTimeChanged("8".into()));
    window.update(Message::SoundEnabledChanged(true));
    window.update(Message::TransientModeSelected(2));
    let mut parser = StandardFloatEditorParser;
    let mut refresher = RecordingRefresher {
        error: Some("engine rejected ratio".into()),
        ..RecordingRefresher::default()
    };

    let result = window.commit(&mut options, &mut parser, &mut refresher);

    assert_eq!(
        result,
        Err(CommitError::RuntimeRefresh(
            "engine rejected ratio".to_owned()
        ))
    );
    assert_close(options.simulation_time_unit, 6.0);
    assert_close(options.animation_time_unit, 0.0);
    assert_close(options.single_shot_end_time, 8.0);
    assert!(options.sound_enabled);
    assert_eq!(options.transient_initial_value_mode, 0);
    assert_eq!(refresher.calls.len(), 1);
    assert_close(refresher.calls[0].0, 6.0);
    assert_close(refresher.calls[0].1, 0.0);
}

#[test]
fn missing_radio_selection_maps_to_stored_zero() {
    let mut options = settings();
    let mut window = Window::new(options);
    window.fields.transient_mode_index = None;
    let mut parser = StandardFloatEditorParser;
    let mut refresher = InactiveRuntime;

    assert_eq!(
        window.commit(&mut options, &mut parser, &mut refresher),
        Ok(())
    );
    assert_eq!(options.transient_initial_value_mode, 0);
}

#[test]
fn cancel_discards_staged_edits_and_standard_parser_enforces_range() {
    let options = settings();
    let mut window = Window::new(options);
    window.update(Message::SimulationTimeUnitChanged("1e51".into()));
    window.update(Message::CancelRequested);

    assert_eq!(
        window.take_requested_action(),
        Some(RequestedAction::Cancel)
    );
    assert_eq!(options, settings());

    let mut committed = options;
    let mut parser = StandardFloatEditorParser;
    let mut refresher = InactiveRuntime;
    assert!(
        window
            .commit(&mut committed, &mut parser, &mut refresher)
            .is_err()
    );
    assert_eq!(committed, options);
}
