use std::path::Path;

use super::*;
use crate::netlist_editor::tests::{change, open};
use crate::netlist_editor::{
    NetlistEditorAction, NetlistEditorCommand, NetlistSavePlan, PendingAction,
};
use tiara_core::netlist_viewer::SelectionMode;

fn draft(state: &mut NetlistEditorState) -> NetlistEditorInfo {
    open(state, "generated source");
    state
        .document
        .load("owned.cir".into(), "saved source".into());
    state.document.editor.record_editor_text("draft Ω".into());
    state
        .document
        .editor
        .set_selection(1..4, SelectionMode::Column);
    state.info().unwrap()
}

fn question(state: &mut NetlistEditorState) -> NetlistEditorInfo {
    let info = draft(state);
    change(state, &info, NetlistEditorCommand::OpenFile)
        .unwrap()
        .unwrap()
}

fn ready(state: &mut NetlistEditorState) -> NetlistEditorInfo {
    let info = question(state);
    change(state, &info, NetlistEditorCommand::DiscardQuestion)
        .unwrap()
        .unwrap()
}

#[test]
fn netlist_open_cancel_question_and_discard_keep_the_complete_source_until_read_success() {
    let mut state = NetlistEditorState::default();
    let info = draft(&mut state);
    let before = state.document.clone();
    let info = change(&mut state, &info, NetlistEditorCommand::OpenFile)
        .unwrap()
        .unwrap();
    assert_eq!(info.pending_action, Some(PendingAction::Open));
    assert!(!info.open_ready);
    assert!(state.prepare_open(&info.session, info.revision).is_err());
    let info = change(&mut state, &info, NetlistEditorCommand::CancelQuestion)
        .unwrap()
        .unwrap();
    assert_eq!(state.document, before);
    assert!(!info.open_ready);
    let info = change(&mut state, &info, NetlistEditorCommand::OpenFile)
        .unwrap()
        .unwrap();
    let info = change(&mut state, &info, NetlistEditorCommand::DiscardQuestion)
        .unwrap()
        .unwrap();
    assert_eq!(state.document, before);
    assert!(info.open_ready);
    assert!(info.pending_action.is_none());
    let prepared = state.prepare_open(&info.session, info.revision).unwrap();
    let reply = state.finish_open(prepared, Ok(None)).unwrap().unwrap();
    assert_eq!(state.document, before);
    assert!(!reply.open_ready);
    assert!(matches!(reply.file_outcome, Some(FileOutcome::Cancelled)));
}

#[test]
fn netlist_open_clean_source_needs_no_question_and_success_adopts_only_the_read_result() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "generated source");
    let info = change(&mut state, &info, NetlistEditorCommand::OpenFile)
        .unwrap()
        .unwrap();
    assert!(info.pending_action.is_none());
    assert!(info.open_ready);
    assert_eq!(info.text, "generated source");
    let prepared = state.prepare_open(&info.session, info.revision).unwrap();
    let path = PathBuf::from("selected.net");
    let source = "* loaded Ω\nR1 1 0 2k\n.END\n";
    let reply = state
        .finish_open(prepared, Ok(Some((path.clone(), source.into()))))
        .unwrap()
        .unwrap();
    assert_eq!(reply.session, info.session);
    assert_eq!(reply.revision, info.revision + 1);
    assert_eq!(reply.generation, info.generation + 1);
    assert_eq!(reply.text, source);
    assert_eq!(state.document.file_name, path);
    assert_eq!(state.document.recent_files, [path]);
    assert!(!reply.modified);
    assert!(!reply.open_ready);
    assert!(matches!(reply.file_outcome, Some(FileOutcome::Opened)));
    assert_eq!(state.document.editor.selection, 0..0);
    assert_eq!(state.document.editor.selection_mode, SelectionMode::Normal);
    assert!(!state.document.editor.undo());
    assert!(!state.document.editor.modified);
}

#[test]
fn netlist_open_success_discards_old_history_and_selection_only_after_reading_the_new_source() {
    let mut state = NetlistEditorState::default();
    let info = ready(&mut state);
    assert_eq!(state.document.editor.selection_mode, SelectionMode::Column);
    let derived_generation = state.document.circuit_generation;
    let prepared = state.prepare_open(&info.session, info.revision).unwrap();
    let path = PathBuf::from("selected.cir");
    let reply = state
        .finish_open(prepared, Ok(Some((path.clone(), "new Ω source".into()))))
        .unwrap()
        .unwrap();
    assert_eq!(reply.session, info.session);
    assert_eq!(reply.generation, info.generation + 1);
    assert_eq!(state.document.circuit_generation, derived_generation + 1);
    assert_eq!(reply.text, "new Ω source");
    assert_eq!(
        state.document.recent_files,
        [path, PathBuf::from("owned.cir")]
    );
    assert_eq!(state.document.editor.selection, 0..0);
    assert_eq!(state.document.editor.selection_mode, SelectionMode::Normal);
    assert!(!state.document.editor.undo());
    assert!(!state.document.editor.modified);
}

