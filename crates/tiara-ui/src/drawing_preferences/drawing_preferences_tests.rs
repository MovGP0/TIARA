use super::*;

fn custom_owner() -> DrawingOwner {
    DrawingOwner {
        active_type: DrawingType::Bode.internal_value(),
        preferences: DrawingPreferences {
            drawing_type: DrawingType::Bode.internal_value(),
            parameter_unit: "custom x".to_owned(),
            result_unit: "custom y".to_owned(),
            parameter_name: "input".to_owned(),
            result_name: "output".to_owned(),
            left_limit: 12.5,
            right_limit: 91.0,
            subdivisions: 77,
            retained_settings: vec![1, 2, 3],
        },
    }
}

fn assert_float_equal(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < f64::EPSILON);
}

#[test]
fn visible_type_indices_skip_internal_type_four() {
    assert_eq!(Window::map_drawing_type_index(0), 0);
    assert_eq!(Window::map_drawing_type_index(3), 3);
    assert_eq!(Window::map_drawing_type_index(4), 5);
    assert_eq!(Window::map_drawing_type_index(8), 9);
}

#[test]
fn every_drawing_type_has_the_recovered_label() {
    let cases = [
        (DrawingType::LinearLinear, "Lin-Lin"),
        (DrawingType::LogarithmicLinear, "Log-Lin"),
        (DrawingType::Bode, "Bode"),
        (DrawingType::AmplitudeAndPhase, "Amplitude & Phase"),
        (DrawingType::Fourier, "Fourier"),
    ];

    for (drawing_type, expected) in cases {
        assert_eq!(drawing_type.to_string(), expected);
    }
}

#[test]
fn text_messages_update_every_editable_control() {
    let mut window = Window::new(custom_owner());
    let cases = [
        (EditField::ParameterUnit, "new parameter unit"),
        (EditField::ResultUnit, "new result unit"),
        (EditField::ParameterName, "new parameter name"),
        (EditField::ResultName, "new result name"),
        (EditField::LeftLimit, "1.25"),
        (EditField::RightLimit, "8.5"),
        (EditField::Subdivisions, "64"),
    ];

    for (field, value) in cases {
        window.update(Message::TextChanged(field, value.to_owned()));
    }

    assert_eq!(window.controls.parameter_unit, "new parameter unit");
    assert_eq!(window.controls.result_unit, "new result unit");
    assert_eq!(window.controls.parameter_name, "new parameter name");
    assert_eq!(window.controls.result_name, "new result name");
    assert_eq!(window.controls.left_limit, "1.25");
    assert_eq!(window.controls.right_limit, "8.5");
    assert_eq!(window.controls.subdivisions, "64");
}

#[test]
fn update_routes_every_drawing_preferences_action() {
    let mut window = Window::new(custom_owner());

    window.update(Message::TypeSelected(DrawingType::Fourier));
    window.update(Message::Accept);
    window.update(Message::ResetDefaults);
    window.update(Message::Cancel);
    window.update(Message::Help);
    drop(window.view());

    assert_eq!(window.owner().active_type, 0);
}

#[test]
fn control_refresh_preserves_saved_values_during_initialization() {
    let window = Window::new(custom_owner());
    assert_eq!(window.controls.selected_type, Some(DrawingType::Bode));
    assert_eq!(window.controls.left_limit, "12.5");
    assert_eq!(window.controls.parameter_unit, "custom x");
    assert_eq!(window.controls.subdivisions, "77");
    assert!(window.limits_enabled());
}

#[test]
fn guarded_type_event_is_a_noop_until_form_show() {
    let mut window = Window::new(custom_owner());
    window.suppress_type_events_during_initialization();
    window.select_drawing_type(DrawingType::Fourier);
    assert_eq!(window.controls.left_limit, "12.5");

    window.enable_type_events_on_show();
    assert!(!window.limits_enabled());
    assert_eq!(window.controls.left_limit, "12.5");
}

