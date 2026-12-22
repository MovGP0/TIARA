use std::path::Path;

use super::tests::{change, open};
use super::*;

fn edit(state: &mut NetlistEditorState, info: &NetlistEditorInfo, text: &str) -> NetlistEditorInfo {
    change(
        state,
        info,
        NetlistEditorCommand::Text {
            text: text.into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap()
}

#[test]
fn netlist_undo_without_history_or_in_read_only_mode_does_not_change_source_or_saved_state() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "generated Ω source");
    assert!(!info.can_undo);
    let before = state.document.clone();
    let info = change(&mut state, &info, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(state.document, before);
    assert!(!info.can_undo);
    assert!(!info.modified);
    let info = edit(&mut state, &info, "modified source");
    state.document.editor.read_only = true;
    assert!(!state.info().unwrap().can_undo);
    let before = state.document.clone();
    let info = change(&mut state, &info, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(state.document, before);
    assert_eq!(info.text, "modified source");
    assert!(info.modified);
    assert!(!info.can_undo);
}

#[test]
fn netlist_undo_restores_pre_edit_unicode_selection_and_the_current_saved_checkpoint() {
    let mut state = NetlistEditorState::default();
    let source = "AΩ😀Z\n";
    let info = open(&mut state, source);
    let info = change(
        &mut state,
        &info,
        NetlistEditorCommand::Text {
            text: "AΩxZ\n".into(),
            selection: Some(NetlistSelection { start: 3, end: 7 }),
        },
    )
    .unwrap()
    .unwrap();
    assert!(info.modified && info.can_undo);
    let result = change(&mut state, &info, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(result.session, info.session);
    assert_eq!(result.generation, info.generation);
    assert_eq!(result.revision, info.revision + 1);
    assert_eq!(result.text, source);
    assert_eq!((result.selection.start, result.selection.end), (3, 7));
    assert_eq!(result.selection_mode, "normal");
    assert!(!result.modified);
    assert!(!result.can_undo);
}

#[test]
fn netlist_undo_validates_byte_boundaries_and_retains_core_selection_modes() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "AΩ😀Z");
    let info = change(
        &mut state,
        &info,
        NetlistEditorCommand::Text {
            text: "changed".into(),
            selection: Some(NetlistSelection { start: 2, end: 6 }),
        },
    )
    .unwrap()
    .unwrap();
    let info = change(&mut state, &info, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!((info.selection.start, info.selection.end), (1, 3));
    state
        .document
        .editor
        .set_selection(3..7, SelectionMode::Column);
    let info = edit(&mut state, &info, "another change");
    let info = change(&mut state, &info, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!((info.selection.start, info.selection.end), (3, 7));
    assert_eq!(info.selection_mode, "column");
}

#[test]
fn netlist_undo_compares_every_restored_source_to_the_latest_successful_save() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "original");
    let info = edit(&mut state, &info, "written Ω");
    let info = edit(&mut state, &info, "different");
    let info = edit(&mut state, &info, "written Ω");
    let prepared = state.prepare_save_as(&info.session, info.revision).unwrap();
    let info = state
        .finish_save(prepared, Some(Path::new("owned.cir")), |request| {
            assert_eq!(request.text, "written Ω");
            Ok(())
        })
        .unwrap()
        .unwrap();
    assert!(info.can_undo);
    assert!(!info.modified);
    let info = change(&mut state, &info, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(info.text, "different");
    assert!(info.modified);
    let info = change(&mut state, &info, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(info.text, "written Ω");
    assert!(!info.modified);
    assert_eq!(info.file_name, "owned.cir");
    let info = change(&mut state, &info, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(info.text, "original");
    assert!(info.modified);
    assert!(!info.can_undo);
}

#[test]
fn netlist_undo_stale_owner_and_revision_cannot_consume_the_current_history() {
    let mut state = NetlistEditorState::default();
    let first = open(&mut state, "original");
    let info = edit(&mut state, &first, "draft");
    let before = state.document.clone();
    assert!(change(&mut state, &first, NetlistEditorCommand::Undo).is_err());
    let mut obsolete = info.clone();
    obsolete.session = "obsolete".into();
    assert!(change(&mut state, &obsolete, NetlistEditorCommand::Undo).is_err());
    assert_eq!(state.document, before);
    let info = change(&mut state, &info, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(info.text, "original");
    assert!(!info.can_undo);
}

#[test]
fn netlist_undo_questions_file_operations_and_open_continuations_cannot_consume_history() {
    for command in [
        NetlistEditorCommand::New,
        NetlistEditorCommand::RequestClose,
        NetlistEditorCommand::OpenFile,
    ] {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "original");
        let info = edit(&mut state, &info, "draft");
        let info = change(&mut state, &info, command).unwrap().unwrap();
        let before = state.document.clone();
        assert!(change(&mut state, &info, NetlistEditorCommand::Undo).is_err());
        assert_eq!(state.document, before);
    }
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "original");
    let info = edit(&mut state, &info, "draft");
    let prepared = state.prepare_save_as(&info.session, info.revision).unwrap();
    let before = state.document.clone();
    assert!(change(&mut state, &info, NetlistEditorCommand::Undo).is_err());
    assert_eq!(state.document, before);
    let info = state
        .finish_save(prepared, None, |_| panic!("Cancel must not write"))
        .unwrap()
        .unwrap();
    let info = change(&mut state, &info, NetlistEditorCommand::OpenFile)
        .unwrap()
        .unwrap();
    let info = change(&mut state, &info, NetlistEditorCommand::DiscardQuestion)
        .unwrap()
        .unwrap();
    assert!(change(&mut state, &info, NetlistEditorCommand::Undo).is_err());
    let prepared = state.prepare_open(&info.session, info.revision).unwrap();
    assert!(change(&mut state, &info, NetlistEditorCommand::Undo).is_err());
    let info = state.finish_open(prepared, Ok(None)).unwrap().unwrap();
    let info = change(&mut state, &info, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(info.text, "original");
    assert!(!info.modified);
}

#[test]
fn netlist_undo_after_a_document_reset_cannot_restore_the_previous_source() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "original");
    let info = edit(&mut state, &info, "draft");
    let info = change(&mut state, &info, NetlistEditorCommand::New)
        .unwrap()
        .unwrap();
    let info = change(&mut state, &info, NetlistEditorCommand::DiscardQuestion)
        .unwrap()
        .unwrap();
    assert!(!info.can_undo);
    let info = change(&mut state, &info, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert!(info.text.is_empty());
    assert!(!info.modified);
    let info = edit(&mut state, &info, "next draft");
    let info = change(&mut state, &info, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert!(info.text.is_empty());
    assert!(!info.can_undo);
}

#[test]
fn netlist_undo_rpc_keeps_camel_case_availability_and_validates_optional_pre_edit_selections() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "AΩ😀Z");
    let action = serde_json::json!({
        "type": "change", "session": info.session, "revision": info.revision,
        "command": { "type": "text", "text": "AΩxZ", "selection": { "start": 3, "end": 7 } }
    });
    let info = state
        .handle(serde_json::from_value(action).unwrap(), None)
        .unwrap()
        .unwrap();
    let action = serde_json::json!({
        "type": "change", "session": info.session, "revision": info.revision, "command": { "type": "undo" }
    });
    let info = state
        .handle(serde_json::from_value(action).unwrap(), None)
        .unwrap()
        .unwrap();
    let value = serde_json::to_value(&info).unwrap();
    assert_eq!(value["text"], "AΩ😀Z");
    assert_eq!(value["canUndo"], false);
    assert_eq!(
        value["selection"],
        serde_json::json!({ "start": 3, "end": 7 })
    );
    assert_eq!(value["selectionMode"], "normal");
    for selection in [
        serde_json::json!({ "start": -1, "end": 0 }),
        serde_json::json!({ "start": 0, "end": 2, "unknown": true }),
    ] {
        assert!(
            serde_json::from_value::<NetlistEditorCommand>(serde_json::json!({
                "type": "text", "text": "invalid selection", "selection": selection
            }))
            .is_err()
        );
    }
    let legacy: NetlistEditorCommand =
        serde_json::from_value(serde_json::json!({ "type": "text", "text": "legacy" })).unwrap();
    let info = change(&mut state, &info, legacy).unwrap().unwrap();
    assert_eq!(info.text, "legacy");
    assert!(info.can_undo);
}
