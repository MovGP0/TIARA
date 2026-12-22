use super::{ActiveCellEditor, FinalizeOutcome, GridEditSession};

#[test]
fn active_positioned_editor_commits_and_closes() {
    let mut session = GridEditSession::default();
    session.begin(
        ActiveCellEditor {
            column: Some(2),
            row: Some(3),
            text: "PIN".to_owned(),
        },
        true,
    );
    let mut committed = None;
    let outcome = session
        .finalize::<()>(|column, row, text| {
            committed = Some((column, row, text.to_owned()));
            Ok(())
        })
        .expect("cell setter");
    assert_eq!(outcome, FinalizeOutcome::Committed);
    assert_eq!(committed, Some((2, 3, "PIN".to_owned())));
    assert!(!session.edit_mode());
    assert!(session.active_editor().is_none());
    assert!(session.repaint_requested());
}

#[test]
fn no_editor_only_clears_edit_mode() {
    let mut session = GridEditSession::default();
    let outcome = session
        .finalize::<()>(|_, _, _| unreachable!("no setter call"))
        .expect("no editor");
    assert_eq!(outcome, FinalizeOutcome::NoActiveEditor);
    assert!(!session.repaint_requested());
}

#[test]
fn setter_error_keeps_editor_but_leaves_edit_mode_clear() {
    let mut session = GridEditSession::default();
    session.begin(
        ActiveCellEditor {
            column: Some(0),
            row: Some(0),
            text: "invalid".to_owned(),
        },
        false,
    );
    let result = session.finalize(|_, _, _| Err("validation"));
    assert_eq!(result, Err("validation"));
    assert!(!session.edit_mode());
    assert!(session.active_editor().is_some());
}

#[test]
fn invalid_coordinates_close_without_writing() {
    let mut session = GridEditSession::default();
    session.begin(
        ActiveCellEditor {
            column: None,
            row: Some(0),
            text: "PIN".to_owned(),
        },
        false,
    );
    let outcome = session
        .finalize::<()>(|_, _, _| unreachable!("invalid coordinates"))
        .expect("close editor");
    assert_eq!(outcome, FinalizeOutcome::ClosedWithoutWrite);
    assert!(session.active_editor().is_none());
}
