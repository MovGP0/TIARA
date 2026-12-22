use super::*;

fn settings() -> TimeFunctionSettings {
    TimeFunctionSettings {
        start_time_seconds: 0.001,
        end_time_seconds: 0.01,
        point_count: 100,
        draw_excitation: true,
    }
}

fn window() -> Window {
    let Ok(bounds) = PointBounds::new(2, 10_000) else {
        panic!("test bounds must be ordered");
    };
    Window::new(settings(), bounds)
}

#[test]
fn update_routes_editor_errors_and_acceptance() {
    let mut window = window();
    drop(window.update(Message::FloatEditorError {
        field: NumericField::StartTime,
        message: "float".to_owned(),
    }));
    drop(window.update(Message::PointEditorError("point".to_owned())));
    drop(window.update(Message::Accept));
    assert_eq!(
        window.first_error(),
        Some(&ValidationError::Editor {
            field: NumericField::StartTime,
            message: "float".to_owned(),
        })
    );
}

#[test]
fn every_validation_error_has_a_specific_message() {
    assert_eq!(
        ValidationError::InvalidNumber(NumericField::StartTime).to_string(),
        "Enter a valid Start time value."
    );
    assert_eq!(
        ValidationError::PointCountOutsideBounds {
            minimum: 2,
            maximum: 100,
        }
        .to_string(),
        "Number of points must be from 2 through 100."
    );
    assert_eq!(
        ValidationError::TimeRange { resource_id: 7 }.to_string(),
        "Start time must not be negative, and end time must be later than start time."
    );
    assert_eq!(
        ValidationError::Editor {
            field: NumericField::PointCount,
            message: "editor error".to_owned(),
        }
        .to_string(),
        "editor error"
    );
}

#[test]
fn create_loads_all_owner_fields_and_help_context() {
    let window = window();

    assert_eq!(window.edits.start_time, "1m");
    assert_eq!(window.edits.end_time, "10m");
    assert_eq!(window.edits.point_count, "100");
    assert!(window.draw_excitation);
    assert_eq!(window.help_context(), HELP_CONTEXT);
}

#[test]
fn valid_engineering_values_commit_complete_snapshot() {
    let mut window = window();
    let _ = window.update(Message::StartTimeChanged("2m".to_owned()));
    let _ = window.update(Message::EndTimeChanged("25m".to_owned()));
    let _ = window.update(Message::PointCountChanged("250".to_owned()));
    let _ = window.update(Message::DrawExcitationToggled(false));

    assert_eq!(window.validate_and_commit(), CommitOutcome::Committed);
    assert_eq!(
        window.committed(),
        TimeFunctionSettings {
            start_time_seconds: 0.002,
            end_time_seconds: 0.025,
            point_count: 250,
            draw_excitation: false,
        }
    );
}

#[test]
fn invalid_time_range_preserves_record_and_vetoes_once() {
    let original = settings();
    let mut window = window();
    let _ = window.update(Message::StartTimeChanged("5m".to_owned()));
    let _ = window.update(Message::EndTimeChanged("5m".to_owned()));

    assert_eq!(window.validate_and_commit(), CommitOutcome::Rejected);
    assert_eq!(window.committed(), original);
    assert_eq!(
        window.first_error(),
        Some(&ValidationError::TimeRange {
            resource_id: TIME_RANGE_ERROR_RESOURCE_ID,
        })
    );
    assert!(!window.query_close());
    assert!(window.query_close());
}

#[test]
fn point_bounds_are_injected_and_reject_without_partial_commit() {
    let original = settings();
    let mut window = window();
    let _ = window.update(Message::PointCountChanged("1".to_owned()));
    let _ = window.update(Message::DrawExcitationToggled(false));

    assert_eq!(window.validate_and_commit(), CommitOutcome::Rejected);
    assert_eq!(window.committed(), original);
    assert_eq!(
        window.first_error(),
        Some(&ValidationError::PointCountOutsideBounds {
            minimum: 2,
            maximum: 10_000,
        })
    );
}

#[test]
fn float_and_integer_editor_errors_share_first_error_guard() {
    let original = settings();
    let mut window = window();
    window.report_float_editor_error(NumericField::StartTime, "first".to_owned());
    window.report_point_editor_error("second".to_owned());

    assert_eq!(
        window.first_error(),
        Some(&ValidationError::Editor {
            field: NumericField::StartTime,
            message: "first".to_owned(),
        })
    );
    assert_eq!(window.validate_and_commit(), CommitOutcome::Rejected);
    assert_eq!(window.committed(), original);
    assert!(!window.query_close());
    assert_eq!(window.validate_and_commit(), CommitOutcome::Committed);
}

#[test]
fn parser_errors_and_cancel_keep_committed_state() {
    let original = settings();
    let mut window = window();
    let _ = window.update(Message::EndTimeChanged("invalid".to_owned()));

    assert_eq!(window.validate_and_commit(), CommitOutcome::Rejected);
    assert_eq!(window.committed(), original);
    assert_eq!(
        window.first_error(),
        Some(&ValidationError::InvalidNumber(NumericField::EndTime))
    );
    assert!(!window.query_close());
    let _ = window.update(Message::Cancel);
    assert_eq!(window.modal_result(), Some(ModalResult::Cancel));
    assert_eq!(window.committed(), original);
}
