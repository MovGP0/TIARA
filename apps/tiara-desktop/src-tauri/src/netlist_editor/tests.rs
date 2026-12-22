use super::*;

pub(super) fn open(state: &mut NetlistEditorState, source: &str) -> NetlistEditorInfo {
    state
        .handle(NetlistEditorAction::Open, Some(source))
        .unwrap()
        .unwrap()
}

pub(super) fn change(
    state: &mut NetlistEditorState,
    info: &NetlistEditorInfo,
    command: NetlistEditorCommand,
) -> Result<Option<NetlistEditorInfo>, String> {
    state.handle(
        NetlistEditorAction::Change {
            session: info.session.clone(),
            revision: info.revision,
            command,
        },
        None,
    )
}

#[test]
fn netlist_window_opens_on_the_real_circuit_without_changing_the_sheet() {
    let editor = crate::Editor::default();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let source = editor.netlist();
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, &source);
    assert_eq!(info.text, source);
    assert_eq!(info.file_name, "noname.cir");
    assert!(!info.modified);
    let info = change(
        &mut state,
        &info,
        NetlistEditorCommand::Text {
            selection: None,
            text: "typed Ω\n.END\n".into(),
        },
    )
    .unwrap()
    .unwrap();
    assert!(info.modified);
    assert_eq!(info.text, "typed Ω\n.END\n");
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
}

#[test]
fn netlist_window_reopening_keeps_dirty_source_and_refreshes_clean_source() {
    let mut state = NetlistEditorState::default();
    let first = open(&mut state, "first circuit");
    let clean = open(&mut state, "second circuit");
    assert_ne!(first.session, clean.session);
    assert_eq!(clean.text, "second circuit");
    let edited = change(
        &mut state,
        &clean,
        NetlistEditorCommand::Text {
            selection: None,
            text: "unsaved draft".into(),
        },
    )
    .unwrap()
    .unwrap();
    let before = state.document.clone();
    let reopened = open(&mut state, "third circuit");
    assert_ne!(edited.session, reopened.session);
    assert_eq!(reopened.text, "unsaved draft");
    assert_eq!(state.document, before);
}

#[test]
fn netlist_window_stale_sessions_and_revisions_cannot_overwrite_a_draft() {
    let mut state = NetlistEditorState::default();
    let first = open(&mut state, "source");
    let current = change(
        &mut state,
        &first,
        NetlistEditorCommand::Text {
            selection: None,
            text: "current draft".into(),
        },
    )
    .unwrap()
    .unwrap();
    assert!(
        change(
            &mut state,
            &first,
            NetlistEditorCommand::Text {
                selection: None,
                text: "late draft".into()
            }
        )
        .is_err()
    );
    let next = open(&mut state, "different circuit");
    assert!(
        change(
            &mut state,
            &current,
            NetlistEditorCommand::Text {
                selection: None,
                text: "old owner".into()
            }
        )
        .is_err()
    );
    assert_eq!(state.info().unwrap().text, "current draft");
    assert_eq!(state.info().unwrap().revision, next.revision);
    assert!(change(&mut state, &next, NetlistEditorCommand::DiscardQuestion).is_err());
    assert_eq!(state.info().unwrap().text, "current draft");
}

#[test]
fn netlist_window_dirty_close_requires_a_choice_and_cancel_keeps_edits() {
    let mut state = NetlistEditorState::default();
    let initial = open(&mut state, "source");
    let edited = change(
        &mut state,
        &initial,
        NetlistEditorCommand::Text {
            selection: None,
            text: "unsaved".into(),
        },
    )
    .unwrap()
    .unwrap();
    let question = change(&mut state, &edited, NetlistEditorCommand::RequestClose)
        .unwrap()
        .unwrap();
    assert!(question.pending_action.is_some());
    assert!(
        change(
            &mut state,
            &question,
            NetlistEditorCommand::Text {
                selection: None,
                text: "blocked".into()
            }
        )
        .is_err()
    );
    let kept = change(&mut state, &question, NetlistEditorCommand::CancelQuestion)
        .unwrap()
        .unwrap();
    assert_eq!(kept.text, "unsaved");
    assert!(kept.pending_action.is_none());
    let question = change(&mut state, &kept, NetlistEditorCommand::RequestClose)
        .unwrap()
        .unwrap();
    assert!(
        change(&mut state, &question, NetlistEditorCommand::DiscardQuestion)
            .unwrap()
            .is_none()
    );
    assert!(change(&mut state, &question, NetlistEditorCommand::CancelQuestion).is_err());
    assert_eq!(open(&mut state, "new circuit").text, "new circuit");
}

#[test]
fn netlist_window_clean_close_needs_no_discard_and_open_needs_a_source() {
    let mut state = NetlistEditorState::default();
    assert!(state.handle(NetlistEditorAction::Open, None).is_err());
    assert!(state.info().is_none());
    let initial = open(&mut state, "source");
    assert!(
        change(&mut state, &initial, NetlistEditorCommand::RequestClose)
            .unwrap()
            .is_none()
    );
    assert!(state.info().is_none());
}

#[test]
fn netlist_window_exit_guard_also_includes_clean_editors_with_possible_queued_input() {
    let mut state = NetlistEditorState::default();
    assert!(state.exit_info().is_none());
    let info = open(&mut state, "source");
    assert!(!info.modified);
    assert_eq!(state.exit_info().unwrap().session, info.session);
    change(&mut state, &info, NetlistEditorCommand::RequestClose).unwrap();
    assert!(state.exit_info().is_none());
}
