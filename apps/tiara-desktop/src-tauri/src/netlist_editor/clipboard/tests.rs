use super::*;
use crate::netlist_editor::tests::{change, open};
use crate::netlist_editor::{NetlistEditorAction, NetlistEditorCommand, PendingAction};
use tiara_core::netlist_viewer::SelectionMode;

pub(super) fn source(info: &NetlistEditorInfo, start: usize, end: usize) -> NetlistSelectionSource {
    NetlistSelectionSource {
        text: info.text.clone(),
        generation: info.generation,
        selection: NetlistSelection { start, end },
    }
}

#[test]
fn netlist_cut_writes_exact_unicode_and_crlf_before_one_grouped_edit_and_undo_restores_selection() {
    let mut state = NetlistEditorState::default();
    let text = "AΩ😀\r\nZ";
    let info = open(&mut state, text);
    state
        .document
        .editor
        .set_selection(1..3, SelectionMode::Column);
    let before = state.document.clone();
    let prepared = state
        .prepare_cut(&info.session, info.revision, source(&info, 1, 9))
        .unwrap()
        .unwrap();
    assert_eq!(state.document, before);
    let result = state
        .finish_cut(prepared, |payload| {
            assert_eq!(payload.text, "Ω😀\r\n");
            assert_eq!(payload.selection_mode, SelectionMode::Column);
            Ok(())
        })
        .unwrap()
        .unwrap();
    assert_eq!(result.text, "AZ");
    assert_eq!(result.session, info.session);
    assert_eq!(result.generation, info.generation);
    assert_eq!(result.revision, info.revision + 1);
    assert!(result.modified && result.can_undo);
    assert_eq!((result.selection.start, result.selection.end), (1, 1));
    assert_eq!(result.selection_mode, "normal");
    assert_eq!(state.document.file_name, before.file_name);
    assert_eq!(state.document.recent_files, before.recent_files);
    let restored = change(&mut state, &result, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(restored.text, text);
    assert!(!restored.modified);
    assert!(!restored.can_undo);
    assert_eq!((restored.selection.start, restored.selection.end), (1, 9));
    assert_eq!(restored.selection_mode, "column");
}

#[test]
fn netlist_cut_clipboard_failure_unavailability_and_cancellation_preserve_every_document_field_and_allow_retry()
 {
    for error in [
        "clipboard failed",
        "clipboard unavailable",
        "clipboard cancelled",
    ] {
        let mut state = NetlistEditorState::default();
        open(&mut state, "generated");
        state
            .document
            .load("owned.cir".into(), "saved Ω text".into());
        state
            .document
            .editor
            .record_editor_text("draft Ω text".into());
        state
            .document
            .editor
            .set_selection(1..4, SelectionMode::Line);
        let info = state.info().unwrap();
        let before = state.document.clone();
        let prepared = state
            .prepare_cut(&info.session, info.revision, source(&info, 0, 5))
            .unwrap()
            .unwrap();
        assert_eq!(
            state
                .finish_cut(prepared, |_| Err(error.into()))
                .unwrap_err(),
            error
        );
        assert_eq!(state.document, before);
        assert_eq!(state.revision, info.revision);
        assert!(state.pending_operation.is_none());
        let prepared = state
            .prepare_cut(&info.session, info.revision, source(&info, 0, 5))
            .unwrap()
            .unwrap();
        let result = state.finish_cut(prepared, |_| Ok(())).unwrap().unwrap();
        assert_eq!(result.text, " Ω text");
        assert!(result.modified);
    }
}

#[test]
fn netlist_cut_invalid_empty_read_only_or_obsolete_selections_do_not_reserve_an_operation() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "AΩ😀Z");
    let before = state.document.clone();
    for (start, end) in [(2, 3), (3, 6), (8, 3), (0, 100)] {
        assert!(
            state
                .prepare_cut(&info.session, info.revision, source(&info, start, end))
                .is_err()
        );
        assert!(state.pending_operation.is_none());
        assert_eq!(state.document, before);
    }
    assert!(
        state
            .prepare_cut(&info.session, info.revision, source(&info, 3, 3))
            .unwrap()
            .is_none()
    );
    let mut obsolete = source(&info, 0, 1);
    obsolete.generation += 1;
    assert!(
        state
            .prepare_cut(&info.session, info.revision, obsolete)
            .is_err()
    );
    let mut obsolete = source(&info, 0, 1);
    obsolete.text = "different source".into();
    assert!(
        state
            .prepare_cut(&info.session, info.revision, obsolete)
            .is_err()
    );
    assert!(
        state
            .prepare_cut("obsolete", info.revision, source(&info, 0, 1))
            .is_err()
    );
    assert!(
        state
            .prepare_cut(&info.session, info.revision + 1, source(&info, 0, 1))
            .is_err()
    );
    state.document.editor.read_only = true;
    assert!(
        state
            .prepare_cut(&info.session, info.revision, source(&info, 0, 1))
            .is_err()
    );
    assert!(state.pending_operation.is_none());
}

