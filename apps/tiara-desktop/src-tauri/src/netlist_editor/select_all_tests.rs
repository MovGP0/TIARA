use super::tests::{change, open};
use super::*;

fn select_all(info: &NetlistEditorInfo) -> NetlistEditorCommand {
    NetlistEditorCommand::SelectAll {
        text: info.text.clone(),
        generation: info.generation,
    }
}

#[test]
fn netlist_select_all_preserves_every_document_field_except_selection_for_empty_and_read_only_source()
 {
    for original in ["", "AΩ😀\r\nZ\r\n"] {
        for read_only in [true, false] {
            let mut state = NetlistEditorState::default();
            open(&mut state, "generated");
            state.document.load("owned.cir".into(), original.into());
            state
                .document
                .editor
                .set_selection(0..0, SelectionMode::Column);
            state.document.editor.read_only = read_only;
            let info = state.info().unwrap();
            let mut expected = state.document.clone();
            expected.editor.selection = 0..original.len();
            expected.editor.selection_mode = SelectionMode::Normal;
            let result = change(&mut state, &info, select_all(&info))
                .unwrap()
                .unwrap();
            assert_eq!(state.document, expected);
            assert_eq!(
                (result.selection.start, result.selection.end),
                (0, original.len())
            );
            assert_eq!(result.selection_mode, "normal");
            assert_eq!(result.session, info.session);
            assert_eq!(result.generation, info.generation);
            assert_eq!(result.revision, info.revision + 1);
            assert_eq!(result.read_only, read_only);
            assert!(!result.can_undo && !result.modified);
        }
    }
}

#[test]
fn netlist_select_all_keeps_existing_history_and_latest_saved_checkpoint() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "original");
    change(
        &mut state,
        &info,
        NetlistEditorCommand::Text {
            text: "draft Ω".into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    state.document.editor.record_saved_text("draft Ω");
    let info = state.info().unwrap();
    let mut expected = state.document.clone();
    expected.editor.selection = 0..info.text.len();
    expected.editor.selection_mode = SelectionMode::Normal;
    let result = change(&mut state, &info, select_all(&info))
        .unwrap()
        .unwrap();
    assert_eq!(state.document, expected);
    assert!(result.can_undo && !result.modified);
    let restored = change(&mut state, &result, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(restored.text, "original");
    assert!(restored.modified && !restored.can_undo);
}

#[test]
fn netlist_select_all_stale_or_pending_requests_cannot_change_document_or_revision() {
    for blocked in 0..11 {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "source Ω");
        let mut request = info.clone();
        match blocked {
            0 => request.session = "obsolete".into(),
            1 => request.revision += 1,
            2 => request.generation += 1,
            3 => request.text = "different".into(),
            4 => state.pending_action = Some(PendingAction::Close),
            5 => state.pending_action = Some(PendingAction::New),
            6 => state.pending_action = Some(PendingAction::Open),
            7 => state.open_ready = true,
            8 => {
                state.prepare_save_as(&info.session, info.revision).unwrap();
            }
            9 => {
                state.pending_operation = Some(100);
            }
            _ => {
                state.session = None;
            }
        }
        let before = state.document.clone();
        let stamp = serde_json::to_value(state.info()).unwrap();
        assert!(change(&mut state, &request, select_all(&request)).is_err());
        assert_eq!(state.document, before);
        assert_eq!(serde_json::to_value(state.info()).unwrap(), stamp);
    }
}

#[test]
fn netlist_select_all_actual_dispatch_leaves_the_schematic_unchanged_and_enables_full_source_delete()
 {
    let editor = crate::Editor::default();
    let sheet = serde_json::to_value(editor.snapshot()).unwrap();
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "R1 1 0 1k\r\n.END\r\n");
    let action = serde_json::from_value(serde_json::json!({
        "type": "change", "session": info.session, "revision": info.revision,
        "command": { "type": "selectAll", "text": info.text, "generation": info.generation }
    }))
    .unwrap();
    let result = state.handle(action, None).unwrap().unwrap();
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), sheet);
    let command = NetlistEditorCommand::Delete {
        source: NetlistSelectionSource {
            text: result.text.clone(),
            generation: result.generation,
            selection: result.selection,
        },
    };
    let result = change(&mut state, &result, command).unwrap().unwrap();
    assert_eq!(result.text, "");
    let restored = change(&mut state, &result, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(restored.text, info.text);
    assert!(!restored.can_undo && !restored.modified);
}
