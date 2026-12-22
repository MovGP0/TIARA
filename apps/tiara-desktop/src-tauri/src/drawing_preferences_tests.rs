use super::*;

fn custom() -> DrawingPreferencesState {
    DrawingPreferencesState {
        owner: Owner {
            active_type: 5,
            preferences: Preferences {
                drawing_type: DrawingType::Bode,
                left_limit: 12.5,
                right_limit: 91.0,
                parameter_unit: "custom x".into(),
                result_unit: "custom y".into(),
                parameter_name: "input".into(),
                result_name: "output".into(),
                subdivisions: 77,
                retained_settings: vec![1, 2, 3],
            },
        },
        active: None,
    }
}

#[test]
fn opening_preserves_custom_values_and_exposes_exact_mode_order_and_internal_values() {
    let mut state = custom();
    let info = state.open();
    assert_eq!(info.controls.parameter_unit, "custom x");
    assert_eq!(info.controls.left_limit, "12.5");
    assert_eq!(info.controls.right_limit, "91");
    assert_eq!(info.controls.subdivisions, "77");
    assert_eq!(info.controls.drawing_type, DrawingType::Bode);
    assert!(info.limits_enabled);
    assert_eq!(
        info.choices
            .map(|choice| (choice.label, choice.value as u8)),
        [
            ("Lin-Lin", 0),
            ("Log-Lin", 1),
            ("Bode", 2),
            ("Amplitude & Phase", 3),
            ("Fourier", 5)
        ]
    );
    assert_eq!(state.owner.active_type, 5);
}

#[test]
fn every_mode_loads_its_reference_preset_without_changing_owner_or_staged_preferences() {
    let mut state = custom();
    let info = state.open();
    let original = state.owner.preferences.clone();
    for mode in DrawingType::ALL {
        let reply = state
            .change(
                &info.session,
                DrawingPreferencesAction::Mode { value: mode },
            )
            .unwrap();
        let controls = reply.info.unwrap();
        let frequency = matches!(
            mode,
            DrawingType::Bode | DrawingType::AmplitudeAndPhase | DrawingType::Fourier
        );
        assert_eq!(controls.controls.drawing_type, mode);
        assert_eq!(
            controls.controls.left_limit,
            if frequency { "10000" } else { "0" }
        );
        assert_eq!(
            controls.controls.right_limit,
            if frequency { "1000000" } else { "0.00002" }
        );
        assert_eq!(
            controls.controls.parameter_unit,
            if frequency { "Hz" } else { "s" }
        );
        assert_eq!(
            controls.controls.result_unit,
            if frequency { "dB|deg" } else { "V" }
        );
        assert_eq!(
            controls.controls.parameter_name,
            if frequency { "s" } else { "t" }
        );
        assert_eq!(controls.controls.result_name, "Out");
        assert_eq!(controls.controls.subdivisions, "100");
        assert_eq!(controls.limits_enabled, mode != DrawingType::Fourier);
        assert_eq!(state.owner.preferences, original);
        assert_eq!(state.active.as_ref().unwrap().staging, original);
        assert_eq!(state.owner.active_type, 5);
    }
}

#[test]
fn accept_commits_all_controls_with_unicode_character_limits_and_retains_private_settings() {
    let mut state = custom();
    let info = state.open();
    let controls = DrawingControls {
        drawing_type: DrawingType::Fourier,
        parameter_unit: "界".repeat(45),
        result_unit: "🎛".repeat(44),
        parameter_name: "z".repeat(41),
        result_name: "out".into(),
        left_limit: "1.25".into(),
        right_limit: "8.5".into(),
        subdivisions: "64".into(),
    };
    let reply = state
        .change(&info.session, DrawingPreferencesAction::Accept { controls })
        .unwrap();
    assert!(reply.info.is_none());
    assert!(reply.error.is_none());
    assert_eq!(state.owner.preferences.retained_settings, [1, 2, 3]);
    assert_eq!(state.owner.active_type, 5);
    let reopened = state.open();
    assert_eq!(reopened.controls.parameter_unit, "界".repeat(40));
    assert_eq!(reopened.controls.result_unit, "🎛".repeat(40));
    assert_eq!(reopened.controls.parameter_name, "z".repeat(40));
    assert_eq!(reopened.controls.result_name, "out");
    assert_eq!(reopened.controls.left_limit, "1.25");
    assert_eq!(reopened.controls.right_limit, "8.5");
    assert_eq!(reopened.controls.subdivisions, "64");
    assert_eq!(reopened.controls.drawing_type as u8, 5);
    assert!(!reopened.limits_enabled);
}

