use tiara_core::curve_import::{
    CurveDomain, CurveImportData, CurveImportDestination, CurveImportError, CurveImportErrorKind,
};

use super::*;

#[test]
fn supported_start_replaces_old_result_and_cancel_sets_shared_flag() {
    let mut state = state_with_result();

    drop(state.update(Message::ImportStarted(1)));
    drop(state.update(Message::CancelPressed));

    assert!(state.imported_result().is_none());
    assert!(state.cancellation_flag().load(Ordering::Acquire));
    assert_eq!(state.status(), ImportStatus::Running);
}

#[test]
fn unsupported_dispatch_keeps_previous_result() {
    let mut state = state_with_result();

    drop(state.update(Message::ImportStarted(0)));
    drop(state.update(Message::ImportFinished(Ok(
        CurveImportOutcome::UnsupportedFormat(0),
    ))));

    assert!(state.imported_result().is_some());
    assert_eq!(state.status(), ImportStatus::Unsupported);
}

#[test]
fn cancellation_clears_new_result_and_failure_keeps_partial_data() {
    let mut state = state_with_result();
    let partial = example_result();

    drop(state.update(Message::ImportStarted(1)));
    drop(state.update(Message::ImportFinished(Ok(CurveImportOutcome::Cancelled))));
    assert!(state.imported_result().is_none());
    assert_eq!(state.status(), ImportStatus::Cancelled);

    drop(state.update(Message::ImportStarted(1)));
    drop(state.update(Message::ImportFinished(Err(CurveImportError {
        kind: CurveImportErrorKind::InvalidNumber {
            row_index: 2,
            field_index: 1,
            value: "bad".to_owned(),
        },
        partial: Box::new(partial.clone()),
    }))));

    assert_eq!(state.imported_result(), Some(&partial));
    assert_eq!(state.status(), ImportStatus::Failed);
    assert!(matches!(
        state.last_error(),
        Some(CurveImportErrorKind::InvalidNumber { row_index: 2, .. })
    ));
}

#[test]
fn observer_forwards_progress_and_reads_the_ui_cancellation_flag() {
    let mut state = State::default();
    drop(state.update(Message::ImportStarted(1)));
    let mut messages = Vec::new();

    {
        let mut observer = state.observer(|message| messages.push(message));
        observer.report_progress(35);
        assert!(!observer.is_cancelled());
    }

    drop(state.update(Message::CancelPressed));
    let observer = state.observer(|_| {});
    assert!(observer.is_cancelled());
    assert_eq!(messages, vec![Message::ProgressChanged(35)]);
}

fn state_with_result() -> State {
    State {
        imported_result: Some(example_result()),
        ..State::default()
    }
}

fn example_result() -> CurveImport {
    CurveImport {
        format_code: 1,
        data: CurveImportData::TimeSeries {
            independent_values: vec![0.0],
            curves: Vec::new(),
        },
        destination: CurveImportDestination::NewDiagram(CurveDomain::Time),
    }
}