#[test]
fn netlist_cut_rejects_stale_completions_before_clipboard_access_or_document_mutation() {
    for obsolete_field in 0..10 {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "selected Ω source");
        let prepared = state
            .prepare_cut(&info.session, info.revision, source(&info, 0, 8))
            .unwrap()
            .unwrap();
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
                state.document.reset_generation += 1;
            }
            4 => {
                state
                    .document
                    .editor
                    .record_editor_text("later source".into());
            }
            5 => {
                state.document.file_name = "different.cir".into();
            }
            6 => {
                state.document.editor.read_only = true;
            }
            7 => {
                state.document.editor.selection_mode = SelectionMode::Line;
            }
            8 => {
                state.pending_action = Some(PendingAction::Close);
            }
            _ => {
                state.open_ready = true;
            }
        }
        let before = state.document.clone();
        let pending = state.pending_operation;
        let revision = state.revision;
        assert!(
            state
                .finish_cut(prepared, |_| panic!(
                    "Stale cut must not access the clipboard"
                ))
                .is_err()
        );
        assert_eq!(state.document, before);
        assert_eq!(state.pending_operation, pending);
        assert_eq!(state.revision, revision);
    }
}

#[test]
fn netlist_cut_pending_operation_blocks_edits_undo_replacement_file_operations_and_duplicate_cuts()
{
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "selected source");
    let prepared = state
        .prepare_cut(&info.session, info.revision, source(&info, 0, 8))
        .unwrap()
        .unwrap();
    let before = state.document.clone();
    for command in [
        NetlistEditorCommand::Undo,
        NetlistEditorCommand::RequestClose,
        NetlistEditorCommand::New,
        NetlistEditorCommand::Text {
            text: "blocked edit".into(),
            selection: None,
        },
    ] {
        assert!(change(&mut state, &info, command).is_err());
    }
    assert!(
        state
            .handle(NetlistEditorAction::Open, Some("replacement"))
            .is_err()
    );
    assert!(
        state
            .prepare_cut(&info.session, info.revision, source(&info, 0, 8))
            .is_err()
    );
    assert!(state.prepare_save(&info.session, info.revision).is_err());
    assert!(state.prepare_save_as(&info.session, info.revision).is_err());
    assert!(state.prepare_open(&info.session, info.revision).is_err());
    assert_eq!(state.document, before);
    assert_eq!(state.exit_info().unwrap().text, info.text);
    state
        .finish_cut(prepared, |_| Err("clipboard unavailable".into()))
        .unwrap_err();
    assert!(change(&mut state, &info, NetlistEditorCommand::RequestClose).is_ok());
}

#[test]
fn netlist_cut_is_refused_during_questions_open_continuations_or_file_selection() {
    for command in [
        NetlistEditorCommand::New,
        NetlistEditorCommand::RequestClose,
        NetlistEditorCommand::OpenFile,
    ] {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "original");
        let info = change(
            &mut state,
            &info,
            NetlistEditorCommand::Text {
                text: "draft".into(),
                selection: None,
            },
        )
        .unwrap()
        .unwrap();
        let info = change(&mut state, &info, command).unwrap().unwrap();
        assert!(
            state
                .prepare_cut(&info.session, info.revision, source(&info, 0, 2))
                .is_err()
        );
    }
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "original");
    let prepared = state.prepare_save_as(&info.session, info.revision).unwrap();
    assert!(
        state
            .prepare_cut(&info.session, info.revision, source(&info, 0, 2))
            .is_err()
    );
    let info = state
        .finish_save(prepared, None, |_| panic!("Cancel must not write"))
        .unwrap()
        .unwrap();
    let info = change(&mut state, &info, NetlistEditorCommand::OpenFile)
        .unwrap()
        .unwrap();
    assert!(info.open_ready);
    assert!(
        state
            .prepare_cut(&info.session, info.revision, source(&info, 0, 2))
            .is_err()
    );
}

