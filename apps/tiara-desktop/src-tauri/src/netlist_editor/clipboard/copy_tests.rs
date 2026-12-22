use super::tests::source;
use super::*;
use crate::netlist_editor::tests::{change, open};
use crate::netlist_editor::{NetlistEditorAction, NetlistEditorCommand, PendingAction};
use tiara_core::netlist_viewer::SelectionMode;

fn prepare(
    state: &mut NetlistEditorState,
    info: &NetlistEditorInfo,
    start: usize,
    end: usize,
) -> PreparedClipboardWrite {
    state
        .prepare_clipboard_write(
            &info.session,
            info.revision,
            source(info, start, end),
            ClipboardWrite::Copy,
        )
        .unwrap()
        .unwrap()
}

#[test]
fn netlist_copy_exact_unicode_crlf_clean_dirty_and_read_only_source_without_changing_any_document_field()
 {
    for read_only in [false, true] {
        for modified in [false, true] {
            let mut state = NetlistEditorState::default();
            open(&mut state, "generated");
            state.document.load("owned.cir".into(), "AΩ😀\r\nZ".into());
            if modified {
                state
                    .document
                    .editor
                    .record_editor_text("AΩ😀\r\nZ edited".into());
            }
            state
                .document
                .editor
                .set_selection(1..3, SelectionMode::Column);
            state.document.editor.read_only = read_only;
            let info = state.info().unwrap();
            let before = state.document.clone();
            let prepared = prepare(&mut state, &info, 1, 9);
            assert_eq!(state.document, before);
            let result = state
                .finish_clipboard_write(prepared, |payload| {
                    assert_eq!(payload.text, "Ω😀\r\n");
                    assert_eq!(payload.selection_mode, SelectionMode::Column);
                    Ok(())
                })
                .unwrap()
                .unwrap();
            assert_eq!(state.document, before);
            assert_eq!(result.session, info.session);
            assert_eq!(result.revision, info.revision + 1);
            assert_eq!(result.text, info.text);
            assert_eq!(result.modified, modified);
            assert_eq!(result.read_only, read_only);
            assert_eq!(result.can_undo, info.can_undo);
            assert_eq!((result.selection.start, result.selection.end), (1, 3));
            assert_eq!(result.selection_mode, "column");
            assert!(state.pending_operation.is_none());
        }
    }
}

#[test]
fn netlist_copy_clipboard_errors_preserve_every_document_and_info_field_and_allow_retry() {
    for error in [
        "clipboard unavailable",
        "clipboard failed",
        "clipboard cancelled",
    ] {
        let mut state = NetlistEditorState::default();
        open(&mut state, "generated");
        state.document.load("owned.cir".into(), "original".into());
        state
            .document
            .editor
            .record_editor_text("selected source".into());
        state
            .document
            .editor
            .set_selection(1..4, SelectionMode::Line);
        state.document.editor.read_only = true;
        let info = state.info().unwrap();
        let before = state.document.clone();
        let snapshot = serde_json::to_value(&info).unwrap();
        let prepared = prepare(&mut state, &info, 0, 8);
        assert_eq!(
            state
                .finish_clipboard_write(prepared, |_| Err(error.into()))
                .unwrap_err(),
            error
        );
        assert_eq!(state.document, before);
        assert_eq!(
            serde_json::to_value(state.info().unwrap()).unwrap(),
            snapshot
        );
        assert!(state.pending_operation.is_none());
        let prepared = prepare(&mut state, &info, 0, 8);
        let result = state
            .finish_clipboard_write(prepared, |payload| {
                assert_eq!(payload.text, "selected");
                Ok(())
            })
            .unwrap()
            .unwrap();
        assert_eq!(state.document, before);
        assert_eq!(result.revision, info.revision + 1);
    }
}

#[test]
fn netlist_copy_empty_invalid_obsolete_and_nul_ranges_do_not_reserve_or_access_clipboard() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "AΩ😀\r\nZ\0tail");
    let before = state.document.clone();
    for (start, end) in [(2, 3), (3, 6), (9, 3), (0, 100), (0, info.text.len())] {
        assert!(
            state
                .prepare_clipboard_write(
                    &info.session,
                    info.revision,
                    source(&info, start, end),
                    ClipboardWrite::Copy
                )
                .is_err()
        );
        assert!(state.pending_operation.is_none());
    }
    assert!(
        state
            .prepare_clipboard_write(
                &info.session,
                info.revision,
                source(&info, 3, 3),
                ClipboardWrite::Copy
            )
            .unwrap()
            .is_none()
    );
    for different_text in [false, true] {
        let mut obsolete = source(&info, 0, 1);
        if different_text {
            obsolete.text = "different source".into();
        } else {
            obsolete.generation += 1;
        }
        assert!(
            state
                .prepare_clipboard_write(
                    &info.session,
                    info.revision,
                    obsolete,
                    ClipboardWrite::Copy
                )
                .is_err()
        );
    }
    assert!(
        state
            .prepare_clipboard_write(
                "obsolete",
                info.revision,
                source(&info, 0, 1),
                ClipboardWrite::Copy
            )
            .is_err()
    );
    assert!(
        state
            .prepare_clipboard_write(
                &info.session,
                info.revision + 1,
                source(&info, 0, 1),
                ClipboardWrite::Copy
            )
            .is_err()
    );
    assert_eq!(state.document, before);
    let prepared = prepare(&mut state, &info, 1, 9);
    state
        .finish_clipboard_write(prepared, |payload| {
            assert_eq!(payload.text, "Ω😀\r\n");
            Ok(())
        })
        .unwrap();
    assert_eq!(state.document, before);
}

