use super::*;

fn settings() -> InteractiveModeSettings {
    InteractiveModeSettings {
        simulation_time_unit: 1.0,
        animation_time_unit: 2.0,
        single_shot_end_time: 3.0,
        sound_enabled: false,
        transient_initial_value_mode: 1,
    }
}

#[derive(Default)]
struct Refresher {
    calls: Vec<(f64, f64)>,
    fail: bool,
}

impl RuntimeTimingRefresher for Refresher {
    fn refresh(&mut self, simulation: f64, animation: f64) -> Result<(), String> {
        self.calls.push((simulation, animation));
        if self.fail {
            Err("Runtime refresh failed".into())
        } else {
            Ok(())
        }
    }
}

fn assert_close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() <= f64::EPSILON * expected.abs().max(1.0));
}

#[test]
fn fields_round_trip_the_three_recovered_radio_mappings() {
    for (stored, selected) in [(0, 2), (1, 0), (2, 1)] {
        let original = InteractiveModeSettings {
            transient_initial_value_mode: stored,
            ..settings()
        };
        let fields = Fields::from(&original);
        assert_eq!(fields.transient_mode_index, Some(selected));
        let mut saved = InteractiveModeSettings::default();
        fields
            .commit(
                &mut saved,
                &mut StandardFloatEditorParser,
                &mut InactiveRuntime,
            )
            .unwrap();
        assert_eq!(saved, original);
    }
}

#[test]
fn numeric_validation_preserves_the_recovered_inclusive_range() {
    let mut parser = StandardFloatEditorParser;
    for (source, expected) in [("-1e50", -1e50), ("0", 0.0), ("1e50", 1e50), ("2m", 0.002)] {
        assert_close(
            parser.parse(TimeField::SimulationTimeUnit, source).unwrap(),
            expected,
        );
    }
    for source in ["-1.1e50", "1.1e50", "NaN", "inf", "wrong"] {
        assert!(parser.parse(TimeField::SimulationTimeUnit, source).is_err());
    }
}

#[test]
fn failure_at_each_numeric_field_keeps_only_earlier_writes() {
    for fail_at in 0..3 {
        let mut saved = settings();
        let mut fields = Fields::from(&saved);
        let mut text = ["10".to_owned(), "20".to_owned(), "30".to_owned()];
        text[fail_at] = "invalid".into();
        fields.simulation_time_unit_text = text[0].clone();
        fields.animation_time_unit_text = text[1].clone();
        fields.single_shot_end_time_text = text[2].clone();
        fields.sound_enabled = true;
        fields.transient_mode_index = Some(1);
        let mut refresher = Refresher::default();
        let error = fields
            .commit(&mut saved, &mut StandardFloatEditorParser, &mut refresher)
            .unwrap_err();
        let expected_field = [
            TimeField::SimulationTimeUnit,
            TimeField::AnimationTimeUnit,
            TimeField::SingleShotEndTime,
        ][fail_at];
        assert!(matches!(error, CommitError::InvalidTime { field, .. } if field == expected_field));
        for (index, actual) in [
            saved.simulation_time_unit,
            saved.animation_time_unit,
            saved.single_shot_end_time,
        ]
        .into_iter()
        .enumerate()
        {
            let expected = if index < fail_at {
                [10.0, 20.0, 30.0][index]
            } else {
                [1.0, 2.0, 3.0][index]
            };
            assert_close(actual, expected);
        }
        assert!(!saved.sound_enabled);
        assert_eq!(saved.transient_initial_value_mode, 1);
        assert!(refresher.calls.is_empty());
    }
}

#[test]
fn refresh_failure_keeps_all_writes_and_missing_radio_maps_to_zero() {
    let mut saved = settings();
    let fields = Fields {
        simulation_time_unit_text: "2m".into(),
        animation_time_unit_text: "0".into(),
        single_shot_end_time_text: "-3".into(),
        sound_enabled: true,
        transient_mode_index: None,
    };
    let mut refresher = Refresher {
        fail: true,
        ..Refresher::default()
    };
    assert!(matches!(
        fields.commit(&mut saved, &mut StandardFloatEditorParser, &mut refresher),
        Err(CommitError::RuntimeRefresh(_))
    ));
    assert_close(saved.simulation_time_unit, 0.002);
    assert_close(saved.animation_time_unit, 0.0);
    assert_close(saved.single_shot_end_time, -3.0);
    assert!(saved.sound_enabled);
    assert_eq!(saved.transient_initial_value_mode, 0);
    assert_eq!(refresher.calls.len(), 1);
    assert_close(refresher.calls[0].0, saved.simulation_time_unit);
    assert_close(refresher.calls[0].1, saved.animation_time_unit);
}

#[test]
fn field_transport_round_trips_and_refuses_unknown_fields() {
    let fields = Fields::from(&settings());
    let mut value = serde_json::to_value(&fields).unwrap();
    assert!(value.get("simulationTimeUnitText").is_some());
    assert_eq!(
        serde_json::from_value::<Fields>(value.clone()).unwrap(),
        fields
    );
    value["unexpected"] = true.into();
    assert!(serde_json::from_value::<Fields>(value).is_err());
}

#[test]
fn transport_sized_radio_indexes_do_not_overflow_the_modulo_mapping() {
    let mut saved = settings();
    let mut fields = Fields::from(&saved);
    fields.transient_mode_index = Some(usize::MAX);
    fields
        .commit(
            &mut saved,
            &mut StandardFloatEditorParser,
            &mut InactiveRuntime,
        )
        .unwrap();
    assert_eq!(
        usize::from(saved.transient_initial_value_mode),
        (usize::MAX % 3 + 1) % 3
    );
}
