use std::path::Path;

use super::tests::{change, open};
use super::*;
use tiara_core::netlist_viewer::SelectionMode;

fn typed(state: &mut NetlistEditorState) -> NetlistEditorInfo {
    let info = open(state, "generated source");
    change(
        state,
        &info,
        NetlistEditorCommand::Text {
            selection: None,
            text: "unsaved Ω draft".into(),
        },
    )
    .unwrap()
    .unwrap()
}

#[test]
fn netlist_new_clean_source_resets_path_history_selection_and_generation_but_keeps_window_and_recents()
 {
    let mut state = NetlistEditorState::default();
    open(&mut state, "generated source");
    state.document.load("saved.cir".into(), "source".into());
    state
        .document
        .editor
        .record_editor_text("saved edit".into());
    state.document.editor.mark_saved();
    state
        .document
        .editor
        .set_selection(1..4, SelectionMode::Column);
    let info = state.info().unwrap();
    let recent = state.document.recent_files.clone();
    let fresh = change(&mut state, &info, NetlistEditorCommand::New)
        .unwrap()
        .unwrap();
    assert_eq!(fresh.session, info.session);
    assert_eq!(fresh.generation, info.generation + 1);
    assert_eq!(fresh.text, "");
    assert_eq!(fresh.file_name, "noname.cir");
    assert!(!fresh.modified);
    assert!(fresh.pending_action.is_none());
    assert_eq!(state.document.recent_files, recent);
    assert_eq!(state.document.editor.selection, 0..0);
    assert_eq!(state.document.editor.selection_mode, SelectionMode::Normal);
    assert!(!state.document.editor.undo());
    assert!(!state.document.editor.modified);
    assert!(change(&mut state, &info, NetlistEditorCommand::New).is_err());
}

#[test]
fn netlist_new_cancel_keeps_every_document_field_and_discard_performs_only_the_requested_reset() {
    for discard in [false, true] {
        let mut state = NetlistEditorState::default();
        let info = typed(&mut state);
        let before = state.document.clone();
        let question = change(&mut state, &info, NetlistEditorCommand::New)
            .unwrap()
            .unwrap();
        assert_eq!(question.pending_action, Some(PendingAction::New));
        assert_eq!(state.document, before);
        assert!(
            change(
                &mut state,
                &question,
                NetlistEditorCommand::Text {
                    selection: None,
                    text: "blocked".into()
                }
            )
            .is_err()
        );
        assert!(
            state
                .prepare_save_as(&question.session, question.revision)
                .is_err()
        );
        let command = if discard {
            NetlistEditorCommand::DiscardQuestion
        } else {
            NetlistEditorCommand::CancelQuestion
        };
        let result = change(&mut state, &question, command).unwrap().unwrap();
        assert_eq!(result.session, info.session);
        assert!(result.pending_action.is_none());
        if discard {
            assert!(result.text.is_empty());
            assert!(!result.modified);
            assert_eq!(result.generation, info.generation + 1);
        } else {
            assert_eq!(state.document, before);
            assert_eq!(result.generation, info.generation);
        }
    }
}

#[test]
fn netlist_new_after_saving_a_named_draft_writes_before_reset_and_keeps_the_editor_open() {
    let mut state = NetlistEditorState::default();
    let info = typed(&mut state);
    state.document.file_name = "owned.cir".into();
    let question = change(&mut state, &info, NetlistEditorCommand::New)
        .unwrap()
        .unwrap();
    let NetlistSavePlan::Write(prepared) = state
        .prepare_save(&question.session, question.revision)
        .unwrap()
    else {
        panic!("Named source must save without a selector");
    };
    let result = state
        .finish_save(prepared, Some(Path::new("owned.cir")), |request| {
            assert_eq!(request.text, info.text);
            assert_eq!(request.path, Path::new("owned.cir"));
            Ok(())
        })
        .unwrap()
        .unwrap();
    assert_eq!(result.session, info.session);
    assert_eq!(result.file_name, "noname.cir");
    assert_eq!(result.generation, info.generation + 1);
    assert!(result.text.is_empty());
    assert!(!result.modified);
    assert!(result.file_outcome.is_none());
    assert!(result.pending_action.is_none());
}

#[test]
fn netlist_new_save_cancel_failure_and_later_text_keep_the_source_and_veto_the_reset() {
    for outcome in ["cancel", "error", "later"] {
        let mut state = NetlistEditorState::default();
        let info = typed(&mut state);
        let before = state.document.clone();
        let question = change(&mut state, &info, NetlistEditorCommand::New)
            .unwrap()
            .unwrap();
        let NetlistSavePlan::SelectPath(prepared) = state
            .prepare_save(&question.session, question.revision)
            .unwrap()
        else {
            panic!("Unnamed source must use a selector");
        };
        if outcome == "later" {
            state
                .document
                .editor
                .record_editor_text("later source".into());
        }
        let destination = (outcome != "cancel").then_some(Path::new("chosen.cir"));
        let finished = state.finish_save(prepared, destination, |request| {
            assert_ne!(outcome, "cancel", "Cancel must not write");
            assert_eq!(request.text, info.text);
            if outcome == "error" {
                Err("injected write error".into())
            } else {
                Ok(())
            }
        });
        if outcome == "error" {
            assert_eq!(finished.unwrap_err(), "injected write error");
            assert_eq!(state.revision, question.revision);
        } else {
            assert!(finished.unwrap().is_some());
        }
        let retained = state.info().unwrap();
        assert_eq!(retained.pending_action, Some(PendingAction::New));
        assert_eq!(retained.generation, info.generation);
        assert!(retained.modified);
        if outcome == "later" {
            assert_eq!(retained.text, "later source");
        } else {
            assert_eq!(state.document, before);
        }
        let retry = state
            .prepare_save(&retained.session, retained.revision)
            .unwrap();
        assert!(!matches!(retry, NetlistSavePlan::Done(_)));
    }
}

#[test]
fn netlist_new_question_can_be_replaced_by_exit_without_resetting_the_unsaved_source() {
    let mut state = NetlistEditorState::default();
    let info = typed(&mut state);
    let before = state.document.clone();
    let question = change(&mut state, &info, NetlistEditorCommand::New)
        .unwrap()
        .unwrap();
    let exit = change(&mut state, &question, NetlistEditorCommand::RequestClose)
        .unwrap()
        .unwrap();
    assert_eq!(exit.pending_action, Some(PendingAction::Close));
    assert_eq!(state.document, before);
    let cancelled = change(&mut state, &exit, NetlistEditorCommand::CancelQuestion)
        .unwrap()
        .unwrap();
    assert_eq!(state.document, before);
    assert_eq!(cancelled.generation, info.generation);
    assert!(cancelled.pending_action.is_none());
}
