use super::*;
use crate::analysis_mode::{AnalysisModeAction, AnalysisModeInfo, AnalysisModeState, ListCommand};
use crate::netlist_editor::tests::{change, open};
use crate::netlist_editor::{NetlistEditorAction, NetlistEditorCommand, PendingAction};

fn begin(
    state: &mut NetlistEditorState,
    info: &NetlistEditorInfo,
    kind: NetlistModalKind,
) -> NetlistEditorInfo {
    change(
        state,
        info,
        match kind {
            NetlistModalKind::Options => NetlistEditorCommand::BeginOptions,
            NetlistModalKind::Mode => NetlistEditorCommand::BeginMode,
            NetlistModalKind::PrinterSetup => NetlistEditorCommand::BeginPrinterSetup,
            NetlistModalKind::Print => NetlistEditorCommand::BeginPrint,
        },
    )
    .unwrap()
    .unwrap()
}
fn finish(info: &NetlistEditorInfo) -> NetlistEditorAction {
    let modal = info.modal_request.as_ref().unwrap();
    NetlistEditorAction::FinishModal {
        session: info.session.clone(),
        revision: info.revision,
        generation: modal.generation,
        kind: modal.kind,
        request: modal.request.clone(),
    }
}

#[test]
fn typed_modal_reservations_preserve_full_document_search_and_read_only_history() {
    for kind in [
        NetlistModalKind::Mode,
        NetlistModalKind::Options,
        NetlistModalKind::PrinterSetup,
        NetlistModalKind::Print,
    ] {
        for read_only in [false, true] {
            let mut state = NetlistEditorState::default();
            state.set_printer_setup_available(true);
            state.set_print_available(true);
            open(&mut state, "source");
            state.document.load("owned.cir".into(), "original".into());
            state.document.editor.record_editor_text("AΩ😀\r\nZ".into());
            state
                .document
                .editor
                .set_selection(1..7, crate::netlist_editor::SelectionMode::Column);
            state.document.editor.read_only = read_only;
            let info = state.info().unwrap();
            let info = change(&mut state, &info, NetlistEditorCommand::OpenFind)
                .unwrap()
                .unwrap();
            let document = state.document.clone();
            let search = serde_json::to_value(&info.search).unwrap();
            let reserved = begin(&mut state, &info, kind);
            let modal = reserved.modal_request.as_ref().unwrap();
            assert_eq!(modal.kind, kind);
            assert_eq!(modal.generation, info.generation);
            assert_eq!(
                reserved.options_request.is_some(),
                kind == NetlistModalKind::Options
            );
            assert_eq!(state.document, document);
            let released = state.handle(finish(&reserved), None).unwrap().unwrap();
            assert_eq!(state.document, document);
            assert!(released.modal_request.is_none());
            assert!(released.options_request.is_none());
            assert!(state.pending_operation.is_none());
            assert_eq!(released.revision, info.revision + 2);
            assert_eq!(released.generation, info.generation);
            assert_eq!(serde_json::to_value(&released.search).unwrap(), search);
            assert_eq!(released.can_undo, !read_only);
            assert!(state.handle(finish(&reserved), None).is_err());
        }
    }
}

#[test]
fn stale_kind_owner_revision_generation_token_and_other_operations_cannot_release_mode() {
    for stale in 0..8 {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "source");
        let reserved = begin(&mut state, &info, NetlistModalKind::Mode);
        let mut request = reserved.clone();
        match stale {
            0 => request.session = "obsolete".into(),
            1 => request.revision += 1,
            2 => request.modal_request.as_mut().unwrap().kind = NetlistModalKind::Options,
            3 => request.modal_request.as_mut().unwrap().generation += 1,
            4 => request.modal_request.as_mut().unwrap().request = "other".into(),
            5 => state.pending_operation = Some(u64::MAX),
            6 => state.document.reset_generation += 1,
            _ => {
                request.modal_request.as_mut().unwrap().request =
                    format!("netlist-options-{}", state.pending_operation.unwrap());
            }
        }
        let document = state.document.clone();
        let stamp = serde_json::to_value(state.info()).unwrap();
        assert!(state.handle(finish(&request), None).is_err());
        assert_eq!(state.document, document);
        assert_eq!(serde_json::to_value(state.info()).unwrap(), stamp);
    }
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "source");
    let reserved = begin(&mut state, &info, NetlistModalKind::Mode);
    let request = reserved.modal_request.as_ref().unwrap().request.clone();
    assert!(
        state
            .handle(
                NetlistEditorAction::FinishOptions {
                    session: reserved.session.clone(),
                    revision: reserved.revision,
                    request
                },
                None
            )
            .is_err()
    );
    assert!(state.modal_request().is_some());
    state.handle(finish(&reserved), None).unwrap();
    let info = state.info().unwrap();
    let reserved = begin(&mut state, &info, NetlistModalKind::Options);
    let mut wrong = reserved;
    wrong.modal_request.as_mut().unwrap().kind = NetlistModalKind::Mode;
    assert!(state.handle(finish(&wrong), None).is_err());
}

