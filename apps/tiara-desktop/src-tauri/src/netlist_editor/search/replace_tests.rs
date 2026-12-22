use super::*;
use crate::netlist_editor::tests::{change, open};
use crate::netlist_editor::{
    NetlistEditorCommand, NetlistEditorInfo, NetlistSelection, PendingAction,
};
use tiara_core::netlist_viewer::SelectionMode;

fn source(info: &NetlistEditorInfo, start: usize, end: usize) -> NetlistSelectionSource {
    NetlistSelectionSource {
        text: info.text.clone(),
        generation: info.generation,
        selection: NetlistSelection { start, end },
    }
}

fn options(query: &str, replacement: &str) -> NetlistReplaceOptions {
    NetlistReplaceOptions {
        query: query.into(),
        replacement: replacement.into(),
        ..NetlistReplaceOptions::default()
    }
}

fn replace(
    info: &NetlistEditorInfo,
    start: usize,
    end: usize,
    options: NetlistReplaceOptions,
    mode: NetlistReplaceMode,
) -> NetlistEditorCommand {
    NetlistEditorCommand::Replace {
        source: source(info, start, end),
        options,
        mode,
    }
}

#[test]
fn netlist_replace_one_uses_the_shared_forward_search_caret_and_one_undo_entry() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "AΩ😀\r\nAΩ😀\r\n");
    state.document.file_name = "owned.cir".into();
    state
        .document
        .editor
        .set_selection(0..0, SelectionMode::Column);
    let info = change(&mut state, &info, NetlistEditorCommand::OpenReplace)
        .unwrap()
        .unwrap();
    let before = state.document.clone();
    let result = change(
        &mut state,
        &info,
        replace(&info, 0, 0, options("Ω😀", "μ\n"), NetlistReplaceMode::One),
    )
    .unwrap()
    .unwrap();
    assert_eq!(result.text, "Aμ\n\r\nAΩ😀\r\n");
    assert_eq!(result.search.outcome, Some(FindOutcome::Replaced));
    assert_eq!(result.search.replacement_count, Some(1));
    assert_eq!((result.selection.start, result.selection.end), (4, 4));
    assert!(result.can_undo && result.modified);
    assert_eq!(state.document.file_name, before.file_name);
    assert_eq!(state.document.recent_files, before.recent_files);
    assert_eq!(result.generation, info.generation);
    let restored = change(&mut state, &result, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(restored.text, before.editor.text);
    assert_eq!((restored.selection.start, restored.selection.end), (1, 7));
    assert_eq!(restored.selection_mode, "column");
    assert!(!restored.modified && !restored.can_undo);
}

#[test]
fn netlist_replace_all_replaces_full_source_with_case_and_word_flags_as_one_group() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "R1 r10 r1\r\nΩ r1");
    let info = change(&mut state, &info, NetlistEditorCommand::OpenReplace)
        .unwrap()
        .unwrap();
    let settings = NetlistReplaceOptions {
        whole_word: true,
        ..options("r1", "μ😀")
    };
    let result = change(
        &mut state,
        &info,
        replace(&info, 7, 9, settings.clone(), NetlistReplaceMode::All),
    )
    .unwrap()
    .unwrap();
    assert_eq!(result.text, "μ😀 r10 μ😀\r\nΩ μ😀");
    assert_eq!(result.search.replacement_count, Some(3));
    assert_eq!(
        (result.selection.start, result.selection.end),
        (result.text.len(), result.text.len())
    );
    let restored = change(&mut state, &result, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(restored.text, info.text);
    assert_eq!((restored.selection.start, restored.selection.end), (7, 9));
    assert!(!restored.modified && !restored.can_undo);
    let sensitive = NetlistReplaceOptions {
        case_sensitive: true,
        ..settings
    };
    let result = change(
        &mut state,
        &restored,
        replace(&restored, 0, 0, sensitive, NetlistReplaceMode::All),
    )
    .unwrap()
    .unwrap();
    assert_eq!(result.text, "R1 r10 μ😀\r\nΩ μ😀");
    assert_eq!(result.search.replacement_count, Some(2));
}

