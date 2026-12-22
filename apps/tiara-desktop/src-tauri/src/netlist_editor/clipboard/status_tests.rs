use super::*;
use crate::netlist_editor::NetlistEditorAction;
use crate::netlist_editor::tests::{change, open};

#[test]
fn netlist_clipboard_status_refreshes_availability_without_document_revision_or_history_changes() {
    for read_only in [false, true] {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "source");
        state.document.editor.read_only = read_only;
        let before = state.document.clone();
        for available in [false, true, false] {
            let result = state
                .clipboard_status(&info.session, info.revision, || available)
                .unwrap()
                .unwrap();
            assert_eq!(result.paste_available, Some(available));
            assert_eq!(result.revision, info.revision);
            assert_eq!(state.document, before);
        }
    }
}

#[test]
fn netlist_clipboard_status_refuses_stale_owner_pending_operations_and_unsaved_questions_before_query()
 {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "source");
    assert!(
        state
            .clipboard_status("obsolete", info.revision, || panic!(
                "Wrong owner must not query"
            ))
            .is_err()
    );
    assert!(
        state
            .clipboard_status(&info.session, info.revision + 1, || panic!(
                "Wrong revision must not query"
            ))
            .is_err()
    );
    let prepared = state.prepare_save_as(&info.session, info.revision).unwrap();
    assert!(
        state
            .clipboard_status(&info.session, info.revision, || panic!(
                "Pending save must not query"
            ))
            .is_err()
    );
    let info = state
        .finish_save(prepared, None, |_| panic!("Cancel must not write"))
        .unwrap()
        .unwrap();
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
    let info = change(&mut state, &info, NetlistEditorCommand::New)
        .unwrap()
        .unwrap();
    assert!(
        state
            .clipboard_status(&info.session, info.revision, || panic!(
                "Question must freeze status"
            ))
            .is_err()
    );
    let info = change(&mut state, &info, NetlistEditorCommand::DiscardQuestion)
        .unwrap()
        .unwrap();
    let info = change(&mut state, &info, NetlistEditorCommand::OpenFile)
        .unwrap()
        .unwrap();
    assert!(
        state
            .clipboard_status(&info.session, info.revision, || panic!(
                "Open continuation must freeze status"
            ))
            .is_err()
    );
}

#[test]
fn netlist_clipboard_status_action_is_typed_and_successful_copy_offers_text_until_unavailable_paste()
 {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "source");
    let request: NetlistEditorAction = serde_json::from_value(serde_json::json!({
        "type": "clipboardStatus", "session": info.session, "revision": info.revision
    }))
    .unwrap();
    let NetlistEditorAction::ClipboardStatus { session, revision } = request else {
        panic!("Expected status request");
    };
    let info = state
        .clipboard_status(&session, revision, || false)
        .unwrap()
        .unwrap();
    assert_eq!(
        serde_json::to_value(&info).unwrap()["pasteAvailable"],
        false
    );
    let request = NetlistSelectionSource {
        text: info.text.clone(),
        generation: info.generation,
        selection: NetlistSelection { start: 0, end: 2 },
    };
    let prepared = state
        .prepare_clipboard_write(&info.session, info.revision, request, ClipboardWrite::Copy)
        .unwrap()
        .unwrap();
    let info = state
        .finish_clipboard_write(prepared, |_| Ok(()))
        .unwrap()
        .unwrap();
    assert_eq!(info.paste_available, Some(true));
    let request = NetlistSelectionSource {
        text: info.text.clone(),
        generation: info.generation,
        selection: NetlistSelection { start: 0, end: 0 },
    };
    let prepared = state
        .prepare_paste(&info.session, info.revision, request)
        .unwrap();
    let info = state.finish_paste(prepared, || Ok(None)).unwrap().unwrap();
    assert_eq!(info.paste_available, Some(false));
}
