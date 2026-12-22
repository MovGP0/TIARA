use super::tests::{change, open};
use super::*;

fn delete(info: &NetlistEditorInfo, start: usize, end: usize) -> NetlistEditorCommand {
    NetlistEditorCommand::Delete {
        source: NetlistSelectionSource {
            text: info.text.clone(),
            generation: info.generation,
            selection: NetlistSelection { start, end },
        },
    }
}

#[test]
fn netlist_delete_uses_exact_unicode_range_and_one_shared_undo_without_changing_file_identity() {
    for mode in [
        SelectionMode::Normal,
        SelectionMode::Line,
        SelectionMode::Column,
    ] {
        let mut state = NetlistEditorState::default();
        open(&mut state, "generated");
        state
            .document
            .load("owned.cir".into(), "AΩ😀\r\nZ\n".into());
        state.document.editor.set_selection(0..1, mode);
        let info = state.info().unwrap();
        let before = state.document.clone();
        let result = change(&mut state, &info, delete(&info, 1, 9))
            .unwrap()
            .unwrap();
        assert_eq!(result.text, "AZ\n");
        assert_eq!((result.selection.start, result.selection.end), (1, 1));
        assert_eq!(result.selection_mode, "normal");
        assert!(result.modified && result.can_undo);
        assert_eq!(result.generation, info.generation);
        assert_eq!(result.session, info.session);
        assert_eq!(result.revision, info.revision + 1);
        assert_eq!(state.document.file_name, before.file_name);
        assert_eq!(state.document.recent_files, before.recent_files);
        assert_eq!(state.document.circuit_generation, before.circuit_generation);
        let restored = change(&mut state, &result, NetlistEditorCommand::Undo)
            .unwrap()
            .unwrap();
        assert_eq!(restored.text, info.text);
        assert!(!restored.modified && !restored.can_undo);
        assert_eq!((restored.selection.start, restored.selection.end), (1, 9));
        assert_eq!(state.document.editor.selection_mode, mode);
    }
}

#[test]
fn netlist_delete_empty_range_preserves_every_document_field_and_existing_history() {
    for original in ["", "AΩ😀\r\nZ"] {
        let mut state = NetlistEditorState::default();
        open(&mut state, original);
        state
            .document
            .editor
            .record_editor_text(format!("{original}x"));
        state
            .document
            .editor
            .set_selection(0..1, SelectionMode::Column);
        let info = state.info().unwrap();
        let before = state.document.clone();
        let result = change(
            &mut state,
            &info,
            delete(&info, original.len(), original.len()),
        )
        .unwrap()
        .unwrap();
        assert_eq!(state.document, before);
        assert_eq!(result.can_undo, info.can_undo);
        assert_eq!(result.modified, info.modified);
    }
}

#[test]
fn netlist_delete_invalid_utf8_or_obsolete_source_does_not_mutate_any_state() {
    for (start, end) in [(2, 7), (1, 6), (9, 3), (0, 99)] {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "AΩ😀\r\nZ");
        let before = state.document.clone();
        assert!(change(&mut state, &info, delete(&info, start, end)).is_err());
        assert_eq!(state.document, before);
        assert_eq!(
            serde_json::to_value(state.info()).unwrap(),
            serde_json::to_value(Some(&info)).unwrap()
        );
    }
    for stale in 0..4 {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "source");
        let mut request = info.clone();
        match stale {
            0 => request.session = "obsolete".into(),
            1 => request.revision += 1,
            2 => request.generation += 1,
            _ => request.text = "different".into(),
        }
        let before = state.document.clone();
        assert!(change(&mut state, &request, delete(&request, 0, 1)).is_err());
        assert_eq!(state.document, before);
        assert_eq!(state.revision, info.revision);
    }
}

#[test]
fn netlist_delete_read_only_questions_and_pending_operations_preserve_source() {
    for blocked in 0..7 {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "source");
        match blocked {
            0 => state.document.editor.read_only = true,
            1 => state.pending_action = Some(PendingAction::Close),
            2 => state.pending_action = Some(PendingAction::New),
            3 => state.pending_action = Some(PendingAction::Open),
            4 => state.open_ready = true,
            5 => {
                state.prepare_save_as(&info.session, info.revision).unwrap();
            }
            _ => {
                state
                    .prepare_paste_command(
                        &info.session,
                        info.revision,
                        NetlistEditorCommand::Paste {
                            source: NetlistSelectionSource {
                                text: info.text.clone(),
                                generation: info.generation,
                                selection: NetlistSelection { start: 0, end: 1 },
                            },
                        },
                    )
                    .unwrap();
            }
        }
        let before = state.document.clone();
        assert!(change(&mut state, &info, delete(&info, 0, 1)).is_err());
        assert_eq!(state.document, before);
        assert_eq!(state.revision, info.revision);
    }
}

#[test]
fn netlist_delete_can_restore_the_latest_saved_checkpoint_and_preserves_embedded_nul() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "A\0Z");
    let info = change(
        &mut state,
        &info,
        NetlistEditorCommand::Text {
            text: "A\0ΩZ".into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let result = change(&mut state, &info, delete(&info, 2, 4))
        .unwrap()
        .unwrap();
    assert_eq!(result.text, "A\0Z");
    assert!(!result.modified);
    assert!(result.can_undo);
    let restored = change(&mut state, &result, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(restored.text, "A\0ΩZ");
    assert!(restored.modified);
    let result = change(&mut state, &restored, delete(&restored, 1, 2))
        .unwrap()
        .unwrap();
    assert_eq!(result.text, "AΩZ");
}

#[test]
fn netlist_delete_actual_json_dispatch_changes_only_the_netlist_and_retains_close_guard() {
    let editor = crate::Editor::default();
    let sheet = serde_json::to_value(editor.snapshot()).unwrap();
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "R1 1 0 1k\r\n.END\r\n");
    let action = serde_json::from_value(serde_json::json!({
        "type": "change", "session": info.session, "revision": info.revision,
        "command": { "type": "delete", "source": { "text": info.text, "generation": info.generation, "selection": { "start": 0, "end": 11 } } }
    })).unwrap();
    let result = state.handle(action, None).unwrap().unwrap();
    assert_eq!(result.text, ".END\r\n");
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), sheet);
    let result = change(&mut state, &result, NetlistEditorCommand::RequestClose)
        .unwrap()
        .unwrap();
    assert!(matches!(result.pending_action, Some(PendingAction::Close)));
}
