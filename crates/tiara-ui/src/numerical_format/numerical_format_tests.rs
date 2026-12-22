use super::{
    AngleUnit, ComplexNotation, ImaginarySymbol, InterpreterNumericalSettings, MathSettings,
    Message, NumericalNotation, NumericalSettings, Window,
};

#[test]
fn numerical_notations_have_stable_labels() {
    assert_eq!(NumericalNotation::Scaled.to_string(), "SCL");
    assert_eq!(NumericalNotation::Fixed.to_string(), "FIX");
    assert_eq!(NumericalNotation::Exponential.to_string(), "EXP");
}

fn custom_settings() -> InterpreterNumericalSettings {
    InterpreterNumericalSettings {
        numerical: NumericalSettings {
            notation: NumericalNotation::Fixed,
            angle: AngleUnit::Degrees,
            complex: ComplexNotation::Polar,
            imaginary: ImaginarySymbol::I,
            displayed_precision: 8,
        },
        math: MathSettings {
            differentiation_step: 0.5,
            integration_subdivisions: 40,
            internal_step: 0.25,
            internal_count: 20,
            internal_flag: 1,
        },
    }
}

#[test]
fn initializer_copies_target_to_staging_and_controls() {
    let mut window = Window::default();
    let target = custom_settings();
    window.initialize_from_interpreter(target, true);

    assert_eq!(window.target(), Some(target));
    assert_eq!(window.staging(), target);
    assert!(window.component_value_permission());
    assert_eq!(window.help_context(), 0x139e);
}

#[test]
fn defaults_replace_staging_but_not_target_or_global_permission() {
    // Scenario: NUMFMT-DEFAULT-001.
    let mut window = Window::default();
    let target = custom_settings();
    window.initialize_from_interpreter(target, true);
    window.report_first_error("existing error");
    window.update(Message::AllowComponentValuesChanged(false));

    window.set_defaults();

    assert_eq!(window.staging(), InterpreterNumericalSettings::default());
    assert_eq!(window.target(), Some(target));
    assert!(window.component_value_permission());
    assert!(window.validation_error());
}

#[test]
fn default_then_cancel_preserves_the_caller_and_permission() {
    // Scenario: NUMFMT-DEFAULT-001.
    let initial = custom_settings();
    let mut window = Window::default();
    window.initialize_from_interpreter(initial, true);

    window.update(Message::SetDefault);
    window.update(Message::Cancel);

    assert!(window.take_close_requested());
    assert_eq!(window.staging(), InterpreterNumericalSettings::default());
    assert_eq!(window.target(), Some(initial));
    assert!(window.component_value_permission());
}

#[test]
fn default_then_accept_commits_defaults_and_requests_close() {
    // Scenario: NUMFMT-DEFAULT-001.
    let mut window = Window::default();
    window.initialize_from_interpreter(custom_settings(), false);

    window.update(Message::SetDefault);
    window.update(Message::Accept);

    assert!(window.take_close_requested());
    assert_eq!(
        window.target(),
        Some(InterpreterNumericalSettings::default())
    );
    assert!(!window.component_value_permission());
}

#[test]
fn valid_ok_commits_both_records_and_permission() {
    let mut window = Window::default();
    window.initialize_from_interpreter(InterpreterNumericalSettings::default(), false);
    window.update(Message::NumericalNotationSelected(
        NumericalNotation::Exponential,
    ));
    window.update(Message::DisplayedPrecisionChanged(String::from("10")));
    window.update(Message::DifferentiationStepChanged(String::from("0.125")));
    window.update(Message::IntegrationSubdivisionsChanged(String::from("64")));
    window.update(Message::AllowComponentValuesChanged(true));

    assert!(window.ok_click());

    let committed = window.target().expect("bound interpreter");
    assert_eq!(committed.numerical.notation, NumericalNotation::Exponential);
    assert_eq!(committed.numerical.displayed_precision, 10);
    assert!((committed.math.differentiation_step - 0.125).abs() <= f64::EPSILON);
    assert_eq!(committed.math.integration_subdivisions, 64);
    assert!(window.component_value_permission());
}

