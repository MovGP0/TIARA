use super::*;
use crate::netlist_editor::tests::{change, open};
use crate::netlist_editor::{NetlistEditorAction, PendingAction};

#[test]
fn netlist_help_uses_shared_context_and_preserves_every_document_field_in_read_only_or_editable_source()
 {
    for read_only in [true, false] {
        let mut state = NetlistEditorState::default();
        open(&mut state, "original");
        state.document.load("owned.cir".into(), "AΩ😀\r\n".into());
        state
            .document
            .editor
            .record_editor_text("draft Ω😀\r\n".into());
        state.document.editor.read_only = read_only;
        let info = state.set_help_available(true).unwrap();
        let before = state.document.clone();
        let mut contexts = Vec::new();
        let result = state
            .show_help(
                &info.session,
                info.revision,
                &NetlistEditorCommand::Help,
                |context| {
                    contexts.push(context);
                    Ok(())
                },
            )
            .unwrap()
            .unwrap();
        assert_eq!(contexts, [HELP_CONTEXT_ID]);
        assert_eq!(HELP_CONTEXT_ID, 0x1195);
        assert_eq!(state.document, before);
        assert_eq!(result.revision, info.revision + 1);
        assert_eq!(result.session, info.session);
        assert_eq!(result.generation, info.generation);
        assert_eq!(result.can_undo, !read_only);
        assert!(result.modified && result.help_available);
    }
}

#[test]
fn netlist_help_capability_updates_do_not_change_source_history_or_revision_and_missing_help_never_dispatches()
 {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "source");
    let before = state.document.clone();
    for available in [true, false] {
        let result = state.set_help_available(available).unwrap();
        assert_eq!(state.document, before);
        assert_eq!(result.revision, info.revision);
        assert_eq!(result.help_available, available);
    }
    let stamp = serde_json::to_value(state.info()).unwrap();
    assert!(
        state
            .show_help(
                &info.session,
                info.revision,
                &NetlistEditorCommand::Help,
                |_| panic!("No browser without help")
            )
            .is_err()
    );
    assert_eq!(serde_json::to_value(state.info()).unwrap(), stamp);
    assert_eq!(state.document, before);
}

#[test]
fn netlist_help_errors_keep_source_and_revision_and_can_retry_the_same_request() {
    for error in [
        "URL handler unavailable",
        "Browser not available",
        "Browser failed to start",
    ] {
        let mut state = NetlistEditorState::default();
        open(&mut state, "source Ω");
        let info = state.set_help_available(true).unwrap();
        let before = state.document.clone();
        let stamp = serde_json::to_value(state.info()).unwrap();
        assert_eq!(
            state
                .show_help(
                    &info.session,
                    info.revision,
                    &NetlistEditorCommand::Help,
                    |_| Err(error.into())
                )
                .unwrap_err(),
            error
        );
        assert_eq!(state.document, before);
        assert_eq!(serde_json::to_value(state.info()).unwrap(), stamp);
        let result = state
            .show_help(
                &info.session,
                info.revision,
                &NetlistEditorCommand::Help,
                |_| Ok(()),
            )
            .unwrap()
            .unwrap();
        assert_eq!(result.revision, info.revision + 1);
        assert_eq!(state.document, before);
    }
}

#[test]
fn netlist_help_stale_questions_open_and_other_operations_cannot_call_the_browser_provider() {
    for blocked in 0..9 {
        let mut state = NetlistEditorState::default();
        open(&mut state, "source");
        let mut info = state.set_help_available(true).unwrap();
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
            _ => state.pending_operation = Some(100),
        }
        let before = state.document.clone();
        let stamp = serde_json::to_value(state.info()).unwrap();
        assert!(
            state
                .show_help(
                    &info.session,
                    info.revision,
                    &NetlistEditorCommand::Help,
                    |_| panic!("Stale or pending requests cannot show Help")
                )
                .is_err()
        );
        assert_eq!(state.document, before);
        assert_eq!(serde_json::to_value(state.info()).unwrap(), stamp);
    }
}

#[test]
fn netlist_help_actual_json_command_dispatch_preserves_the_schematic_and_cannot_route_another_command()
 {
    let editor = crate::Editor::default();
    let sheet = serde_json::to_value(editor.snapshot()).unwrap();
    let mut state = NetlistEditorState::default();
    open(&mut state, "source");
    let info = state.set_help_available(true).unwrap();
    let command = serde_json::from_value(serde_json::json!({ "type": "help" })).unwrap();
    let result = state
        .show_help(&info.session, info.revision, &command, |context| {
            assert_eq!(context, HELP_CONTEXT_ID);
            Ok(())
        })
        .unwrap()
        .unwrap();
    assert!(
        state
            .show_help(
                &result.session,
                result.revision,
                &NetlistEditorCommand::Undo,
                |_| panic!("Wrong command must not open help")
            )
            .is_err()
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), sheet);
    assert!(!result.modified && !result.can_undo);
}

#[test]
fn netlist_help_closed_and_plain_service_bypass_requests_do_not_open_help_or_change_state() {
    let mut state = NetlistEditorState::default();
    open(&mut state, "source");
    let info = state.set_help_available(true).unwrap();
    let before = state.document.clone();
    assert!(change(&mut state, &info, NetlistEditorCommand::Help).is_err());
    assert_eq!(state.document, before);
    assert!(
        change(&mut state, &info, NetlistEditorCommand::RequestClose)
            .unwrap()
            .is_none()
    );
    assert!(
        state
            .show_help(
                &info.session,
                info.revision,
                &NetlistEditorCommand::Help,
                |_| panic!("Closed editor cannot show Help")
            )
            .is_err()
    );
    assert!(state.info().is_none());
    assert!(
        state
            .handle(
                NetlistEditorAction::ClipboardStatus {
                    session: info.session,
                    revision: info.revision
                },
                None
            )
            .is_err()
    );
}
