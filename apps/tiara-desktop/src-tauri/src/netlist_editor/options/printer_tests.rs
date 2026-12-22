use super::*;
use crate::netlist_editor::tests::{change, open};
use crate::netlist_editor::{NetlistEditorCommand, NetlistPrinterSetupRequest};
use crate::printer_setup::PrinterSetupState;

fn reserve(state: &mut NetlistEditorState) -> NetlistPrinterSetupRequest {
    let info = open(state, "AΩ😀\r\nZ");
    state.set_printer_setup_available(true);
    let info = change(state, &info, NetlistEditorCommand::BeginPrinterSetup)
        .unwrap()
        .unwrap();
    NetlistPrinterSetupRequest {
        session: info.session,
        revision: info.revision,
        generation: info.generation,
        request: info.modal_request.unwrap().request,
    }
}

#[test]
fn unavailable_platform_refuses_setup_without_reserving_source() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "source");
    assert!(!info.printer_setup_available);
    assert!(change(&mut state, &info, NetlistEditorCommand::BeginPrinterSetup).is_err());
    assert!(state.modal_operation.is_none());
}

#[test]
fn native_setup_cannot_release_source_until_the_provider_returns() {
    let mut state = NetlistEditorState::default();
    let request = reserve(&mut state);
    state.claim_printer_setup(&request).unwrap();
    assert!(
        state
            .finish_modal(
                &request.session,
                request.revision,
                request.generation,
                NetlistModalKind::PrinterSetup,
                &request.request
            )
            .is_err()
    );
    assert!(state.modal_request().is_some());
}

#[test]
fn printer_dispatch_rejects_stale_owner_revision_generation_token_and_kind() {
    for stale in 0..5 {
        let mut state = NetlistEditorState::default();
        let mut request = reserve(&mut state);
        match stale {
            0 => request.session.push('x'),
            1 => request.revision += 1,
            2 => request.generation += 1,
            3 => request.request.push('x'),
            _ => state.modal_operation.as_mut().unwrap().kind = NetlistModalKind::Mode,
        }
        assert!(state.claim_printer_setup(&request).is_err());
        assert!(!state.modal_operation.as_ref().unwrap().dispatched);
    }
}

#[test]
fn one_source_request_can_dispatch_only_once_and_preserves_full_document() {
    for accepted in [false, true] {
        let mut state = NetlistEditorState::default();
        let request = reserve(&mut state);
        let document = state.document.clone();
        let mut printers = PrinterSetupState::<String>::default();
        let prepared = printers.prepare().unwrap();
        state.claim_printer_setup(&request).unwrap();
        assert!(state.claim_printer_setup(&request).is_err());
        assert_eq!(
            printers
                .finish(prepared, Ok(accepted.then(|| "selected".into())), || state
                    .validate_printer_setup(&request))
                .unwrap(),
            accepted
        );
        state
            .settle_printer_operation(&request, NetlistModalKind::PrinterSetup)
            .unwrap();
        state
            .finish_modal(
                &request.session,
                request.revision,
                request.generation,
                NetlistModalKind::PrinterSetup,
                &request.request,
            )
            .unwrap();
        assert_eq!(state.document, document);
        assert_eq!(
            printers.prepare().unwrap().settings,
            if accepted { "selected" } else { "" }
        );
    }
}

#[test]
fn changed_source_discards_selected_settings_and_allows_next_printer_operation() {
    let mut state = NetlistEditorState::default();
    let request = reserve(&mut state);
    let mut printers = PrinterSetupState::<String>::default();
    let prepared = printers.prepare().unwrap();
    state.claim_printer_setup(&request).unwrap();
    state.document.reset_generation += 1;
    assert!(
        printers
            .finish(prepared, Ok(Some("stale".into())), || state
                .validate_printer_setup(&request))
            .is_err()
    );
    assert!(printers.prepare().unwrap().settings.is_empty());
}