#[test]
fn netlist_copy_stale_completion_never_writes_clipboard_or_changes_the_current_document() {
    for read_only in [false, true] {
        for obsolete_field in 0..10 {
            let mut state = NetlistEditorState::default();
            let info = open(&mut state, "selected source");
            state.document.editor.read_only = read_only;
            let prepared = prepare(&mut state, &info, 0, 8);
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
                    state.document.editor.text = "later source".into();
                }
                5 => {
                    state.document.file_name = "other.cir".into();
                }
                6 => {
                    state.document.editor.read_only = !read_only;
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
            let snapshot = serde_json::to_value(state.info()).unwrap();
            assert!(
                state
                    .finish_clipboard_write(prepared, |_| panic!(
                        "Stale Copy must not access clipboard"
                    ))
                    .is_err()
            );
            assert_eq!(state.document, before);
            assert_eq!(state.pending_operation, pending);
            assert_eq!(serde_json::to_value(state.info()).unwrap(), snapshot);
        }
    }
}

#[test]
fn netlist_copy_pending_operation_excludes_other_edits_file_operations_and_clipboard_requests() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "selected source");
    let prepared = prepare(&mut state, &info, 0, 8);
    let before = state.document.clone();
    for command in [
        NetlistEditorCommand::Undo,
        NetlistEditorCommand::RequestClose,
        NetlistEditorCommand::New,
        NetlistEditorCommand::Text {
            text: "blocked".into(),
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
    for kind in [ClipboardWrite::Copy, ClipboardWrite::Cut] {
        assert!(
            state
                .prepare_clipboard_write(&info.session, info.revision, source(&info, 0, 8), kind)
                .is_err()
        );
    }
    assert!(state.prepare_save(&info.session, info.revision).is_err());
    assert!(state.prepare_save_as(&info.session, info.revision).is_err());
    assert!(state.prepare_open(&info.session, info.revision).is_err());
    assert_eq!(state.exit_info().unwrap().text, info.text);
    state.finish_clipboard_write(prepared, |_| Ok(())).unwrap();
    assert_eq!(state.document, before);
}

#[test]
fn netlist_copy_is_refused_while_questions_file_selection_or_open_continuations_are_pending() {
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
                .prepare_clipboard_write(
                    &info.session,
                    info.revision,
                    source(&info, 0, 2),
                    ClipboardWrite::Copy
                )
                .is_err()
        );
    }
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "original");
    let prepared = state.prepare_save_as(&info.session, info.revision).unwrap();
    assert!(
        state
            .prepare_clipboard_write(
                &info.session,
                info.revision,
                source(&info, 0, 2),
                ClipboardWrite::Copy
            )
            .is_err()
    );
    let info = state
        .finish_save(prepared, None, |_| panic!("Cancel must not write"))
        .unwrap()
        .unwrap();
    let info = change(&mut state, &info, NetlistEditorCommand::OpenFile)
        .unwrap()
        .unwrap();
    assert!(
        state
            .prepare_clipboard_write(
                &info.session,
                info.revision,
                source(&info, 0, 2),
                ClipboardWrite::Copy
            )
            .is_err()
    );
}

#[test]
fn netlist_copy_creates_no_undo_entry_and_a_subsequent_cut_can_be_undone_once() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "saved source");
    let info = change(
        &mut state,
        &info,
        NetlistEditorCommand::Text {
            text: "saved source edited".into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let before = state.document.clone();
    let prepared = prepare(&mut state, &info, 0, 5);
    let info = state
        .finish_clipboard_write(prepared, |_| Ok(()))
        .unwrap()
        .unwrap();
    assert_eq!(state.document, before);
    let prepared = state
        .prepare_clipboard_write(
            &info.session,
            info.revision,
            source(&info, 0, 5),
            ClipboardWrite::Cut,
        )
        .unwrap()
        .unwrap();
    let info = state
        .finish_clipboard_write(prepared, |_| Ok(()))
        .unwrap()
        .unwrap();
    assert_eq!(info.text, " source edited");
    let info = change(&mut state, &info, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(info.text, "saved source edited");
    let info = change(&mut state, &info, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(info.text, "saved source");
    assert!(!info.modified);
    assert!(!info.can_undo);
}

#[test]
fn netlist_copy_rpc_retains_source_snapshot_and_read_only_state_without_applying_cut() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "Ω😀");
    state.document.editor.read_only = true;
    let command: NetlistEditorCommand = serde_json::from_value(serde_json::json!({
        "type": "copy", "source": { "text": info.text, "generation": info.generation, "selection": { "start": 2, "end": 6 } }
    })).unwrap();
    let before = state.document.clone();
    let prepared = state
        .prepare_clipboard_command(&info.session, info.revision, command)
        .unwrap()
        .unwrap();
    let info = state
        .finish_clipboard_write(prepared, |payload| {
            assert_eq!(payload.text, "😀");
            Ok(())
        })
        .unwrap()
        .unwrap();
    assert_eq!(state.document, before);
    let value = serde_json::to_value(&info).unwrap();
    assert_eq!(value["readOnly"], true);
    assert_eq!(value["modified"], false);
    assert_eq!(value["text"], "Ω😀");
    assert_eq!(
        value["selection"],
        serde_json::json!({ "start": 0, "end": 0 })
    );
    assert!(
        state
            .prepare_clipboard_command(&info.session, state.revision, NetlistEditorCommand::Undo)
            .is_err()
    );
}