#[test]
fn accept_requests_close_only_after_valid_input() {
    // Scenario: NUMFMT-OK-001.
    let mut window = Window::default();
    window.initialize_from_interpreter(InterpreterNumericalSettings::default(), false);
    window.update(Message::DisplayedPrecisionChanged(String::from("6")));
    window.update(Message::DifferentiationStepChanged(String::from("0.02")));
    window.update(Message::IntegrationSubdivisionsChanged(String::from("200")));

    window.update(Message::Accept);

    assert!(window.take_close_requested());
    assert!(!window.close_requested());
    let committed = window.target().expect("bound interpreter");
    assert_eq!(committed.numerical.displayed_precision, 6);
    assert!((committed.math.differentiation_step - 0.02).abs() <= f64::EPSILON);
    assert_eq!(committed.math.integration_subdivisions, 200);
}

#[test]
fn rejected_accept_keeps_the_dialog_open() {
    // Scenario: NUMFMT-OK-001.
    let initial = custom_settings();
    let mut window = Window::default();
    window.initialize_from_interpreter(initial, false);
    window.update(Message::DisplayedPrecisionChanged(String::from("13")));

    window.update(Message::Accept);

    assert!(!window.close_requested());
    assert_eq!(window.target(), Some(initial));
    assert_eq!(
        window.first_error(),
        Some("Displayed precision must not exceed 12.")
    );
}

#[test]
fn cancel_requests_close_without_committing_controls() {
    // Scenario: NUMFMT-CANCEL-001.
    let initial = custom_settings();
    let mut window = Window::default();
    window.initialize_from_interpreter(initial, false);
    window.update(Message::DisplayedPrecisionChanged(String::from("6")));
    window.update(Message::DifferentiationStepChanged(String::from("bad")));
    window.update(Message::AllowComponentValuesChanged(true));

    window.update(Message::Cancel);

    assert!(window.take_close_requested());
    assert_eq!(window.target(), Some(initial));
    assert!(!window.component_value_permission());
}

#[test]
fn precision_limit_changes_global_permission_but_commits_no_record() {
    let initial = custom_settings();
    let mut window = Window::default();
    window.initialize_from_interpreter(initial, false);
    window.update(Message::DisplayedPrecisionChanged(String::from("13")));
    window.update(Message::AllowComponentValuesChanged(true));

    assert!(!window.ok_click());

    assert!(window.component_value_permission());
    assert_eq!(window.target(), Some(initial));
    assert_eq!(
        window.first_error(),
        Some("Displayed precision must not exceed 12.")
    );
    assert!(!window.form_close_query());
    assert!(window.form_close_query());
}

#[test]
fn invalid_displayed_text_precedes_global_permission_write() {
    let mut window = Window::default();
    window.initialize_from_interpreter(custom_settings(), false);
    window.update(Message::DisplayedPrecisionChanged(String::from("bad")));
    window.update(Message::AllowComponentValuesChanged(true));

    assert!(!window.ok_click());

    assert!(!window.component_value_permission());
    assert_eq!(
        window.first_error(),
        Some("Displayed precision is not a valid integer.")
    );
}

#[test]
fn late_math_error_keeps_the_early_numerical_commit() {
    let initial = custom_settings();
    let mut window = Window::default();
    window.initialize_from_interpreter(initial, false);
    window.update(Message::DisplayedPrecisionChanged(String::from("6")));
    window.update(Message::DifferentiationStepChanged(String::from("bad")));

    assert!(!window.ok_click());

    let committed = window.target().expect("bound interpreter");
    assert_eq!(committed.numerical.displayed_precision, 6);
    assert_eq!(committed.math, initial.math);
}

#[test]
fn first_error_is_suppressed_until_close_query_clears_guard() {
    let mut window = Window::default();
    window.report_first_error("first");
    window.report_first_error("second");
    assert_eq!(window.first_error(), Some("first"));

    assert!(!window.form_close_query());
    window.report_first_error("third");

    assert_eq!(window.first_error(), Some("third"));
}

#[test]
fn recovered_create_and_editor_error_events_share_the_first_error_guard() {
    Window::form_create();
    let mut window = Window::default();
    window.float_edit_error("float editor message");
    window.integer_edit_error("integer editor message");
    assert_eq!(window.first_error(), Some("float editor message"));
    assert!(!window.form_close_query());
    window.integer_edit_error("integer editor message");
    assert_eq!(window.first_error(), Some("integer editor message"));
}