#[test]
fn netlist_replace_empty_replacement_deletes_matches_and_misses_preserve_history_and_checkpoint() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "AZ");
    let info = change(
        &mut state,
        &info,
        NetlistEditorCommand::Text {
            text: "AΩZ".into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let mut info = change(&mut state, &info, NetlistEditorCommand::OpenReplace)
        .unwrap()
        .unwrap();
    info = change(
        &mut state,
        &info,
        replace(&info, 0, 0, options("Ω", ""), NetlistReplaceMode::One),
    )
    .unwrap()
    .unwrap();
    assert_eq!(info.text, "AZ");
    assert!(!info.modified && info.can_undo);
    for query in ["", "absent"] {
        let mut expected = state.document.clone();
        expected.editor.selection = 0..0;
        info = change(
            &mut state,
            &info,
            replace(
                &info,
                0,
                0,
                options(query, "replacement"),
                NetlistReplaceMode::All,
            ),
        )
        .unwrap()
        .unwrap();
        assert_eq!(state.document, expected);
        assert_eq!(info.search.outcome, Some(FindOutcome::NotFound));
        assert_eq!(info.search.replacement_count, None);
    }
    let restored = change(&mut state, &info, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(restored.text, "AΩZ");
    assert!(restored.modified);
}

#[test]
fn netlist_replace_find_next_works_read_only_and_replace_does_not_enable_again_by_itself() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "r1 r1");
    state.document.editor.read_only = true;
    let info = change(&mut state, &info, NetlistEditorCommand::OpenReplace)
        .unwrap()
        .unwrap();
    assert!(!info.search.open && info.search.replace_open && !info.search.again_enabled);
    let before = state.document.clone();
    assert!(
        change(
            &mut state,
            &info,
            replace(&info, 0, 0, options("r1", "x"), NetlistReplaceMode::All)
        )
        .is_err()
    );
    assert_eq!(state.document, before);
    let result = change(
        &mut state,
        &info,
        NetlistEditorCommand::FindReplacement {
            source: source(&info, 0, 0),
            options: options("r1", "x"),
        },
    )
    .unwrap()
    .unwrap();
    let mut expected = before;
    expected.editor.selection = 0..2;
    assert_eq!(state.document, expected);
    assert_eq!(result.search.replace_options.replacement, "x");
    assert!(!result.search.again_enabled);
    assert_eq!(result.search.outcome, Some(FindOutcome::Found));
}

