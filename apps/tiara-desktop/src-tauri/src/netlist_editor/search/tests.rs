use super::*;
use crate::netlist_editor::tests::{change, open};
use crate::netlist_editor::{
    NetlistEditorCommand, NetlistEditorInfo, NetlistSelection, PendingAction,
};
use tiara_core::netlist_viewer::SelectionMode;

fn find(
    info: &NetlistEditorInfo,
    start: usize,
    end: usize,
    options: NetlistFindOptions,
) -> NetlistEditorCommand {
    NetlistEditorCommand::Find {
        source: NetlistSelectionSource {
            text: info.text.clone(),
            generation: info.generation,
            selection: NetlistSelection { start, end },
        },
        options,
    }
}

fn query(text: &str) -> NetlistFindOptions {
    NetlistFindOptions {
        query: text.into(),
        ..NetlistFindOptions::default()
    }
}

#[test]
fn netlist_find_forward_backward_case_whole_word_and_no_wrap_use_the_shared_adapter() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "R1 r10 r1\r\nΩ😀 r1");
    let mut info = change(&mut state, &info, NetlistEditorCommand::OpenFind)
        .unwrap()
        .unwrap();
    let options = NetlistFindOptions {
        whole_word: true,
        ..query("r1")
    };
    for expected in [0..2, 7..9, 18..20] {
        info = change(
            &mut state,
            &info,
            find(
                &info,
                info.selection.start,
                info.selection.end,
                options.clone(),
            ),
        )
        .unwrap()
        .unwrap();
        assert_eq!(state.document.editor.selection, expected);
        assert_eq!(info.search.outcome, Some(FindOutcome::Found));
    }
    let before = state.document.clone();
    info = change(&mut state, &info, find(&info, 18, 20, options.clone()))
        .unwrap()
        .unwrap();
    assert_eq!(info.search.outcome, Some(FindOutcome::NotFound));
    assert_eq!(state.document, before);
    let backward = NetlistFindOptions {
        direction: FindDirection::Backward,
        case_sensitive: true,
        ..options
    };
    info = change(&mut state, &info, find(&info, 18, 20, backward.clone()))
        .unwrap()
        .unwrap();
    assert_eq!(state.document.editor.selection, 7..9);
    info = change(&mut state, &info, find(&info, 7, 9, backward))
        .unwrap()
        .unwrap();
    assert_eq!(info.search.outcome, Some(FindOutcome::NotFound));
    assert_eq!(state.document.editor.selection, 7..9);
    assert_eq!(info.search.options.direction, FindDirection::Backward);
}

#[test]
fn netlist_find_read_only_unicode_and_mixed_newlines_preserve_history_file_and_selection_mode() {
    for read_only in [false, true] {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "generated");
        state.document.load("owned.cir".into(), "AΩ😀\r\nZ".into());
        state
            .document
            .editor
            .record_editor_text("AΩ😀\r\nZ\r".into());
        state.document.editor.read_only = read_only;
        state
            .document
            .editor
            .set_selection(0..0, SelectionMode::Column);
        let info = change(&mut state, &info, NetlistEditorCommand::OpenFind)
            .unwrap()
            .unwrap();
        let mut expected = state.document.clone();
        expected.editor.selection = 1..9;
        let result = change(&mut state, &info, find(&info, 0, 0, query("Ω😀\r\n")))
            .unwrap()
            .unwrap();
        assert_eq!(state.document, expected);
        assert_eq!(result.selection_mode, "column");
        assert!(result.modified);
        assert_eq!(result.can_undo, !read_only);
        assert_eq!(result.generation, info.generation);
        assert_eq!(result.revision, info.revision + 1);
        if !read_only {
            let restored = change(&mut state, &result, NetlistEditorCommand::Undo)
                .unwrap()
                .unwrap();
            assert_eq!(restored.text, "AΩ😀\r\nZ");
            assert!(!restored.modified && !restored.can_undo);
        }
    }
}

#[test]
fn netlist_find_empty_or_missing_query_retains_the_captured_range_and_every_other_document_field() {
    for text in ["", "AΩ😀Z"] {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, text);
        let mut info = change(&mut state, &info, NetlistEditorCommand::OpenFind)
            .unwrap()
            .unwrap();
        for needle in ["", "absent"] {
            let before = state.document.clone();
            let end = text.len();
            info = change(&mut state, &info, find(&info, end, end, query(needle)))
                .unwrap()
                .unwrap();
            let mut expected = before;
            expected.editor.selection = end..end;
            assert_eq!(state.document, expected);
            assert_eq!(info.search.outcome, Some(FindOutcome::NotFound));
            assert_eq!(info.search.options.query, needle);
        }
    }
}

