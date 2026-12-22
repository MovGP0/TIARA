use super::*;

#[test]
fn validation_errors_have_specific_messages() {
    assert_eq!(
        ValidationError::InvalidEndTime.to_string(),
        "Enter a valid end time."
    );
    assert_eq!(
        ValidationError::NonPositiveEndTime.to_string(),
        "End time must be greater than zero."
    );
    assert_eq!(
        ValidationError::Editor("editor".to_owned()).to_string(),
        "editor"
    );
}

fn settings() -> DigitalTimingSettings {
    DigitalTimingSettings {
        end_time_seconds: 0.002,
        ideal_components: true,
    }
}

#[test]
fn create_loads_end_time_and_help_but_keeps_checkbox_default() {
    let window = Window::new(settings());
    assert_eq!(window.form.end_time_text, "2m");
    assert_eq!(window.help_context(), HELP_CONTEXT);
    assert!(!window.ideal_components());
    assert!(window.committed().ideal_components);
}

#[test]
fn valid_accept_commits_end_time_and_ideal_mode() {
    let mut window = Window::new(settings());
    let _ = window.update(Message::EndTimeChanged("5m".to_owned()));
    let _ = window.update(Message::IdealComponentsToggled(true));

    assert_eq!(window.validate_and_commit(), CommitOutcome::Committed);
    assert!((window.committed().end_time_seconds - 0.005).abs() <= f64::EPSILON);
    assert!(window.committed().ideal_components);
}

#[test]
fn nonpositive_end_time_preserves_both_values_and_vetoes_once() {
    let original = settings();
    let mut window = Window::new(original);
    let _ = window.update(Message::EndTimeChanged("-0".to_owned()));
    let _ = window.update(Message::IdealComponentsToggled(false));

    assert_eq!(window.validate_and_commit(), CommitOutcome::Rejected);
    assert_eq!(window.committed(), original);
    assert_eq!(
        window.first_error(),
        Some(&ValidationError::NonPositiveEndTime)
    );
    assert!(!window.query_close());
    assert!(window.query_close());
}

#[test]
fn error_coordinator_keeps_first_message_and_stale_flag_blocks_valid_commit() {
    let original = settings();
    let mut window = Window::new(original);
    let _ = window.update(Message::EndTimeEditorError("first".to_owned()));
    window.report_end_time_editor_error("second".to_owned());
    let _ = window.update(Message::EndTimeChanged("10m".to_owned()));
    let _ = window.update(Message::IdealComponentsToggled(false));

    assert_eq!(
        window.first_error(),
        Some(&ValidationError::Editor("first".to_owned()))
    );
    assert_eq!(window.validate_and_commit(), CommitOutcome::Rejected);
    assert_eq!(window.committed(), original);
    assert!(!window.query_close());
    assert_eq!(window.validate_and_commit(), CommitOutcome::Committed);
}

#[test]
fn parser_failure_sets_the_same_close_guard() {
    let original = settings();
    let mut window = Window::new(original);
    let _ = window.update(Message::EndTimeChanged("not a time".to_owned()));

    assert_eq!(window.validate_and_commit(), CommitOutcome::Rejected);
    assert_eq!(window.committed(), original);
    assert_eq!(window.first_error(), Some(&ValidationError::InvalidEndTime));
    assert!(!window.query_close());
}