#[test]
fn type_selection_loads_the_correct_preset_without_changing_staging() {
    let mut window = Window::new(custom_owner());
    let original_staging = window.staging().clone();
    window.select_drawing_type(DrawingType::Fourier);
    assert_eq!(window.controls.left_limit, "10000");
    assert_eq!(window.controls.right_limit, "1000000");
    assert_eq!(window.controls.result_unit, "dB|deg");
    assert!(!window.limits_enabled());
    assert_eq!(window.staging(), &original_staging);

    let controls = window.controls.clone();
    window.load_type_preset(4);
    assert_eq!(window.controls, controls);
}

#[test]
fn set_default_updates_live_type_but_keeps_owner_preferences_staged() {
    let owner = custom_owner();
    let original_preferences = owner.preferences.clone();
    let mut window = Window::new(owner);
    window.reset_to_fixed_defaults();

    assert_eq!(window.owner().active_type, 0);
    assert_eq!(window.owner().preferences, original_preferences);
    assert_float_equal(window.staging().left_limit, 0.0);
    assert_float_equal(window.staging().right_limit, 0.000_02);
    assert_eq!(window.staging().retained_settings, vec![1, 2, 3]);
    assert_eq!(window.controls.parameter_name, "t");
}

#[test]
fn valid_ok_commits_controls_and_truncates_fixed_text_fields() {
    let mut window = Window::new(custom_owner());
    window.select_drawing_type(DrawingType::Fourier);
    window.controls.parameter_unit = "x".repeat(45);
    window.validate_and_commit();

    assert!(window.accepted());
    assert_eq!(window.owner().preferences.drawing_type, 5);
    assert_float_equal(window.owner().preferences.left_limit, 10_000.0);
    assert_float_equal(window.owner().preferences.right_limit, 1_000_000.0);
    assert_eq!(
        window.owner().preferences.parameter_unit.chars().count(),
        40
    );
    assert_eq!(window.owner().preferences.retained_settings, vec![1, 2, 3]);
}

#[test]
fn numeric_errors_keep_the_first_message_and_veto_one_close() {
    let original = custom_owner();
    let mut window = Window::new(original.clone());
    window.controls.left_limit = "not a number".to_owned();
    window.controls.right_limit = "also invalid".to_owned();
    window.controls.subdivisions = "invalid".to_owned();
    window.validate_and_commit();

    assert!(!window.accepted());
    assert_eq!(window.owner().preferences, original.preferences);
    assert_eq!(
        window.first_error(),
        Some("Left limit is not a valid number.")
    );
    assert!(!window.query_close());
    assert!(window.query_close());
}

#[test]
fn fun_017ebb40_forwards_only_the_first_limit_editor_error() {
    let mut window = Window::new(custom_owner());

    window.report_limit_error("Left editor rejected 1x");
    window.report_limit_error("Right editor rejected 2x");

    assert_eq!(window.first_error(), Some("Left editor rejected 1x"));
    assert!(!window.accepted());
    assert!(!window.query_close());
}

#[test]
fn fun_017ebb60_forwards_the_subdivision_editor_error() {
    let mut window = Window::new(custom_owner());

    window.report_subdivision_error("Subdivision editor rejected 2.5");

    assert_eq!(
        window.first_error(),
        Some("Subdivision editor rejected 2.5")
    );
    assert!(!window.accepted());
    assert!(!window.query_close());
}

#[test]
fn cancel_after_default_does_not_rollback_the_live_type_side_effect() {
    let mut owner = custom_owner();
    owner.active_type = DrawingType::Fourier.internal_value();
    let original_preferences = owner.preferences.clone();
    let mut window = Window::new(owner);
    window.reset_to_fixed_defaults();
    window.cancel();

    assert_eq!(window.owner().active_type, 0);
    assert_eq!(window.owner().preferences, original_preferences);
    assert_eq!(window.staging(), &original_preferences);
}
