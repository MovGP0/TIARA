//! Netlist-owned setup. Never hold application locks through the native message pump.

use super::ExitPending;
use crate::native_printer_setup::PrinterSettings;
use crate::netlist_editor::{NetlistEditorState, NetlistPrinterSetupRequest};
use crate::printer_setup::PrinterSetupState;
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use tauri::{Manager, State};

type Printers = Mutex<PrinterSetupState<PrinterSettings>>;

fn validate_exit(exiting: &ExitPending) -> Result<(), String> {
    if exiting.0.load(Ordering::Acquire) {
        return Err("Complete the application close question first.".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn netlist_printer_setup(
    window: tauri::WebviewWindow,
    source: State<'_, Mutex<NetlistEditorState>>,
    printers: State<'_, Printers>,
    exiting: State<'_, ExitPending>,
    request: NetlistPrinterSetupRequest,
) -> Result<(), String> {
    let prepared = {
        let mut source = source
            .lock()
            .map_err(|_| "The Netlist Editor lock failed.")?;
        let mut printers = printers
            .lock()
            .map_err(|_| "The printer settings lock failed.")?;
        validate_exit(&exiting)?;
        source.validate_printer_setup(&request)?;
        // Reserve the printer first. A conflicting operation must not consume the source request.
        let prepared = printers.prepare()?;
        if let Err(error) = source.claim_printer_setup(&request) {
            let _ = printers.finish(prepared, Ok(None), || Ok(()));
            drop(printers);
            return Err(error);
        }
        drop(printers);
        drop(source);
        prepared
    };
    let result = dispatch(&window, prepared.settings.clone()).await;
    let mut source = source
        .lock()
        .map_err(|_| "The Netlist Editor lock failed.")?;
    let mut printers = printers
        .lock()
        .map_err(|_| "The printer settings lock failed.")?;
    let settings_result = printers.finish(prepared, result, || {
        validate_exit(&exiting)?;
        source.validate_printer_setup(&request)
    });
    let source_result = source.settle_printer_operation(
        &request,
        crate::netlist_editor::NetlistModalKind::PrinterSetup,
    );
    drop(printers);
    drop(source);
    source_result?;
    settings_result?;
    Ok(())
}

async fn dispatch(
    window: &tauri::WebviewWindow,
    settings: PrinterSettings,
) -> Result<Option<PrinterSettings>, String> {
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    let owner = window.clone();
    window
        .app_handle()
        .run_on_main_thread(move || {
            let _ = sender.send(crate::native_printer_setup::show(&owner, &settings));
        })
        .map_err(|error| format!("Printer Setup could not start: {error}"))?;
    tauri::async_runtime::spawn_blocking(move || {
        receiver
            .recv()
            .map_err(|error| format!("Printer Setup did not return: {error}"))
    })
    .await
    .map_err(|error| format!("The printer setup task failed: {error}"))??
}
