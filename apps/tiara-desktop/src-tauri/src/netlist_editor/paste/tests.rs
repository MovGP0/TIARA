use super::*;
use crate::netlist_editor::tests::{change, open};
use crate::netlist_editor::{NetlistEditorAction, PendingAction};

fn source(info: &NetlistEditorInfo, start: usize, end: usize) -> NetlistSelectionSource {
    NetlistSelectionSource {
        text: info.text.clone(),
        generation: info.generation,
        selection: NetlistSelection { start, end },
    }
}

fn prepare(
    state: &mut NetlistEditorState,
    info: &NetlistEditorInfo,
    start: usize,
    end: usize,
) -> PreparedPaste {
    state
        .prepare_paste(&info.session, info.revision, source(info, start, end))
        .unwrap()
}

#[test]
fn netlist_paste_unicode_and_mixed_line_endings_replace_the_captured_range_with_one_undo_entry() {
    for mode in [SelectionMode::Normal, SelectionMode::Column] {
        let mut state = NetlistEditorState::default();
        open(&mut state, "generated");
        state.document.load("owned.cir".into(), "AΩ😀\r\nZ".into());
        state.document.editor.set_selection(0..1, mode);
        let info = state.info().unwrap();
        let before = state.document.clone();
        let prepared = prepare(&mut state, &info, 1, 9);
        assert_eq!(state.document, before);
        let result = state
            .finish_paste(prepared, || Ok(Some("μ\nV1\r\n".into())))
            .unwrap()
            .unwrap();
        assert_eq!(result.text, "Aμ\nV1\r\nZ");
        assert_eq!((result.selection.start, result.selection.end), (8, 8));
        assert_eq!(result.selection_mode, "normal");
        assert_eq!(result.paste_available, Some(true));
        assert_eq!(result.session, info.session);
        assert_eq!(result.generation, info.generation);
        assert_eq!(result.revision, info.revision + 1);
        assert!(result.modified && result.can_undo);
        assert_eq!(state.document.file_name, before.file_name);
        assert_eq!(state.document.recent_files, before.recent_files);
        assert_eq!(state.document.circuit_generation, before.circuit_generation);
        let restored = change(&mut state, &result, NetlistEditorCommand::Undo)
            .unwrap()
            .unwrap();
        assert_eq!(restored.text, info.text);
        assert!(!restored.modified);
        assert!(!restored.can_undo);
        assert_eq!((restored.selection.start, restored.selection.end), (1, 9));
        assert_eq!(state.document.editor.selection_mode, mode);
    }
}

#[test]
fn netlist_paste_inserts_into_an_empty_document_or_a_collapsed_unicode_caret() {
    for (original, caret, text, expected, end) in [
        ("", 0, "Ω\n", "Ω\n", 3),
        ("A😀Z", 5, "μ\r\n", "A😀μ\r\nZ", 9),
    ] {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, original);
        let prepared = prepare(&mut state, &info, caret, caret);
        let result = state
            .finish_paste(prepared, || Ok(Some(text.into())))
            .unwrap()
            .unwrap();
        assert_eq!(result.text, expected);
        assert_eq!((result.selection.start, result.selection.end), (end, end));
        let restored = change(&mut state, &result, NetlistEditorCommand::Undo)
            .unwrap()
            .unwrap();
        assert_eq!(restored.text, original);
        assert!(!restored.modified);
        assert_eq!(
            (restored.selection.start, restored.selection.end),
            (caret, caret)
        );
    }
}

#[test]
fn netlist_paste_preserves_main_unavailable_text_noop_and_present_empty_text_replacement() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "saved text");
    let before = state.document.clone();
    let prepared = prepare(&mut state, &info, 0, 5);
    let info = state.finish_paste(prepared, || Ok(None)).unwrap().unwrap();
    assert_eq!(state.document, before);
    assert_eq!(info.paste_available, Some(false));
    assert!(!info.can_undo);
    let prepared = prepare(&mut state, &info, 0, 5);
    let info = state
        .finish_paste(prepared, || Ok(Some(String::new())))
        .unwrap()
        .unwrap();
    assert_eq!(info.text, " text");
    assert_eq!(info.paste_available, Some(true));
    assert!(info.modified && info.can_undo);
    let info = change(&mut state, &info, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(info.text, "saved text");
    assert!(!info.modified);
    let prepared = prepare(&mut state, &info, 1, 1);
    let info = state
        .finish_paste(prepared, || Ok(Some(String::new())))
        .unwrap()
        .unwrap();
    assert_eq!(info.text, "saved text");
    assert!(!info.modified);
    assert!(info.can_undo);
}

#[test]
fn netlist_paste_read_failure_preserves_every_document_and_info_field_and_permits_retry() {
    for error in ["clipboard busy", "read failed", "read cancelled"] {
        let mut state = NetlistEditorState::default();
        open(&mut state, "generated");
        state.document.load("owned.cir".into(), "original".into());
        state
            .document
            .editor
            .record_editor_text("draft text".into());
        state
            .document
            .editor
            .set_selection(1..4, SelectionMode::Line);
        let info = state.info().unwrap();
        let before = state.document.clone();
        let snapshot = serde_json::to_value(&info).unwrap();
        let prepared = prepare(&mut state, &info, 0, 5);
        assert_eq!(
            state
                .finish_paste(prepared, || Err(error.into()))
                .unwrap_err(),
            error
        );
        assert_eq!(state.document, before);
        assert_eq!(serde_json::to_value(state.info()).unwrap(), snapshot);
        assert!(state.pending_operation.is_none());
        let prepared = prepare(&mut state, &info, 0, 5);
        let result = state
            .finish_paste(prepared, || Ok(Some("retry".into())))
            .unwrap()
            .unwrap();
        assert_eq!(result.text, "retry text");
    }
}