#[test]
fn netlist_replace_retains_confirmed_options_for_again_and_distinct_mode_lifecycle() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "r1 r1 r1");
    let info = change(&mut state, &info, NetlistEditorCommand::OpenFind)
        .unwrap()
        .unwrap();
    let info = change(&mut state, &info, NetlistEditorCommand::OpenReplace)
        .unwrap()
        .unwrap();
    assert!(!info.search.open && info.search.replace_open && info.search.again_enabled);
    let info = change(
        &mut state,
        &info,
        replace(&info, 0, 0, options("r1", "x"), NetlistReplaceMode::One),
    )
    .unwrap()
    .unwrap();
    assert_eq!(info.text, "x r1 r1");
    let info = change(&mut state, &info, NetlistEditorCommand::CloseFind)
        .unwrap()
        .unwrap();
    assert!(!info.search.replace_open);
    assert_eq!(info.search.replacement_count, None);
    let info = change(
        &mut state,
        &info,
        NetlistEditorCommand::SearchAgain {
            source: source(&info, 1, 1),
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!((info.selection.start, info.selection.end), (2, 4));
    assert_eq!(info.text, "x r1 r1");
    let info = change(&mut state, &info, NetlistEditorCommand::OpenReplace)
        .unwrap()
        .unwrap();
    assert_eq!(info.search.replace_options.replacement, "x");
    let info = change(&mut state, &info, NetlistEditorCommand::OpenFind)
        .unwrap()
        .unwrap();
    assert!(info.search.open && !info.search.replace_open);
}

#[test]
fn netlist_replace_invalid_stale_or_pending_requests_cannot_change_any_document_or_search_state() {
    for blocked in 0..14 {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "AΩ😀Z");
        let info = change(&mut state, &info, NetlistEditorCommand::OpenReplace)
            .unwrap()
            .unwrap();
        let mut request = info.clone();
        let (start, end) = match blocked {
            0 => {
                request.session = "obsolete".into();
                (0, 0)
            }
            1 => {
                request.revision += 1;
                (0, 0)
            }
            2 => {
                request.generation += 1;
                (0, 0)
            }
            3 => {
                request.text = "different".into();
                (0, 0)
            }
            4 => (2, 3),
            5 => (1, 6),
            6 => (0, 99),
            7 => (7, 1),
            8 => {
                state.search.replace_open = false;
                (0, 0)
            }
            9 => {
                state.pending_action = Some(PendingAction::Close);
                (0, 0)
            }
            10 => {
                state.pending_action = Some(PendingAction::New);
                (0, 0)
            }
            11 => {
                state.pending_action = Some(PendingAction::Open);
                (0, 0)
            }
            12 => {
                state.open_ready = true;
                (0, 0)
            }
            _ => {
                state.pending_operation = Some(1);
                (0, 0)
            }
        };
        let before = state.document.clone();
        let stamp = serde_json::to_value(state.info()).unwrap();
        assert!(
            change(
                &mut state,
                &request,
                replace(
                    &request,
                    start,
                    end,
                    options("Ω", "x"),
                    NetlistReplaceMode::All
                )
            )
            .is_err()
        );
        assert_eq!(state.document, before);
        assert_eq!(serde_json::to_value(state.info()).unwrap(), stamp);
    }
}

#[test]
fn netlist_replace_actual_json_dispatch_leaves_schematic_and_file_identity_unchanged() {
    let editor = crate::Editor::default();
    let sheet = serde_json::to_value(editor.snapshot()).unwrap();
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "R1 1 0 1k\r\nR1\r\n");
    let info = change(&mut state, &info, NetlistEditorCommand::OpenReplace)
        .unwrap()
        .unwrap();
    let action = serde_json::from_value(serde_json::json!({
        "type": "change", "session": info.session, "revision": info.revision,
        "command": { "type": "replace", "source": { "text": info.text, "generation": info.generation, "selection": { "start": 0, "end": 0 } },
        "options": { "query": "R1", "replacement": "R2", "caseSensitive": true, "wholeWord": true }, "mode": "all" }
    })).unwrap();
    let result = state.handle(action, None).unwrap().unwrap();
    assert_eq!(result.text, "R2 1 0 1k\r\nR2\r\n");
    assert_eq!(result.search.replacement_count, Some(2));
    assert_eq!(result.file_name, info.file_name);
    assert_eq!(result.generation, info.generation);
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), sheet);
}

#[test]
fn netlist_replace_all_handles_empty_source_literal_nul_and_replacement_containing_the_query() {
    for (text, replacement, expected, count) in [
        ("", "y", "", None),
        ("x", "xx", "xx", Some(1)),
        ("x", "x", "x", Some(1)),
        ("x\0x", "\0", "\0\0\0", Some(2)),
    ] {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, text);
        let info = change(&mut state, &info, NetlistEditorCommand::OpenReplace)
            .unwrap()
            .unwrap();
        let result = change(
            &mut state,
            &info,
            replace(
                &info,
                0,
                0,
                options("x", replacement),
                NetlistReplaceMode::All,
            ),
        )
        .unwrap()
        .unwrap();
        assert_eq!(result.text, expected);
        assert_eq!(result.search.replacement_count, count);
        assert_eq!(result.can_undo, count.is_some());
        assert_eq!(result.modified, expected != text);
        if count.is_some() {
            let restored = change(&mut state, &result, NetlistEditorCommand::Undo)
                .unwrap()
                .unwrap();
            assert_eq!(restored.text, text);
            assert!(!restored.can_undo && !restored.modified);
        }
    }
}
