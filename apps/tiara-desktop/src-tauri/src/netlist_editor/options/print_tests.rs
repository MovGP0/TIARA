use super::*;
use crate::netlist_editor::tests::{change, open};
use crate::netlist_editor::{
    NetlistEditorAction, NetlistEditorCommand, NetlistPrintRequest, SelectionMode,
};

fn reserve(state: &mut NetlistEditorState) -> NetlistPrintRequest {
    let info = state.info().unwrap();
    state.set_print_available(true);
    let info = change(state, &info, NetlistEditorCommand::BeginPrint)
        .unwrap()
        .unwrap();
    NetlistPrintRequest {
        session: info.session,
        revision: info.revision,
        generation: info.generation,
        request: info.modal_request.unwrap().request,
    }
}
fn finish(request: &NetlistPrintRequest) -> NetlistEditorAction {
    NetlistEditorAction::FinishModal {
        session: request.session.clone(),
        revision: request.revision,
        generation: request.generation,
        kind: NetlistModalKind::Print,
        request: request.request.clone(),
    }
}

#[test]
fn print_captures_all_current_source_and_its_title_without_changing_document_state() {
    for read_only in [false, true] {
        let mut state = NetlistEditorState::default();
        open(&mut state, "generated");
        state.document.load("owned.cir".into(), "saved".into());
        state
            .document
            .editor
            .record_editor_text("AΩ😀\r\nlast\n".into());
        state
            .document
            .editor
            .set_selection(1..7, SelectionMode::Column);
        state.document.editor.read_only = read_only;
        let before = state.document.clone();
        let request = reserve(&mut state);
        assert!(state.validate_print_output(&request).is_err());
        let job = state.claim_print(&request).unwrap();
        assert!(state.validate_print_output(&request).is_ok());
        assert_eq!(job.title, "owned.cir");
        assert_eq!(job.lines, ["AΩ😀\r", "last", ""]);
        assert!(state.claim_print(&request).is_err());
        assert!(state.handle(finish(&request), None).is_err());
        let info = state.info().unwrap();
        assert!(change(&mut state, &info, NetlistEditorCommand::New).is_err());
        assert!(change(&mut state, &info, NetlistEditorCommand::RequestClose).is_err());
        state
            .settle_printer_operation(&request, NetlistModalKind::Print)
            .unwrap();
        assert!(state.validate_print_output(&request).is_err());
        assert!(state.claim_print(&request).is_err());
        let released = state.handle(finish(&request), None).unwrap().unwrap();
        assert!(released.modal_request.is_none());
        assert_eq!(state.document, before);
        assert!(state.handle(finish(&request), None).is_err());
    }
}

#[test]
fn print_checks_platform_and_every_source_owner_field_before_dispatch() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "source");
    assert!(change(&mut state, &info, NetlistEditorCommand::BeginPrint).is_err());
    for mismatch in 0..5 {
        let mut state = NetlistEditorState::default();
        open(&mut state, "source");
        let mut request = reserve(&mut state);
        match mismatch {
            0 => request.session.push('x'),
            1 => request.revision += 1,
            2 => request.generation += 1,
            3 => request.request.push('x'),
            _ => state.modal_operation.as_mut().unwrap().kind = NetlistModalKind::PrinterSetup,
        }
        assert!(state.claim_print(&request).is_err());
        assert!(!state.modal_operation.as_ref().unwrap().dispatched);
        assert!(
            state
                .settle_printer_operation(&request, NetlistModalKind::Print)
                .is_err()
        );
    }
}

#[test]
fn job_title_validation_precedes_native_dispatch_and_leaves_source_releasable() {
    let mut state = NetlistEditorState::default();
    open(&mut state, "source");
    state.document.file_name = "bad\0title.cir".into();
    let request = reserve(&mut state);
    assert!(state.claim_print(&request).unwrap_err().contains("NUL"));
    assert!(!state.modal_operation.as_ref().unwrap().running);
    state.handle(finish(&request), None).unwrap();
}

#[test]
fn stale_or_wrong_kind_settlement_cannot_release_a_running_print() {
    let mut state = NetlistEditorState::default();
    open(&mut state, "source");
    let mut request = reserve(&mut state);
    assert!(
        state
            .settle_printer_operation(&request, NetlistModalKind::Print)
            .is_err()
    );
    state.claim_print(&request).unwrap();
    assert!(
        state
            .settle_printer_operation(&request, NetlistModalKind::PrinterSetup)
            .is_err()
    );
    request.revision += 1;
    assert!(
        state
            .settle_printer_operation(&request, NetlistModalKind::Print)
            .is_err()
    );
    assert!(state.modal_operation.as_ref().unwrap().running);
}