#[test]
fn netlist_cut_can_return_to_the_saved_checkpoint_without_losing_existing_history() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "saved");
    let info = change(
        &mut state,
        &info,
        NetlistEditorCommand::Text {
            text: "saved extra".into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let prepared = state
        .prepare_cut(&info.session, info.revision, source(&info, 5, 11))
        .unwrap()
        .unwrap();
    let info = state
        .finish_cut(prepared, |payload| {
            assert_eq!(payload.text, " extra");
            Ok(())
        })
        .unwrap()
        .unwrap();
    assert_eq!(info.text, "saved");
    assert!(!info.modified);
    let info = change(&mut state, &info, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(info.text, "saved extra");
    assert!(info.modified);
    assert!(info.can_undo);
    let info = change(&mut state, &info, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(info.text, "saved");
    assert!(!info.modified);
}

#[test]
fn netlist_cut_rpc_requires_a_source_snapshot_and_serializes_read_only_and_caret_state() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "AΩ😀Z");
    let command: NetlistEditorCommand = serde_json::from_value(serde_json::json!({
        "type": "cut", "source": { "text": info.text, "generation": info.generation, "selection": { "start": 3, "end": 7 } }
    })).unwrap();
    let prepared = state
        .prepare_clipboard_command(&info.session, info.revision, command)
        .unwrap()
        .unwrap();
    let result = state
        .finish_cut(prepared, |payload| {
            assert_eq!(payload.text, "😀");
            Ok(())
        })
        .unwrap()
        .unwrap();
    let value = serde_json::to_value(result).unwrap();
    assert_eq!(value["text"], "AΩZ");
    assert_eq!(value["readOnly"], false);
    assert_eq!(
        value["selection"],
        serde_json::json!({ "start": 3, "end": 3 })
    );
    for invalid in [
        serde_json::json!({ "type": "cut", "source": { "generation": 1, "selection": { "start": 0, "end": 1 } } }),
        serde_json::json!({ "type": "cut", "source": { "text": "source", "generation": 1, "selection": { "start": -1, "end": 1 } } }),
        serde_json::json!({ "type": "cut", "source": { "text": "source", "generation": 1, "selection": { "start": 0, "end": 1 }, "unknown": true } }),
    ] {
        assert!(serde_json::from_value::<NetlistEditorCommand>(invalid).is_err());
    }
}

#[test]
fn netlist_cut_refuses_embedded_nul_before_reservation_but_allows_selections_around_it() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "left\0right");
    let before = state.document.clone();
    let result = state.prepare_cut(
        &info.session,
        info.revision,
        source(&info, 0, info.text.len()),
    );
    assert!(
        result.is_err(),
        "Windows text reads stop at NUL; Cut must refuse this payload"
    );
    assert!(state.pending_operation.is_none());
    assert_eq!(state.document, before);
    assert_eq!(state.revision, info.revision);
    for (start, end, copied, remaining) in [(0, 4, "left", "\0right"), (5, 10, "right", "left\0")] {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "left\0right");
        let prepared = state
            .prepare_cut(&info.session, info.revision, source(&info, start, end))
            .unwrap()
            .unwrap();
        let info = state
            .finish_cut(prepared, |payload| {
                assert_eq!(payload.text, copied);
                Ok(())
            })
            .unwrap()
            .unwrap();
        assert_eq!(info.text, remaining);
        let info = change(&mut state, &info, NetlistEditorCommand::Undo)
            .unwrap()
            .unwrap();
        assert_eq!(info.text, "left\0right");
        assert!(!info.modified);
    }
}