#[test]
fn invalid_numeric_controls_report_only_first_error_preserve_owner_and_allow_a_corrected_attempt() {
    for (left, right, count, expected) in [
        (
            "bad",
            "also bad",
            "invalid",
            "Left limit is not a valid number.",
        ),
        ("0", "bad", "invalid", "Right limit is not a valid number."),
        (
            "0",
            "1",
            "2.5",
            "Interval subdivision is not a valid integer.",
        ),
        (
            "0",
            "1",
            "2147483648",
            "Interval subdivision is not a valid integer.",
        ),
    ] {
        let mut state = custom();
        let info = state.open();
        let original = state.owner.preferences.clone();
        let mut controls = info.controls;
        controls.left_limit = left.into();
        controls.right_limit = right.into();
        controls.subdivisions = count.into();
        let reply = state
            .change(&info.session, DrawingPreferencesAction::Accept { controls })
            .unwrap();
        assert_eq!(reply.error.as_deref(), Some(expected));
        assert_eq!(state.owner.preferences, original);
        let mut controls = reply.info.unwrap().controls;
        assert_eq!(controls.left_limit, left);
        controls.left_limit = "3".into();
        controls.right_limit = "4".into();
        controls.subdivisions = "5".into();
        assert!(
            state
                .change(&info.session, DrawingPreferencesAction::Accept { controls })
                .unwrap()
                .info
                .is_none()
        );
        assert_eq!(state.open().controls.left_limit, "3");
    }
}

#[test]
fn defaults_change_live_type_immediately_but_cancel_keeps_saved_owner_preferences() {
    let mut state = custom();
    let original = state.owner.preferences.clone();
    let info = state.open();
    let defaults = state
        .change(&info.session, DrawingPreferencesAction::Defaults {})
        .unwrap()
        .info
        .unwrap();
    assert_eq!(state.owner.active_type, 0);
    assert_eq!(state.owner.preferences, original);
    assert_eq!(defaults.controls.drawing_type, DrawingType::LinearLinear);
    assert_eq!(defaults.controls.left_limit, "0");
    assert_eq!(defaults.controls.right_limit, "0.00002");
    assert_eq!(
        state.active.as_ref().unwrap().staging.retained_settings,
        [1, 2, 3]
    );
    state
        .change(&info.session, DrawingPreferencesAction::Cancel {})
        .unwrap();
    assert_eq!(state.owner.preferences, original);
    assert_eq!(state.owner.active_type, 0);
    assert_eq!(state.open().controls.parameter_unit, "custom x");
}

#[test]
fn defaults_can_be_committed_without_losing_retained_settings() {
    let mut state = custom();
    let info = state.open();
    let defaults = state
        .change(&info.session, DrawingPreferencesAction::Defaults {})
        .unwrap()
        .info
        .unwrap();
    state
        .change(
            &info.session,
            DrawingPreferencesAction::Accept {
                controls: defaults.controls,
            },
        )
        .unwrap();
    assert_eq!(
        state.owner.preferences,
        Preferences {
            retained_settings: vec![1, 2, 3],
            ..Preferences::default()
        }
    );
}

#[test]
fn cancel_discards_mode_edits_and_closed_replaced_or_foreign_sessions_are_rejected() {
    let mut state = custom();
    let first = state.open();
    let second = state.open();
    assert!(
        state
            .change(&first.session, DrawingPreferencesAction::Defaults {})
            .is_err()
    );
    state
        .change(
            &second.session,
            DrawingPreferencesAction::Mode {
                value: DrawingType::Fourier,
            },
        )
        .unwrap();
    state
        .change(&second.session, DrawingPreferencesAction::Cancel {})
        .unwrap();
    assert!(
        state
            .change(&second.session, DrawingPreferencesAction::Defaults {})
            .is_err()
    );
    assert_eq!(state.open().controls.drawing_type, DrawingType::Bode);
    let mut foreign = DrawingPreferencesState::default();
    foreign.open();
    assert!(
        foreign
            .change(&second.session, DrawingPreferencesAction::Cancel {})
            .is_err()
    );
}

#[test]
fn numeric_rules_match_reference_without_inventing_limit_order_or_positive_subdivisions() {
    let mut state = DrawingPreferencesState::default();
    let info = state.open();
    let mut controls = info.controls;
    controls.left_limit = "10".into();
    controls.right_limit = "-2".into();
    controls.subdivisions = "-1".into();
    assert!(
        state
            .change(&info.session, DrawingPreferencesAction::Accept { controls })
            .unwrap()
            .info
            .is_none()
    );
    let info = state.open();
    assert_eq!(info.controls.subdivisions, "-1");
    let mut controls = info.controls;
    controls.left_limit = "NaN".into();
    controls.right_limit = "inf".into();
    state
        .change(&info.session, DrawingPreferencesAction::Accept { controls })
        .unwrap();
    let info = state.open();
    assert_eq!(info.controls.left_limit, "NaN");
    assert_eq!(info.controls.right_limit, "inf");
    // Numeric controls cross IPC as strings. No nonfinite JSON number is sent.
    assert!(serde_json::to_string(&info).unwrap().contains("NaN"));
}

#[test]
fn transport_refuses_unknown_modes_actions_and_control_fields() {
    for json in [
        serde_json::json!({"type":"mode","value":"unknown"}),
        serde_json::json!({"type":"mode","value":4}),
        serde_json::json!({"type":"help"}),
        serde_json::json!({"type":"defaults","unexpected":true}),
    ] {
        assert!(serde_json::from_value::<DrawingPreferencesAction>(json).is_err());
    }
    let mut controls = serde_json::to_value(DrawingType::LinearLinear.preset()).unwrap();
    controls["unknown"] = serde_json::json!(1);
    assert!(serde_json::from_value::<DrawingControls>(controls).is_err());
}
