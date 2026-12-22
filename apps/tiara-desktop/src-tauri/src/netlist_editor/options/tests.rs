use super::*;
use crate::netlist_editor::tests::{change, open};
use crate::netlist_editor::{NetlistEditorAction, NetlistEditorCommand, PendingAction};

fn finish(info: &NetlistEditorInfo) -> NetlistEditorAction {
    NetlistEditorAction::FinishOptions {
        session: info.session.clone(),
        revision: info.revision,
        request: info.options_request.clone().unwrap(),
    }
}

#[test]
fn netlist_options_reservation_and_completion_preserve_all_document_fields_including_read_only_history()
 {
    for read_only in [false, true] {
        let mut state = NetlistEditorState::default();
        open(&mut state, "original");
        state
            .document
            .editor
            .record_editor_text("draft Ω\r\n".into());
        state.document.editor.read_only = read_only;
        let info = state.info().unwrap();
        let before = state.document.clone();
        let reserved = change(&mut state, &info, NetlistEditorCommand::BeginOptions)
            .unwrap()
            .unwrap();
        assert_eq!(state.document, before);
        assert!(reserved.options_request.is_some());
        assert_eq!(reserved.revision, info.revision + 1);
        let released = state.handle(finish(&reserved), None).unwrap().unwrap();
        assert_eq!(state.document, before);
        assert_eq!(released.options_request, None);
        assert_eq!(released.revision, reserved.revision + 1);
        assert_eq!(released.session, info.session);
        assert_eq!(released.generation, info.generation);
        assert_eq!(released.can_undo, !read_only);
        assert!(released.modified);
        assert!(state.pending_operation.is_none());
    }
}

#[test]
fn netlist_options_blocks_edits_file_commands_reopen_clipboard_and_exit_until_exact_completion() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "source");
    let reserved = change(&mut state, &info, NetlistEditorCommand::BeginOptions)
        .unwrap()
        .unwrap();
    let before = state.document.clone();
    for command in [
        NetlistEditorCommand::New,
        NetlistEditorCommand::OpenFile,
        NetlistEditorCommand::RequestClose,
        NetlistEditorCommand::Undo,
        NetlistEditorCommand::BeginOptions,
        NetlistEditorCommand::Text {
            text: "forbidden".into(),
            selection: None,
        },
    ] {
        assert!(change(&mut state, &reserved, command).is_err());
    }
    assert!(
        state
            .handle(NetlistEditorAction::Open, Some("replacement"))
            .is_err()
    );
    assert!(
        state
            .prepare_save_as(&reserved.session, reserved.revision)
            .is_err()
    );
    assert!(
        state
            .clipboard_status(&reserved.session, reserved.revision, || panic!(
                "No native access"
            ))
            .is_err()
    );
    assert_eq!(state.document, before);
    assert_eq!(
        state.exit_info().unwrap().options_request,
        reserved.options_request
    );
    state.handle(finish(&reserved), None).unwrap();
}

#[test]
fn netlist_options_stale_owner_revision_or_request_cannot_release_the_current_reservation() {
    for obsolete in 0..4 {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "source");
        let reserved = change(&mut state, &info, NetlistEditorCommand::BeginOptions)
            .unwrap()
            .unwrap();
        let mut request = reserved.clone();
        match obsolete {
            0 => request.session = "obsolete".into(),
            1 => request.revision += 1,
            2 => request.options_request = Some("other".into()),
            _ => state.pending_operation = Some(u64::MAX),
        }
        let before = state.document.clone();
        let stamp = serde_json::to_value(state.info()).unwrap();
        assert!(state.handle(finish(&request), None).is_err());
        assert_eq!(state.document, before);
        assert_eq!(serde_json::to_value(state.info()).unwrap(), stamp);
    }
}

#[test]
fn netlist_options_cannot_start_while_questions_file_operations_or_an_obsolete_revision_are_pending()
 {
    for blocked in 0..7 {
        let mut state = NetlistEditorState::default();
        let mut info = open(&mut state, "source");
        match blocked {
            0 => info.session = "obsolete".into(),
            1 => info.revision += 1,
            2 => state.pending_action = Some(PendingAction::Close),
            3 => state.pending_action = Some(PendingAction::New),
            4 => state.pending_action = Some(PendingAction::Open),
            5 => state.open_ready = true,
            _ => {
                state.prepare_save_as(&info.session, info.revision).unwrap();
            }
        }
        let before = state.document.clone();
        assert!(change(&mut state, &info, NetlistEditorCommand::BeginOptions).is_err());
        assert_eq!(state.document, before);
        assert!(state.modal_operation.is_none());
    }
}

#[test]
fn netlist_options_actual_json_completion_is_one_shot_and_cannot_release_an_unrelated_file_operation()
 {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "source");
    let reserved = change(&mut state, &info, NetlistEditorCommand::BeginOptions)
        .unwrap()
        .unwrap();
    let action = serde_json::json!({ "type": "finishOptions", "session": reserved.session, "revision": reserved.revision, "request": reserved.options_request });
    let released = state
        .handle(serde_json::from_value(action.clone()).unwrap(), None)
        .unwrap()
        .unwrap();
    assert!(
        state
            .handle(serde_json::from_value(action.clone()).unwrap(), None)
            .is_err()
    );
    state
        .prepare_save_as(&released.session, released.revision)
        .unwrap();
    assert!(
        state
            .handle(serde_json::from_value(action).unwrap(), None)
            .is_err()
    );
    assert!(state.pending_operation.is_some());
}
