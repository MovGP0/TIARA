//! Windows common printer setup. Runtime driver blocks never cross IPC.

use serde::Serialize;
#[cfg(target_os = "windows")]
use std::mem::MaybeUninit;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PrintOutcome {
    Cancelled,
    Submitted,
}

#[derive(Debug)]
pub struct SelectedPrinter {
    pub settings: PrinterSettings,
    #[cfg(target_os = "windows")]
    device: Vec<u16>,
    #[cfg(target_os = "windows")]
    to_file: bool,
}

#[derive(Debug, Clone, Default)]
pub struct PrinterSettings {
    // Preserve padding and driver-private bytes without assuming initialization.
    #[cfg(target_os = "windows")]
    mode: Vec<MaybeUninit<u8>>,
    #[cfg(target_os = "windows")]
    names: Vec<MaybeUninit<u8>>,
}

pub fn show(
    window: &tauri::WebviewWindow,
    settings: &PrinterSettings,
) -> Result<Option<PrinterSettings>, String> {
    #[cfg(target_os = "windows")]
    {
        let owner = window
            .hwnd()
            .map_err(|error| format!("The printer dialog owner is unavailable: {error}"))?;
        windows::show(owner.0.cast(), settings)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, settings);
        Err("Printer Setup requires Windows.".into())
    }
}

#[cfg(target_os = "windows")]
mod windows;

pub fn select_print(
    window: &tauri::WebviewWindow,
    settings: &PrinterSettings,
) -> Result<Option<SelectedPrinter>, String> {
    #[cfg(target_os = "windows")]
    {
        let owner = window
            .hwnd()
            .map_err(|error| format!("The print dialog owner is unavailable: {error}"))?;
        windows::select_print(owner.0.cast(), settings)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, settings);
        Err("Netlist printing requires Windows.".into())
    }
}

pub fn print_source(
    selection: &SelectedPrinter,
    job: &tiara_core::netlist_editor::PrintJobRequest,
) -> Result<PrintOutcome, String> {
    #[cfg(target_os = "windows")]
    {
        windows::print_source(selection, job)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (selection, job);
        Err("Netlist printing requires Windows.".into())
    }
}
