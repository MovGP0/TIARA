//! Capture source, select on the main thread, and submit on a blocking worker.

use super::ExitPending;
use crate::native_printer_setup::{PrintOutcome, PrinterSettings, SelectedPrinter};
use crate::netlist_editor::{NetlistEditorState, NetlistModalKind, NetlistPrintRequest};
use crate::printer_setup::{PreparedPrinterSetup, PrinterSetupState};
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use tauri::{Manager, State};
use tiara_core::netlist_editor::PrintJobRequest;

type Source = Mutex<NetlistEditorState>;
type Printers = Mutex<PrinterSetupState<PrinterSettings>>;
type PrintCompletion = (Option<PrinterSettings>, Result<PrintOutcome, String>);

fn validate_exit(exiting: &ExitPending) -> Result<(), String> {
    if exiting.0.load(Ordering::Acquire) {
        return Err("Complete the application close question first.".into());
    }
    Ok(())
}

fn prepare(
    source: &Source,
    printers: &Printers,
    exiting: &ExitPending,
    request: &NetlistPrintRequest,
) -> Result<(PreparedPrinterSetup<PrinterSettings>, PrintJobRequest), String> {
    let mut source = source
        .lock()
        .map_err(|_| "The Netlist Editor lock failed.")?;
    let mut printers = printers
        .lock()
        .map_err(|_| "The printer settings lock failed.")?;
    validate_exit(exiting)?;
    source.validate_printer_operation(request, NetlistModalKind::Print)?;
    let prepared = printers.prepare()?;
    let job = match source.claim_print(request) {
        Ok(job) => job,
        Err(error) => {
            let _ = printers.finish(prepared, Ok(None), || Ok(()));
            drop(printers);
            return Err(error);
        }
    };
    drop(printers);
    drop(source);
    Ok((prepared, job))
}

#[tauri::command]
pub async fn netlist_print(
    window: tauri::WebviewWindow,
    source: State<'_, Source>,
    printers: State<'_, Printers>,
    exiting: State<'_, ExitPending>,
    request: NetlistPrintRequest,
) -> Result<PrintOutcome, String> {
    let (prepared, job) = prepare(&source, &printers, &exiting, &request)?;
    let (settings, output) = match select(&window, prepared.settings.clone()).await {
        Ok(Some(selection)) => submit(&source, &exiting, &request, selection, job).await,
        Ok(None) => (None, Ok(PrintOutcome::Cancelled)),
        Err(error) => (None, Err(error)),
    };
    finish(
        &source,
        &printers,
        &exiting,
        &request,
        prepared,
        (settings, output),
    )
}

fn finish(
    source: &Source,
    printers: &Printers,
    exiting: &ExitPending,
    request: &NetlistPrintRequest,
    prepared: PreparedPrinterSetup<PrinterSettings>,
    completion: PrintCompletion,
) -> Result<PrintOutcome, String> {
    let (settings, output) = completion;
    let mut source = source
        .lock()
        .map_err(|_| "The Netlist Editor lock failed.")?;
    let mut printers = printers
        .lock()
        .map_err(|_| "The printer settings lock failed.")?;
    // Accepted printer settings survive output errors, just as a printer
    // selection does. Stale source owners cannot install settings.
    let settings_result = printers.finish(prepared, Ok(settings), || {
        validate_exit(exiting)?;
        source.validate_printer_operation(request, NetlistModalKind::Print)
    });
    let source_result = source.settle_printer_operation(request, NetlistModalKind::Print);
    drop(printers);
    drop(source);
    settings_result?;
    source_result?;
    output
}

async fn submit(
    source: &Source,
    exiting: &ExitPending,
    request: &NetlistPrintRequest,
    selection: SelectedPrinter,
    job: PrintJobRequest,
) -> PrintCompletion {
    let validation = validate_output(source, exiting, request);
    if let Err(error) = validation {
        return (None, Err(error));
    }
    let settings = selection.settings.clone();
    // The source's running reservation prevents FinishModal/New/Close from
    // changing it between this validation and the last spool operation.
    let output = tauri::async_runtime::spawn_blocking(move || {
        crate::native_printer_setup::print_source(&selection, &job)
    })
    .await
    .map_err(|error| format!("The print output task failed: {error}"))
    .and_then(std::convert::identity);
    (Some(settings), output)
}

fn validate_output(
    source: &Source,
    exiting: &ExitPending,
    request: &NetlistPrintRequest,
) -> Result<(), String> {
    source
        .lock()
        .map_err(|_| "The Netlist Editor lock failed.".to_string())
        .and_then(|source| {
            validate_exit(exiting)?;
            source.validate_print_output(request)
        })
}

async fn select(
    window: &tauri::WebviewWindow,
    settings: PrinterSettings,
) -> Result<Option<SelectedPrinter>, String> {
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    let owner = window.clone();
    window
        .app_handle()
        .run_on_main_thread(move || {
            let _ = sender.send(crate::native_printer_setup::select_print(&owner, &settings));
        })
        .map_err(|error| format!("The print dialog could not start: {error}"))?;
    tauri::async_runtime::spawn_blocking(move || {
        receiver
            .recv()
            .map_err(|error| format!("The print dialog did not return: {error}"))
    })
    .await
    .map_err(|error| format!("The print dialog task failed: {error}"))??
}

#[cfg(test)]
mod tests;
