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

fn again(info: &NetlistEditorInfo, start: usize, end: usize) -> NetlistEditorCommand {
    NetlistEditorCommand::SearchAgain {
        source: source(info, start, end),
    }
}

fn first_search(state: &mut NetlistEditorState, text: &str) -> NetlistEditorInfo {
    let info = open(state, text);
    let info = change(state, &info, NetlistEditorCommand::OpenFind)
        .unwrap()
        .unwrap();
    change(
        state,
        &info,
        NetlistEditorCommand::Find {
            source: source(&info, 0, 0),
            options: NetlistFindOptions {
                query: "r1".into(),
                whole_word: true,
                ..NetlistFindOptions::default()
            },
        },
    )
    .unwrap()
    .unwrap()
}

#[test]
fn netlist_again_is_disabled_initially_and_enabled_after_find_even_without_a_submitted_query() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "source Ω");
    assert!(!info.search.again_enabled);
    let before = state.document.clone();
    assert!(change(&mut state, &info, again(&info, 0, 0)).is_err());
    assert_eq!(state.document, before);
    let info = change(&mut state, &info, NetlistEditorCommand::OpenFind)
        .unwrap()
        .unwrap();
    assert!(info.search.again_enabled);
    let info = change(&mut state, &info, NetlistEditorCommand::CloseFind)
        .unwrap()
        .unwrap();
    let before = state.document.clone();
    let result = change(&mut state, &info, again(&info, 1, 3))
        .unwrap()
        .unwrap();
    assert_eq!(state.document, before);
    assert!(!result.search.open);
    assert!(result.search.again_enabled);
    assert_eq!(result.search.outcome, None);
    assert_eq!(result.revision, info.revision + 1);
}

#[test]
fn netlist_again_uses_confirmed_options_and_current_range_after_find_closes_without_wrapping() {
    let mut state = NetlistEditorState::default();
    let info = first_search(&mut state, "R1 r10 r1\r\nΩ😀 r1");
    let mut info = change(&mut state, &info, NetlistEditorCommand::CloseFind)
        .unwrap()
        .unwrap();
    let options = info.search.options.clone();
    for (start, end, expected) in [(0, 2, 7..9), (7, 9, 18..20)] {
        let mut expected_document = state.document.clone();
        expected_document.editor.selection = expected;
        info = change(&mut state, &info, again(&info, start, end))
            .unwrap()
            .unwrap();
        assert_eq!(state.document, expected_document);
        assert_eq!(info.search.options, options);
        assert_eq!(info.search.outcome, Some(FindOutcome::Found));
        assert!(!info.search.open);
    }
    let before = state.document.clone();
    let result = change(&mut state, &info, again(&info, 18, 20))
        .unwrap()
        .unwrap();
    assert_eq!(state.document, before);
    assert_eq!(result.search.outcome, Some(FindOutcome::NotFound));
}

#[test]
fn netlist_again_backward_read_only_search_preserves_history_checkpoint_and_selection_mode() {
    let mut state = NetlistEditorState::default();
    let info = first_search(&mut state, "r1 Ω r1");
    let info = change(
        &mut state,
        &info,
        NetlistEditorCommand::Text {
            text: "r1 Ω r1\r\n".into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    state.document.editor.read_only = true;
    state
        .document
        .editor
        .set_selection(0..0, SelectionMode::Column);
    let info = change(
        &mut state,
        &info,
        NetlistEditorCommand::Find {
            source: source(&info, info.text.len(), info.text.len()),
            options: NetlistFindOptions {
                query: "r1".into(),
                direction: FindDirection::Backward,
                case_sensitive: true,
                ..NetlistFindOptions::default()
            },
        },
    )
    .unwrap()
    .unwrap();
    let info = change(&mut state, &info, NetlistEditorCommand::CloseFind)
        .unwrap()
        .unwrap();
    let mut expected = state.document.clone();
    expected.editor.selection = 0..2;
    let result = change(&mut state, &info, again(&info, 6, 8))
        .unwrap()
        .unwrap();
    assert_eq!(state.document, expected);
    assert_eq!(result.selection_mode, "column");
    assert!(result.read_only && result.modified && !result.can_undo);
}

#[test]
fn netlist_again_options_survive_new_and_open_but_editor_close_resets_the_next_window() {
    let mut state = NetlistEditorState::default();
    let info = first_search(&mut state, "r1");
    let info = change(&mut state, &info, NetlistEditorCommand::New)
        .unwrap()
        .unwrap();
    assert!(info.search.again_enabled);
    let info = change(&mut state, &info, again(&info, 0, 0))
        .unwrap()
        .unwrap();
    assert_eq!(info.search.outcome, Some(FindOutcome::NotFound));
    let info = change(&mut state, &info, NetlistEditorCommand::OpenFile)
        .unwrap()
        .unwrap();
    let prepared = state.prepare_open(&info.session, info.revision).unwrap();
    let info = state
        .finish_open(prepared, Ok(Some(("read.cir".into(), "Ω r1".into()))))
        .unwrap()
        .unwrap();
    let info = change(&mut state, &info, again(&info, 0, 0))
        .unwrap()
        .unwrap();
    assert_eq!((info.selection.start, info.selection.end), (3, 5));
    assert_eq!(info.search.options.query, "r1");
    assert!(
        change(&mut state, &info, NetlistEditorCommand::RequestClose)
            .unwrap()
            .is_none()
    );
    let info = open(&mut state, "r1 again");
    assert!(!info.search.again_enabled);
    assert_eq!(state.last_find, None);
    assert_eq!(info.search.options, NetlistFindOptions::default());
}

#[test]
fn netlist_again_rejects_stale_invalid_and_pending_requests_without_changing_any_state() {
    for blocked in 0..13 {
        let mut state = NetlistEditorState::default();
        let info = first_search(&mut state, "r1 Ω😀 r1");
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
            4 => (4, 5),
            5 => (3, 7),
            6 => (0, 99),
            7 => (5, 2),
            8 => {
                state.pending_action = Some(PendingAction::Close);
                (0, 0)
            }
            9 => {
                state.pending_action = Some(PendingAction::New);
                (0, 0)
            }
            10 => {
                state.pending_action = Some(PendingAction::Open);
                (0, 0)
            }
            11 => {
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
        assert!(change(&mut state, &request, again(&request, start, end)).is_err());
        assert_eq!(state.document, before);
        assert_eq!(serde_json::to_value(state.info()).unwrap(), stamp);
    }
}

#[test]
fn netlist_again_actual_json_dispatch_isolates_schematic_and_retains_the_new_source_owner() {
    let editor = crate::Editor::default();
    let sheet = serde_json::to_value(editor.snapshot()).unwrap();
    let mut state = NetlistEditorState::default();
    let info = first_search(&mut state, "r1 r1");
    let action = serde_json::from_value(serde_json::json!({
        "type": "change", "session": info.session, "revision": info.revision,
        "command": { "type": "searchAgain", "source": { "text": info.text, "generation": info.generation, "selection": { "start": 0, "end": 2 } } }
    })).unwrap();
    let result = state.handle(action, None).unwrap().unwrap();
    assert_eq!((result.selection.start, result.selection.end), (3, 5));
    assert_eq!(result.generation, info.generation);
    assert_eq!(result.session, info.session);
    assert!(!result.modified && !result.can_undo);
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), sheet);
}