#[test]
fn netlist_open_pending_read_blocks_edits_replacement_close_saves_and_duplicate_selection() {
    let mut state = NetlistEditorState::default();
    let info = ready(&mut state);
    let before = state.document.clone();
    assert!(state.prepare_open("obsolete", info.revision).is_err());
    assert!(
        state
            .prepare_open(&info.session, info.revision - 1)
            .is_err()
    );
    assert!(state.prepare_save(&info.session, info.revision).is_err());
    assert!(state.prepare_save_as(&info.session, info.revision).is_err());
    let prepared = state.prepare_open(&info.session, info.revision).unwrap();
    assert_eq!(prepared.path, Path::new("owned.cir"));
    assert!(state.prepare_open(&info.session, info.revision).is_err());
    assert!(
        state
            .handle(NetlistEditorAction::Open, Some("replacement"))
            .is_err()
    );
    for command in [
        NetlistEditorCommand::RequestClose,
        NetlistEditorCommand::New,
        NetlistEditorCommand::Text {
            selection: None,
            text: "blocked".into(),
        },
    ] {
        assert!(change(&mut state, &info, command).is_err());
    }
    state
        .finish_open(prepared, Err("injected read failure".into()))
        .unwrap();
    assert_eq!(state.document, before);
    let reply = state.info().unwrap();
    assert_eq!(reply.file_error.as_deref(), Some("injected read failure"));
    assert!(matches!(reply.file_outcome, Some(FileOutcome::Failed)));
    assert!(state.pending_operation.is_none());
    assert!(!reply.open_ready);
    assert!(change(&mut state, &reply, NetlistEditorCommand::OpenFile).is_ok());
}

#[test]
fn netlist_open_rejects_stale_session_revision_operation_and_intent_without_adopting_or_releasing()
{
    for obsolete_field in 0..5 {
        let mut state = NetlistEditorState::default();
        let info = ready(&mut state);
        let prepared = state.prepare_open(&info.session, info.revision).unwrap();
        match obsolete_field {
            0 => {
                state.session = Some("replacement".into());
            }
            1 => {
                state.revision += 1;
            }
            2 => {
                state.pending_operation = Some(prepared.operation + 1);
            }
            3 => {
                state.pending_action = Some(PendingAction::Close);
            }
            _ => {
                state.open_ready = false;
            }
        }
        let before = state.document.clone();
        let operation = state.pending_operation;
        let snapshot = serde_json::to_value(state.info()).unwrap();
        assert!(
            state
                .finish_open(
                    prepared,
                    Ok(Some(("obsolete.cir".into(), "must not load".into())))
                )
                .is_err()
        );
        assert_eq!(state.document, before);
        assert_eq!(state.pending_operation, operation);
        assert_eq!(serde_json::to_value(state.info()).unwrap(), snapshot);
    }
}

#[test]
fn netlist_open_after_successful_save_acknowledges_the_saved_revision_before_cancel_or_read_error()
{
    for failure in [false, true] {
        let mut state = NetlistEditorState::default();
        let info = question(&mut state);
        let generation = info.generation;
        let NetlistSavePlan::Write(prepared) =
            state.prepare_save(&info.session, info.revision).unwrap()
        else {
            panic!("Named draft must save to its owned path");
        };
        let saved = state
            .finish_save(prepared, Some(Path::new("owned.cir")), |request| {
                assert_eq!(request.text, info.text);
                Ok(())
            })
            .unwrap()
            .unwrap();
        assert!(!saved.modified);
        assert!(saved.open_ready);
        assert!(saved.pending_action.is_none());
        assert_eq!(saved.text, info.text);
        assert_eq!(saved.generation, generation);
        assert!(state.prepare_open(&info.session, info.revision).is_err());
        let before = state.document.clone();
        let prepared = state.prepare_open(&saved.session, saved.revision).unwrap();
        let result = if failure {
            Err("cannot read selected file".into())
        } else {
            Ok(None)
        };
        let reply = state.finish_open(prepared, result).unwrap().unwrap();
        assert_eq!(reply.revision, saved.revision + 1);
        assert_eq!(state.document, before);
        assert!(!reply.modified);
        assert!(!reply.open_ready);
        assert_eq!(reply.file_error.is_some(), failure);
        assert!(
            change(
                &mut state,
                &reply,
                NetlistEditorCommand::Text {
                    selection: None,
                    text: "retry edit".into()
                }
            )
            .is_ok()
        );
    }
}

#[test]
fn netlist_open_unsuccessful_save_never_starts_reading_or_discards_later_source() {
    for outcome in 0..3 {
        let mut state = NetlistEditorState::default();
        let info = question(&mut state);
        let NetlistSavePlan::Write(prepared) =
            state.prepare_save(&info.session, info.revision).unwrap()
        else {
            panic!("Named draft must save to its owned path");
        };
        if outcome == 2 {
            state
                .document
                .editor
                .record_editor_text("later source".into());
        }
        let before = state.document.clone();
        let result = state.finish_save(
            prepared,
            (outcome != 0).then_some(Path::new("owned.cir")),
            |_| {
                if outcome == 1 {
                    Err("write failure".into())
                } else {
                    Ok(())
                }
            },
        );
        assert_eq!(result.is_err(), outcome == 1);
        if outcome != 2 {
            assert_eq!(state.document, before);
        }
        let reply = state.info().unwrap();
        assert!(!reply.open_ready);
        assert_eq!(reply.pending_action, Some(PendingAction::Open));
        assert!(state.prepare_open(&reply.session, reply.revision).is_err());
        if outcome == 2 {
            assert_eq!(reply.text, "later source");
            assert!(reply.modified);
            assert_eq!(reply.generation, info.generation);
            assert!(state.document.editor.undo());
            assert_eq!(state.document.editor.text, info.text);
            assert!(!state.document.editor.modified);
        }
    }
}

#[test]
fn netlist_open_exit_can_replace_question_or_ready_continuation_without_discarding_the_draft() {
    for discarded in [false, true] {
        let mut state = NetlistEditorState::default();
        let info = if discarded {
            ready(&mut state)
        } else {
            question(&mut state)
        };
        let before = state.document.clone();
        let reply = change(&mut state, &info, NetlistEditorCommand::RequestClose)
            .unwrap()
            .unwrap();
        assert_eq!(reply.pending_action, Some(PendingAction::Close));
        assert!(!reply.open_ready);
        assert_eq!(state.document, before);
        assert!(state.prepare_open(&reply.session, reply.revision).is_err());
    }
}
