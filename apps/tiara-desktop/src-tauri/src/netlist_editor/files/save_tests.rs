use super::tests::draft;
use super::*;
use crate::netlist_editor::{NetlistEditorAction, NetlistEditorCommand};

fn close_question(state: &mut NetlistEditorState, info: &NetlistEditorInfo) -> NetlistEditorInfo {
    state
        .handle(
            NetlistEditorAction::Change {
                session: info.session.clone(),
                revision: info.revision,
                command: NetlistEditorCommand::RequestClose,
            },
            None,
        )
        .unwrap()
        .unwrap()
}

#[test]
fn netlist_save_clean_source_finishes_without_a_file_operation() {
    let mut state = NetlistEditorState::default();
    let info = state
        .handle(NetlistEditorAction::Open, Some("clean source"))
        .unwrap()
        .unwrap();
    let before = state.document.clone();
    let NetlistSavePlan::Done(Some(reply)) =
        state.prepare_save(&info.session, info.revision).unwrap()
    else {
        panic!("Clean Save must not select or write a file");
    };
    assert_eq!(reply.text, "clean source");
    assert_eq!(state.document, before);
    assert!(state.pending_operation.is_none());
}

#[test]
fn netlist_save_unnamed_modified_source_selects_a_path_and_cancel_keeps_the_draft() {
    let (mut state, info) = draft();
    let before = state.document.clone();
    let NetlistSavePlan::SelectPath(prepared) =
        state.prepare_save(&info.session, info.revision).unwrap()
    else {
        panic!("Unnamed modified source needs a file selector");
    };
    assert_eq!(prepared.request.path, Path::new("noname.cir"));
    assert!(prepared.request.update_path);
    let reply = state
        .finish_save(prepared, None, |_| panic!("Cancel must not write"))
        .unwrap()
        .unwrap();
    assert_eq!(state.document, before);
    assert!(reply.modified);
    assert!(matches!(reply.file_outcome, Some(FileOutcome::Cancelled)));
}

#[test]
fn netlist_save_named_source_writes_the_owned_path_without_a_selector_or_recent_reorder() {
    let (mut state, info) = draft();
    state.document.load("owned.cir".into(), info.text);
    state
        .document
        .editor
        .record_editor_text("updated owned source".into());
    let recent = state.document.recent_files.clone();
    let NetlistSavePlan::Write(prepared) =
        state.prepare_save(&info.session, info.revision).unwrap()
    else {
        panic!("Named modified source must write without a selector");
    };
    assert_eq!(prepared.request.path, Path::new("owned.cir"));
    assert!(!prepared.request.update_path);
    let destination = prepared.request.path.clone();
    let reply = state
        .finish_save(prepared, Some(&destination), |request| {
            assert_eq!(request.text, "updated owned source");
            Ok(())
        })
        .unwrap()
        .unwrap();
    assert!(!reply.modified);
    assert_eq!(reply.file_name, "owned.cir");
    assert_eq!(state.document.recent_files, recent);
}

#[test]
fn netlist_save_before_close_cancel_and_failure_veto_close_and_success_releases_it() {
    let (mut state, info) = draft();
    let question = close_question(&mut state, &info);
    let NetlistSavePlan::SelectPath(prepared) = state
        .prepare_save(&question.session, question.revision)
        .unwrap()
    else {
        panic!("Unnamed source must use a selector");
    };
    let cancelled = state
        .finish_save(prepared, None, |_| panic!("Cancel must not write"))
        .unwrap()
        .unwrap();
    assert!(cancelled.modified && cancelled.pending_action.is_some());
    let NetlistSavePlan::SelectPath(prepared) = state
        .prepare_save(&cancelled.session, cancelled.revision)
        .unwrap()
    else {
        panic!("Retry must remain available");
    };
    assert!(
        state
            .finish_save(prepared, Some(Path::new("closed.cir")), |_| Err(
                "injected write failure".into()
            ))
            .is_err()
    );
    assert!(state.pending_action.is_some() && state.document.editor.modified);
    assert_eq!(state.document.editor.text, info.text);
    let NetlistSavePlan::SelectPath(prepared) = state
        .prepare_save(&cancelled.session, cancelled.revision)
        .unwrap()
    else {
        panic!("Failure must keep retry available");
    };
    assert!(
        state
            .finish_save(prepared, Some(Path::new("closed.cir")), |_| Ok(()))
            .unwrap()
            .is_none()
    );
    assert!(state.session.is_none());
    assert!(!state.document.editor.modified);
}

#[test]
fn netlist_save_before_close_keeps_later_text_instead_of_closing_on_a_stale_snapshot() {
    let (mut state, info) = draft();
    let question = close_question(&mut state, &info);
    let NetlistSavePlan::SelectPath(prepared) = state
        .prepare_save(&question.session, question.revision)
        .unwrap()
    else {
        panic!("Unnamed source must use a selector");
    };
    state
        .document
        .editor
        .record_editor_text("later source".into());
    let reply = state
        .finish_save(prepared, Some(Path::new("older.cir")), |request| {
            assert_eq!(request.text, info.text);
            Ok(())
        })
        .unwrap()
        .unwrap();
    assert_eq!(reply.text, "later source");
    assert!(reply.modified && reply.pending_action.is_some());
}

#[test]
fn saved_state_write_after_internal_undo_cannot_discard_text_through_new_close_or_open() {
    for command in [
        NetlistEditorCommand::New,
        NetlistEditorCommand::RequestClose,
        NetlistEditorCommand::OpenFile,
    ] {
        let (mut state, info) = draft();
        let question = state
            .handle(
                NetlistEditorAction::Change {
                    session: info.session.clone(),
                    revision: info.revision,
                    command,
                },
                None,
            )
            .unwrap()
            .unwrap();
        let NetlistSavePlan::SelectPath(prepared) = state
            .prepare_save(&question.session, question.revision)
            .unwrap()
        else {
            panic!("Unnamed source must select a path");
        };
        assert!(state.document.editor.undo());
        assert_eq!(state.document.editor.text, "original source");
        assert!(!state.document.editor.modified);
        let result = state
            .finish_save(prepared, Some(Path::new("captured.cir")), |request| {
                assert_eq!(request.text, info.text);
                Ok(())
            })
            .unwrap()
            .expect("A differing draft must keep the window open");
        assert_eq!(result.session, info.session);
        assert_eq!(result.text, "original source");
        assert!(result.modified);
        assert_eq!(result.pending_action, question.pending_action);
        assert_eq!(result.generation, question.generation);
        assert!(!result.open_ready);
    }
}