#[test]
fn mode_reservation_excludes_every_source_file_clipboard_and_competing_dialog_path() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "AΩ😀Z");
    state.set_help_available(true);
    let reserved = begin(&mut state, &info, NetlistModalKind::Mode);
    let document = state.document.clone();
    for command in [
        NetlistEditorCommand::New,
        NetlistEditorCommand::OpenFile,
        NetlistEditorCommand::RequestClose,
        NetlistEditorCommand::Undo,
        NetlistEditorCommand::BeginMode,
        NetlistEditorCommand::BeginOptions,
        NetlistEditorCommand::OpenFind,
        NetlistEditorCommand::ToggleWarnings,
        NetlistEditorCommand::Text {
            text: "blocked".into(),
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
            .prepare_open(&reserved.session, reserved.revision)
            .is_err()
    );
    assert!(
        state
            .clipboard_status(&reserved.session, reserved.revision, || panic!(
                "No clipboard provider"
            ))
            .is_err()
    );
    assert!(
        state
            .show_help(
                &reserved.session,
                reserved.revision,
                &NetlistEditorCommand::Help,
                |_| panic!("No help provider")
            )
            .is_err()
    );
    assert_eq!(state.document, document);
    assert_eq!(
        state.exit_info().unwrap().modal_request.unwrap().request,
        reserved.modal_request.as_ref().unwrap().request
    );
}

#[test]
fn mode_cannot_begin_over_stale_source_questions_or_file_continuations() {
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
        let document = state.document.clone();
        let stamp = serde_json::to_value(state.info()).unwrap();
        assert!(change(&mut state, &info, NetlistEditorCommand::BeginMode).is_err());
        assert_eq!(state.document, document);
        assert_eq!(serde_json::to_value(state.info()).unwrap(), stamp);
        assert!(state.modal_request().is_none());
    }
}

fn mode_list(
    service: &mut AnalysisModeState,
    info: &AnalysisModeInfo,
    command: ListCommand,
) -> Result<AnalysisModeInfo, String> {
    service
        .handle(
            AnalysisModeAction::List {
                session: info.session.clone(),
                revision: info.revision,
                command,
                edits: info.list.clone().unwrap(),
            },
            true,
        )
        .map(Option::unwrap)
}

#[test]
fn actual_mode_service_and_temperature_child_leave_netlist_reserved_until_parent_settlement() {
    use tiara_core::analysis_mode::{Mode, Settings, SweepType};
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "owned source Ω");
    let reserved = begin(&mut state, &info, NetlistModalKind::Mode);
    let document = state.document.clone();
    let mut service = AnalysisModeState::default();
    let mode = service
        .handle(AnalysisModeAction::Open {}, true)
        .unwrap()
        .unwrap();
    let settings = Settings {
        mode: Mode::TemperatureStepping,
        sweep_type: SweepType::List,
        ..Settings::default()
    };
    let child = service
        .handle(
            AnalysisModeAction::ListOpen {
                session: mode.session.clone(),
                revision: mode.revision,
                settings,
            },
            true,
        )
        .unwrap()
        .unwrap();
    let child = mode_list(&mut service, &child, ListCommand::Clear).unwrap();
    assert!(mode_list(&mut service, &child, ListCommand::Cancel).is_err());
    assert!(change(&mut state, &reserved, NetlistEditorCommand::RequestClose).is_err());
    let mut child = child;
    for _ in 0..2 {
        child = mode_list(&mut service, &child, ListCommand::Add).unwrap();
    }
    let parent = mode_list(&mut service, &child, ListCommand::Cancel).unwrap();
    assert!(change(&mut state, &reserved, NetlistEditorCommand::BeginOptions).is_err());
    assert!(
        service
            .handle(
                AnalysisModeAction::Cancel {
                    session: parent.session,
                    revision: parent.revision
                },
                true
            )
            .unwrap()
            .is_none()
    );
    assert_eq!(state.document, document);
    let action: NetlistEditorAction = serde_json::from_value(serde_json::json!({ "type": "finishModal", "session": reserved.session,
        "revision": reserved.revision, "generation": reserved.generation, "kind": "mode", "request": reserved.modal_request.unwrap().request })).unwrap();
    assert!(
        state
            .handle(action, None)
            .unwrap()
            .unwrap()
            .modal_request
            .is_none()
    );
    assert_eq!(state.document, document);
}