#[test]
fn netlist_paste_invalid_read_only_or_obsolete_selection_is_refused_before_a_read_is_reserved() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "AΩ😀Z");
    let before = state.document.clone();
    for (start, end) in [(2, 3), (3, 6), (8, 3), (0, 100)] {
        assert!(
            state
                .prepare_paste(&info.session, info.revision, source(&info, start, end))
                .is_err()
        );
        assert!(state.pending_operation.is_none());
    }
    for changed_text in [false, true] {
        let mut obsolete = source(&info, 0, 1);
        if changed_text {
            obsolete.text = "different source".into();
        } else {
            obsolete.generation += 1;
        }
        assert!(
            state
                .prepare_paste(&info.session, info.revision, obsolete)
                .is_err()
        );
    }
    assert!(
        state
            .prepare_paste("obsolete", info.revision, source(&info, 0, 1))
            .is_err()
    );
    assert!(
        state
            .prepare_paste(&info.session, info.revision + 1, source(&info, 0, 1))
            .is_err()
    );
    assert_eq!(state.document, before);
    state.document.editor.read_only = true;
    assert!(
        state
            .prepare_paste(&info.session, info.revision, source(&info, 0, 1))
            .is_err()
    );
    assert!(state.pending_operation.is_none());
}

#[test]
fn netlist_paste_stale_completion_does_not_read_clipboard_or_mutate_current_source() {
    for obsolete_field in 0..10 {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "selected source");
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
                state.document.editor.read_only = true;
            }
            7 => {
                state.document.editor.selection_mode = SelectionMode::Column;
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
                .finish_paste(prepared, || panic!("Stale Paste must not read clipboard"))
                .is_err()
        );
        assert_eq!(state.document, before);
        assert_eq!(state.pending_operation, pending);
        assert_eq!(serde_json::to_value(state.info()).unwrap(), snapshot);
    }
}

#[test]
fn netlist_paste_pending_read_excludes_other_source_file_clipboard_and_status_requests() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "selected source");
    let prepared = prepare(&mut state, &info, 0, 8);
    let before = state.document.clone();
    for command in [
        NetlistEditorCommand::Undo,
        NetlistEditorCommand::New,
        NetlistEditorCommand::RequestClose,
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
    assert!(
        state
            .prepare_paste(&info.session, info.revision, source(&info, 0, 1))
            .is_err()
    );
    assert!(
        state
            .prepare_clipboard_command(
                &info.session,
                info.revision,
                NetlistEditorCommand::Copy {
                    source: source(&info, 0, 1)
                }
            )
            .is_err()
    );
    assert!(
        state
            .clipboard_status(&info.session, info.revision, || panic!(
                "Pending operation must block status access"
            ))
            .is_err()
    );
    assert!(state.prepare_save(&info.session, info.revision).is_err());
    assert!(state.prepare_save_as(&info.session, info.revision).is_err());
    assert!(state.prepare_open(&info.session, info.revision).is_err());
    assert_eq!(state.exit_info().unwrap().text, info.text);
    state.finish_paste(prepared, || Ok(None)).unwrap();
    assert_eq!(state.document, before);
}

#[test]
fn netlist_paste_is_refused_while_questions_file_selection_or_open_continuations_are_pending() {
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
                .prepare_paste(&info.session, info.revision, source(&info, 0, 2))
                .is_err()
        );
    }
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "original");
    let selected = state.prepare_save_as(&info.session, info.revision).unwrap();
    assert!(
        state
            .prepare_paste(&info.session, info.revision, source(&info, 0, 1))
            .is_err()
    );
    let info = state
        .finish_save(selected, None, |_| panic!("Cancel must not write"))
        .unwrap()
        .unwrap();
    let info = change(&mut state, &info, NetlistEditorCommand::OpenFile)
        .unwrap()
        .unwrap();
    assert!(
        state
            .prepare_paste(&info.session, info.revision, source(&info, 0, 1))
            .is_err()
    );
}

#[test]
fn netlist_paste_rpc_uses_actual_dispatch_and_keeps_schematic_state_and_saved_checkpoint_separate()
{
    let editor = crate::Editor::default();
    let sheet = serde_json::to_value(editor.snapshot()).unwrap();
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, &editor.netlist());
    let command: NetlistEditorCommand = serde_json::from_value(serde_json::json!({
        "type": "paste", "source": { "text": info.text, "generation": info.generation, "selection": { "start": 0, "end": 0 } }
    })).unwrap();
    let prepared = state
        .prepare_paste_command(&info.session, info.revision, command)
        .unwrap();
    let result = state
        .finish_paste(prepared, || Ok(Some("* Ω\n".into())))
        .unwrap()
        .unwrap();
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), sheet);
    assert!(result.text.starts_with("* Ω\n"));
    let restored = change(&mut state, &result, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(restored.text, info.text);
    assert!(!restored.modified);
    assert!(
        state
            .prepare_paste_command(
                &restored.session,
                restored.revision,
                NetlistEditorCommand::Copy {
                    source: source(&restored, 0, 0)
                }
            )
            .is_err()
    );
}
