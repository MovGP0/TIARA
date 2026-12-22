//! Pure host transitions only. No window, driver, clipboard or print API calls.

use super::*;
use crate::netlist_editor::{NetlistEditorAction, NetlistEditorCommand};

fn reserved() -> (Source, Printers, ExitPending, NetlistPrintRequest) {
    let mut source = NetlistEditorState::default();
    let info = source
        .handle(NetlistEditorAction::Open, Some("V1 1 0 5\r\n.end\n"))
        .unwrap()
        .unwrap();
    source.set_print_available(true);
    let info = source
        .handle(
            NetlistEditorAction::Change {
                session: info.session,
                revision: info.revision,
                command: NetlistEditorCommand::BeginPrint,
            },
            None,
        )
        .unwrap()
        .unwrap();
    let request = NetlistPrintRequest {
        session: info.session,
        revision: info.revision,
        generation: info.generation,
        request: info.modal_request.unwrap().request,
    };
    (
        Mutex::new(source),
        Printers::default(),
        ExitPending::default(),
        request,
    )
}
fn release(request: &NetlistPrintRequest) -> NetlistEditorAction {
    NetlistEditorAction::FinishModal {
        session: request.session.clone(),
        revision: request.revision,
        generation: request.generation,
        kind: NetlistModalKind::Print,
        request: request.request.clone(),
    }
}

#[test]
fn accepted_cancelled_and_failed_provider_results_release_running_state_without_changing_source() {
    for (settings, output) in [
        (None, Ok(PrintOutcome::Cancelled)),
        (
            Some(PrinterSettings::default()),
            Ok(PrintOutcome::Submitted),
        ),
        (
            Some(PrinterSettings::default()),
            Err("injected output failure".into()),
        ),
    ] {
        let (source, printers, exiting, request) = reserved();
        let before = source.lock().unwrap().exit_info().unwrap();
        let failed = output.is_err();
        let (prepared, job) = prepare(&source, &printers, &exiting, &request).unwrap();
        assert!(source.try_lock().is_ok());
        assert!(printers.try_lock().is_ok());
        assert_eq!(job.lines, ["V1 1 0 5\r", ".end", ""]);
        assert!(validate_output(&source, &exiting, &request).is_ok());
        assert!(
            source
                .lock()
                .unwrap()
                .handle(release(&request), None)
                .is_err()
        );
        assert_eq!(
            finish(
                &source,
                &printers,
                &exiting,
                &request,
                prepared,
                (settings, output)
            )
            .is_err(),
            failed
        );
        assert!(validate_output(&source, &exiting, &request).is_err());
        let after = source
            .lock()
            .unwrap()
            .handle(release(&request), None)
            .unwrap()
            .unwrap();
        assert_eq!(before.text, after.text);
        assert_eq!(before.file_name, after.file_name);
        assert_eq!(before.modified, after.modified);
        assert_eq!(before.read_only, after.read_only);
        assert_eq!(before.can_undo, after.can_undo);
        assert_eq!(
            (before.selection.start, before.selection.end),
            (after.selection.start, after.selection.end)
        );
        assert_eq!(before.generation, after.generation);
        assert!(printers.lock().unwrap().prepare().is_ok());
    }
}

#[test]
fn print_output_requires_a_running_current_owner_and_no_workspace_close() {
    let (source, printers, exiting, mut request) = reserved();
    assert!(validate_output(&source, &exiting, &request).is_err());
    let (prepared, _) = prepare(&source, &printers, &exiting, &request).unwrap();
    assert!(validate_output(&source, &exiting, &request).is_ok());
    request.generation += 1;
    assert!(validate_output(&source, &exiting, &request).is_err());
    request.generation -= 1;
    exiting.0.store(true, Ordering::Release);
    assert!(validate_output(&source, &exiting, &request).is_err());
    exiting.0.store(false, Ordering::Release);
    finish(
        &source,
        &printers,
        &exiting,
        &request,
        prepared,
        (None, Ok(PrintOutcome::Cancelled)),
    )
    .unwrap();
}

#[test]
fn stale_prepare_never_reserves_the_printer_or_consumes_the_current_source() {
    let (source, printers, exiting, mut request) = reserved();
    request.revision += 1;
    assert!(prepare(&source, &printers, &exiting, &request).is_err());
    request.revision -= 1;
    let (prepared, _) = prepare(&source, &printers, &exiting, &request).unwrap();
    assert!(prepare(&source, &printers, &exiting, &request).is_err());
    finish(
        &source,
        &printers,
        &exiting,
        &request,
        prepared,
        (None, Ok(PrintOutcome::Cancelled)),
    )
    .unwrap();
}
