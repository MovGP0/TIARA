use super::*;

fn open(state: &mut InteractiveOptionsState) -> InteractiveOptionsInfo {
    state
        .handle(InteractiveOptionsAction::Open {}, true)
        .unwrap()
        .info
        .unwrap()
}

fn accept(info: &InteractiveOptionsInfo, fields: Fields) -> InteractiveOptionsAction {
    InteractiveOptionsAction::Accept {
        session: info.session.clone(),
        fields,
    }
}

#[test]
fn open_uses_reference_defaults_choices_and_help_without_writing_settings() {
    let mut state = InteractiveOptionsState::default();
    let original = state.settings;
    let info = open(&mut state);
    assert_eq!(state.settings, original);
    assert_eq!(info.fields, Fields::from(&original));
    assert_eq!(info.fields.transient_mode_index, Some(2));
    assert_eq!(info.transient_modes, TRANSIENT_MODES);
    assert_eq!(info.help_context, 0x48e);
    assert!(info.help_available);
    assert!(info.error.is_none());
    state.validate_session(&info.session).unwrap();
}

#[test]
fn accept_retains_all_application_options_for_the_next_open() {
    let mut state = InteractiveOptionsState::default();
    let info = open(&mut state);
    let mut fields = info.fields.clone();
    fields.simulation_time_unit_text = "2m".into();
    fields.animation_time_unit_text = "500u".into();
    fields.single_shot_end_time_text = "4".into();
    fields.sound_enabled = true;
    fields.transient_mode_index = Some(1);
    let reply = state.handle(accept(&info, fields), false).unwrap();
    assert!(reply.info.is_none());
    assert!(state.validate_session(&info.session).is_err());
    assert!((state.settings.simulation_time_unit - 0.002).abs() < 1e-15);
    assert!((state.settings.animation_time_unit - 0.0005).abs() < 1e-15);
    assert!((state.settings.single_shot_end_time - 4.0).abs() < f64::EPSILON);
    assert!(state.settings.sound_enabled);
    assert_eq!(state.settings.transient_initial_value_mode, 2);
    let reopened = open(&mut state);
    assert_eq!(reopened.fields, Fields::from(&state.settings));
    assert_ne!(reopened.session, info.session);
}

#[test]
fn cancel_discards_staged_edits_and_replaced_dialog_requests_are_refused() {
    let mut state = InteractiveOptionsState::default();
    let first = open(&mut state);
    let second = open(&mut state);
    let mut staged = first.fields.clone();
    staged.simulation_time_unit_text = "10".into();
    assert!(state.handle(accept(&first, staged), true).is_err());
    assert!(
        state
            .handle(
                InteractiveOptionsAction::Cancel {
                    session: first.session
                },
                true
            )
            .is_err()
    );
    state.validate_session(&second.session).unwrap();
    let original = state.settings;
    let reply = state
        .handle(
            InteractiveOptionsAction::Cancel {
                session: second.session.clone(),
            },
            true,
        )
        .unwrap();
    assert!(reply.info.is_none());
    assert!(state.validate_session(&second.session).is_err());
    assert_eq!(state.settings, original);
}

#[test]
fn later_parse_error_preserves_the_draft_and_partial_writes_even_after_cancel() {
    let mut state = InteractiveOptionsState::default();
    let info = open(&mut state);
    let mut fields = info.fields.clone();
    fields.simulation_time_unit_text = "10".into();
    fields.animation_time_unit_text = "invalid".into();
    fields.sound_enabled = true;
    let reply = state
        .handle(accept(&info, fields.clone()), true)
        .unwrap()
        .info
        .unwrap();
    assert_eq!(reply.fields, fields);
    assert!(reply.error.unwrap().contains("Animation time unit"));
    assert!((state.settings.simulation_time_unit - 10.0).abs() < f64::EPSILON);
    assert!(state.settings.animation_time_unit.abs() < f64::EPSILON);
    assert!(!state.settings.sound_enabled);
    state
        .handle(
            InteractiveOptionsAction::Cancel {
                session: info.session,
            },
            true,
        )
        .unwrap();
    let reopened = open(&mut state);
    assert_eq!(reopened.fields.simulation_time_unit_text, "10");
    assert_eq!(reopened.fields.animation_time_unit_text, "0");
}

struct FailingRuntime;

impl RuntimeTimingRefresher for FailingRuntime {
    fn refresh(&mut self, _simulation: f64, _animation: f64) -> Result<(), String> {
        Err("Engine rejected timing update".into())
    }
}

#[test]
fn runtime_failure_keeps_all_writes_and_the_dialog_open() {
    let mut state = InteractiveOptionsState::default();
    let info = open(&mut state);
    let mut fields = info.fields.clone();
    fields.simulation_time_unit_text = "1".into();
    fields.animation_time_unit_text = "0".into();
    fields.single_shot_end_time_text = "-2".into();
    fields.sound_enabled = true;
    fields.transient_mode_index = Some(0);
    let reply = state
        .handle_with(accept(&info, fields), false, &mut FailingRuntime)
        .unwrap()
        .info
        .unwrap();
    assert_eq!(
        reply.error.as_deref(),
        Some("Engine rejected timing update")
    );
    assert!(!reply.help_available);
    state.validate_session(&info.session).unwrap();
    assert!((state.settings.single_shot_end_time + 2.0).abs() < f64::EPSILON);
    assert!(state.settings.sound_enabled);
    assert_eq!(state.settings.transient_initial_value_mode, 1);
}

#[test]
fn transport_rejects_invalid_choices_and_unknown_fields_before_any_write() {
    let mut state = InteractiveOptionsState::default();
    let info = open(&mut state);
    let mut fields = info.fields.clone();
    fields.simulation_time_unit_text = "10".into();
    fields.transient_mode_index = Some(3);
    let original = state.settings;
    assert!(state.handle(accept(&info, fields), true).is_err());
    assert_eq!(state.settings, original);
    assert!(
        serde_json::from_str::<InteractiveOptionsAction>(r#"{"type":"open","unknown":true}"#)
            .is_err()
    );
}