#[test]
fn netlist_find_stale_owner_revision_generation_or_source_cannot_change_search_or_document() {
    for stale in 0..4 {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "source Ω");
        let info = change(&mut state, &info, NetlistEditorCommand::OpenFind)
            .unwrap()
            .unwrap();
        let mut request = info.clone();
        match stale {
            0 => request.session = "obsolete".into(),
            1 => request.revision += 1,
            2 => request.generation += 1,
            _ => request.text = "different".into(),
        }
        let before = state.document.clone();
        let stamp = serde_json::to_value(state.info()).unwrap();
        assert!(change(&mut state, &request, find(&request, 0, 0, query("source"))).is_err());
        assert_eq!(state.document, before);
        assert_eq!(serde_json::to_value(state.info()).unwrap(), stamp);
    }
}

#[test]
fn netlist_find_invalid_ranges_closed_dialog_and_pending_operations_do_not_change_state() {
    for blocked in 0..10 {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "AΩ😀Z");
        let info = change(&mut state, &info, NetlistEditorCommand::OpenFind)
            .unwrap()
            .unwrap();
        let (start, end) = match blocked {
            0 => (2, 3),
            1 => (1, 5),
            2 => (8, 2),
            3 => (0, 99),
            4 => {
                state.search.open = false;
                (0, 0)
            }
            5 => {
                state.pending_action = Some(PendingAction::Close);
                (0, 0)
            }
            6 => {
                state.pending_action = Some(PendingAction::New);
                (0, 0)
            }
            7 => {
                state.pending_action = Some(PendingAction::Open);
                (0, 0)
            }
            8 => {
                state.open_ready = true;
                (0, 0)
            }
            _ => {
                state.prepare_save_as(&info.session, info.revision).unwrap();
                (0, 0)
            }
        };
        let before = state.document.clone();
        let stamp = serde_json::to_value(state.info()).unwrap();
        assert!(change(&mut state, &info, find(&info, start, end, query("A"))).is_err());
        assert_eq!(state.document, before);
        assert_eq!(serde_json::to_value(state.info()).unwrap(), stamp);
    }
}

#[test]
fn netlist_find_open_close_and_source_reset_keep_options_but_release_search_state() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "source");
    let info = change(&mut state, &info, NetlistEditorCommand::OpenFind)
        .unwrap()
        .unwrap();
    let info = change(&mut state, &info, find(&info, 0, 0, query("source")))
        .unwrap()
        .unwrap();
    let before = state.document.clone();
    let info = change(&mut state, &info, NetlistEditorCommand::CloseFind)
        .unwrap()
        .unwrap();
    assert_eq!(state.document, before);
    assert!(!info.search.open);
    assert_eq!(info.search.outcome, None);
    assert_eq!(info.search.options.query, "source");
    let info = change(&mut state, &info, NetlistEditorCommand::OpenFind)
        .unwrap()
        .unwrap();
    assert!(info.search.open);
    let info = change(&mut state, &info, NetlistEditorCommand::New)
        .unwrap()
        .unwrap();
    assert!(!info.search.open);
    assert_eq!(info.search.options.query, "source");
    assert!(info.generation > 1);
}

#[test]
fn netlist_find_successful_file_adoption_closes_search_but_cancelled_open_retains_it() {
    for selected in [false, true] {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "source");
        let info = change(&mut state, &info, NetlistEditorCommand::OpenFind)
            .unwrap()
            .unwrap();
        let info = change(&mut state, &info, NetlistEditorCommand::OpenFile)
            .unwrap()
            .unwrap();
        let prepared = state.prepare_open(&info.session, info.revision).unwrap();
        let result = state
            .finish_open(
                prepared,
                Ok(selected.then(|| ("read.cir".into(), "read Ω".into()))),
            )
            .unwrap()
            .unwrap();
        assert_eq!(result.search.open, !selected);
        assert_eq!(result.text, if selected { "read Ω" } else { "source" });
    }
}

#[test]
fn netlist_find_actual_json_dispatch_leaves_schematic_source_and_saved_state_unchanged() {
    let editor = crate::Editor::default();
    let sheet = serde_json::to_value(editor.snapshot()).unwrap();
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "R1 1 0 1k\r\n.END\r\n");
    let info = change(&mut state, &info, NetlistEditorCommand::OpenFind)
        .unwrap()
        .unwrap();
    let action = serde_json::from_value(serde_json::json!({
        "type": "change", "session": info.session, "revision": info.revision,
        "command": { "type": "find", "source": { "text": info.text, "generation": info.generation, "selection": { "start": 0, "end": 0 } },
        "options": { "query": ".END", "direction": "forward", "caseSensitive": true, "wholeWord": false } }
    })).unwrap();
    let result = state.handle(action, None).unwrap().unwrap();
    assert_eq!((result.selection.start, result.selection.end), (11, 15));
    assert!(!result.modified && !result.can_undo);
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), sheet);
}
