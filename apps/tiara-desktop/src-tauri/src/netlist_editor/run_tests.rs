use super::super::{
    NetlistEditorCommand as Command, NetlistEditorInfo, NetlistSelection, NetlistSelectionSource,
    tests::{change, open},
};
use super::*;
const SOURCE: &str = "Divider\nVref a 0 2\nR7 a 0 1k\n.END";
const DC: AnalysisCommand = AnalysisCommand::DcNodalVoltages;
fn prepare(state: &mut NetlistEditorState, info: &NetlistEditorInfo) -> Result<RunTicket, String> {
    state.prepare_run(
        &info.session,
        info.revision,
        DC,
        info.generation,
        info.text.clone(),
    )
}

#[test]
fn editor_requests_bind_exact_inputs_and_only_the_latest_can_publish_once() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, SOURCE);
    assert!(
        state
            .prepare_run("wrong", info.revision, DC, info.generation, SOURCE.into())
            .is_err()
    );
    assert!(
        state
            .prepare_run(
                &info.session,
                info.revision + 1,
                DC,
                info.generation,
                SOURCE.into()
            )
            .is_err()
    );
    assert!(
        state
            .prepare_run(
                &info.session,
                info.revision,
                DC,
                info.generation + 1,
                SOURCE.into()
            )
            .is_err()
    );
    assert!(
        state
            .prepare_run(
                &info.session,
                info.revision,
                DC,
                info.generation,
                "stale".into()
            )
            .is_err()
    );
    let first = prepare(&mut state, &info).unwrap();
    let second = prepare(&mut state, &info).unwrap();
    assert!(state.accept_run(&first).is_err());
    change(
        &mut state,
        &info,
        Command::SelectAll {
            text: SOURCE.into(),
            generation: info.generation,
        },
    )
    .unwrap();
    state.accept_run(&second).unwrap();
    assert!(state.accept_run(&second).is_err());
    assert_eq!(state.document.editor.selection, 0..SOURCE.len());
}

#[test]
fn replaced_session_rejects_pending_run_even_when_modified_text_is_adopted_unchanged() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "Generated\n.end");
    let draft = change(
        &mut state,
        &info,
        Command::Text {
            text: SOURCE.into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let ticket = prepare(&mut state, &draft).unwrap();
    let other = open(&mut state, "Different\n.end");
    assert_ne!(other.session, draft.session);
    assert_eq!(other.text, draft.text);
    assert_eq!(other.generation, draft.generation);
    assert!(state.accept_run(&ticket).is_err());
    assert_eq!(state.info().unwrap().revision, other.revision);
}

#[test]
fn modal_file_and_question_transitions_prevent_publication() {
    for command in [
        Command::New,
        Command::BeginOptions,
        Command::OpenFile,
        Command::RequestClose,
    ] {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, SOURCE);
        let ticket = prepare(&mut state, &info).unwrap();
        change(&mut state, &info, command).unwrap();
        assert!(state.accept_run(&ticket).is_err());
    }
    let mut state = NetlistEditorState::default();
    open(&mut state, SOURCE);
    state.document.editor.record_editor_text("Changed".into());
    let info = state.info().unwrap();
    let ticket = prepare(&mut state, &info).unwrap();
    let pending = change(&mut state, &info, Command::RequestClose)
        .unwrap()
        .unwrap();
    assert!(state.accept_run(&ticket).is_err());
    assert!(prepare(&mut state, &pending).is_err());
}

#[test]
fn clipboard_and_delete_followed_by_undo_cannot_publish_the_old_run() {
    for action in ["cut", "paste", "delete"] {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, SOURCE);
        let ticket = prepare(&mut state, &info).unwrap();
        let source = NetlistSelectionSource {
            text: SOURCE.into(),
            generation: info.generation,
            selection: NetlistSelection { start: 0, end: 3 },
        };
        match action {
            "cut" => {
                let prepared = state
                    .prepare_clipboard_command(
                        &info.session,
                        info.revision,
                        Command::Cut { source },
                    )
                    .unwrap()
                    .unwrap();
                state.finish_clipboard_write(prepared, |_| Ok(())).unwrap();
            }
            "paste" => {
                let prepared = state
                    .prepare_paste(&info.session, info.revision, source)
                    .unwrap();
                state
                    .finish_paste(prepared, || Ok(Some("New".into())))
                    .unwrap();
            }
            _ => {
                change(&mut state, &info, Command::Delete { source }).unwrap();
            }
        }
        let updated = state.info().unwrap();
        let restored = change(&mut state, &updated, Command::Undo)
            .unwrap()
            .unwrap();
        assert_eq!(restored.text, SOURCE);
        assert!(state.accept_run(&ticket).is_err());
    }
}

