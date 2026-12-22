use super::*;
use crate::netlist_editor::tests::{change, open};
use crate::netlist_editor::{NetlistEditorAction, PendingAction};

#[test]
fn warning_visibility_toggles_without_changing_any_document_field_or_the_schematic() {
    let schematic = crate::Editor::default();
    let sheet = serde_json::to_value(schematic.snapshot()).unwrap();
    for read_only in [false, true] {
        let mut state = NetlistEditorState::default();
        open(&mut state, &schematic.netlist());
        state.document.load("owned.cir".into(), "original".into());
        state.document.editor.record_editor_text("AΩ😀\r\nZ".into());
        state
            .document
            .editor
            .set_selection(1..7, super::super::SelectionMode::Column);
        state.document.editor.read_only = read_only;
        let before = state.document.clone();
        let mut stored = Vec::new();
        for visible in [false, true, false] {
            let info = state.info().unwrap();
            let reply = state
                .toggle_warnings(
                    &info.session,
                    info.revision,
                    &NetlistEditorCommand::ToggleWarnings,
                    |value| stored.push(value),
                )
                .unwrap()
                .unwrap();
            assert_eq!(reply.warnings_visible, visible);
            assert_eq!(reply.revision, info.revision + 1);
            assert_eq!(reply.session, info.session);
            assert_eq!(state.document, before);
        }
        assert_eq!(stored, [false, true, false]);
    }
    assert_eq!(serde_json::to_value(schematic.snapshot()).unwrap(), sheet);
}

#[test]
fn restored_warning_visibility_survives_new_open_and_close_without_history_changes() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "source");
    assert!(info.warnings_visible);
    let before = state.document.clone();
    state.restore_warnings(false);
    assert_eq!(state.document, before);
    assert_eq!(state.info().unwrap().revision, info.revision);
    let info = change(&mut state, &info, NetlistEditorCommand::New)
        .unwrap()
        .unwrap();
    assert!(!info.warnings_visible);
    let info = state
        .handle(NetlistEditorAction::Open, Some("new source"))
        .unwrap()
        .unwrap();
    assert!(!info.warnings_visible);
    assert!(
        change(&mut state, &info, NetlistEditorCommand::RequestClose)
            .unwrap()
            .is_none()
    );
    assert!(!open(&mut state, "another source").warnings_visible);
}

#[test]
fn stale_pending_or_closed_requests_cannot_toggle_or_store_warning_visibility() {
    for blocked in 0..10 {
        let mut state = NetlistEditorState::default();
        let mut info = open(&mut state, "source");
        match blocked {
            0 => info.session = "obsolete".into(),
            1 => info.revision += 1,
            2 => state.pending_action = Some(PendingAction::Close),
            3 => state.pending_action = Some(PendingAction::New),
            4 => state.pending_action = Some(PendingAction::Open),
            5 => state.open_ready = true,
            6 => {
                state.prepare_save_as(&info.session, info.revision).unwrap();
            }
            7 => {
                change(&mut state, &info, NetlistEditorCommand::BeginOptions).unwrap();
            }
            8 => state.pending_operation = Some(100),
            _ => {
                change(&mut state, &info, NetlistEditorCommand::RequestClose).unwrap();
            }
        }
        let document = state.document.clone();
        let stamp = serde_json::to_value(state.info()).unwrap();
        assert!(
            state
                .toggle_warnings(
                    &info.session,
                    info.revision,
                    &NetlistEditorCommand::ToggleWarnings,
                    |_| panic!("An unowned request cannot write preferences")
                )
                .is_err()
        );
        assert_eq!(state.document, document);
        assert_eq!(serde_json::to_value(state.info()).unwrap(), stamp);
    }
}

#[test]
fn warning_command_dispatch_requires_the_host_and_never_substitutes_another_opcode() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "source");
    let action: NetlistEditorAction = serde_json::from_value(serde_json::json!({
        "type": "change", "session": info.session, "revision": info.revision, "command": { "type": "toggleWarnings" }
    })).unwrap();
    let document = state.document.clone();
    assert!(change(&mut state, &info, NetlistEditorCommand::ToggleWarnings).is_err());
    assert!(
        state
            .toggle_warnings(
                &info.session,
                info.revision,
                &NetlistEditorCommand::Help,
                |_| panic!("Wrong opcode cannot write preferences")
            )
            .is_err()
    );
    let NetlistEditorAction::Change {
        session,
        revision,
        command,
    } = action
    else {
        panic!("Change action expected");
    };
    let reply = state
        .toggle_warnings(&session, revision, &command, |visible| assert!(!visible))
        .unwrap()
        .unwrap();
    assert!(!reply.warnings_visible);
    assert_eq!(state.document, document);
}