fn dispatch(state: &mut NetlistEditorState, info: &NetlistEditorInfo) -> CompletedRun {
    let command = serde_json::from_value(
        serde_json::json!({"type":"dcNodalVoltages","text":info.text,"generation":info.generation}),
    )
    .unwrap();
    state
        .prepare_dc_command(&info.session, info.revision, command)
        .unwrap()
        .solve()
}

#[test]
fn dc_command_returns_only_the_edited_node_voltages_and_keeps_the_dirty_draft() {
    let mut state = NetlistEditorState::default();
    let original = open(&mut state, "Generated\nV1 x 0 42\n.end");
    let draft = change(
        &mut state,
        &original,
        Command::Text {
            text: "Edited\nVref In 0 -12m\nR1 IN 007 1k\nR2 007 0 3k\n.END".into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let before = state.document.clone();
    let done = dispatch(&mut state, &draft);
    let response = state.finish_run(done).unwrap().unwrap();
    assert_eq!(response.session, draft.session);
    assert_eq!(response.generation, draft.generation);
    assert_eq!(response.revision, draft.revision + 1);
    assert_eq!(before, state.document);
    assert!(response.modified && response.can_undo);
    let json = serde_json::to_value(response).unwrap();
    let rows = json["compilation"]["voltages"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    let row = rows.iter().find(|r| r["node"] == "007").unwrap();
    assert!((row["volts"].as_f64().unwrap() + 12e-3 * 3. / 4.).abs() < 1e-14);
    assert!(state.info().unwrap().compilation.is_none());
}

#[test]
fn dc_command_applies_the_edited_series_resistance_to_a_named_diode() {
    let mut state = NetlistEditorState::default();
    let source = "Diode bias\nI1 0 Test 1m\nD1 test 0 local\n.model Local D(IS=2p RS=3)\n.end";
    let info = open(&mut state, source);
    let read = |state: &mut NetlistEditorState, info: &NetlistEditorInfo| {
        let done = dispatch(state, info);
        let reply = state.finish_run(done).unwrap().unwrap();
        let data = serde_json::to_value(&reply).unwrap();
        let rows = data["compilation"]["voltages"].as_array().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["node"], "Test");
        (reply, rows[0]["volts"].as_f64().unwrap())
    };
    let (first, before) = read(&mut state, &info);
    let draft = change(
        &mut state,
        &first,
        Command::Text {
            text: source.replace("RS=3", "RS=103"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let (reply, after) = read(&mut state, &draft);
    assert!(reply.modified && reply.can_undo);
    // Both junctions see the same current. Only the ohmic drop changes.
    assert!((after - before - 0.1).abs() < 1e-10);
}

#[test]
fn dc_failures_and_late_diagnostics_cannot_replace_the_current_document_or_its_selection() {
    let mut state = NetlistEditorState::default();
    for (text, token) in [
        ("Draft \u{1f600}\r\nR1 a 0\r+ 1e3k2\n.end", "1e3k2"),
        ("Draft\nD1 a 0 Local\n.model Local D\n+ Ibv=2m\n.end", "Ibv"),
        ("Draft\nD1 a 0 Local\n.end", "Local"),
        ("Floating\nR1 a b 1k\n.end", ""),
    ] {
        let info = open(&mut state, text);
        let done = dispatch(&mut state, &info);
        let reply = state.finish_run(done).unwrap().unwrap();
        let report = reply.compilation.as_ref().unwrap();
        assert!(!report.success && report.voltages.is_none());
        assert_eq!(&text[reply.selection.start..reply.selection.end], token);
        let delayed = dispatch(&mut state, &reply);
        let next = open(&mut state, SOURCE);
        assert!(state.finish_run(delayed).is_err());
        assert_eq!(state.info().unwrap().revision, next.revision);
        assert_eq!(state.document.editor.selection, 0..0);
    }
    let info = state.info().unwrap();
    let done = dispatch(&mut state, &info);
    change(
        &mut state,
        &info,
        Command::Text {
            text: "Edited again".into(),
            selection: None,
        },
    )
    .unwrap();
    assert!(state.finish_run(done).is_err());
    assert!(state.info().unwrap().compilation.is_none());
}
