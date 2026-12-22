//! Main-thread selection only. No native handle leaves this module.

use super::{GlobalLockGuard, PrinterSettings, SetupDialog, allocate, capture, parameters};
use crate::native_printer_setup::SelectedPrinter;
use std::mem::size_of;
use windows_sys::Win32::Foundation::{HGLOBAL, HWND};
use windows_sys::Win32::Graphics::Gdi::DeleteDC;
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize};
use windows_sys::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, DEVNAMES, PD_NOPAGENUMS, PD_NOSELECTION, PD_NOWARNING, PD_PRINTTOFILE,
    PD_RETURNDC, PD_USEDEVMODECOPIESANDCOLLATE, PDERR_NODEFAULTPRN, PDERR_PRINTERNOTFOUND,
    PRINTDLGW, PrintDlgW,
};

struct PrintDialog {
    parameters: SetupDialog,
    owns_dc: bool,
}
impl Drop for PrintDialog {
    fn drop(&mut self) {
        if self.owns_dc && !self.parameters.0.hDC.is_null() {
            // SAFETY: this dialog requests RETURNDC and owns its returned DC.
            // It is deleted here, before its settings move to the worker.
            unsafe {
                DeleteDC(self.parameters.0.hDC);
            }
        }
    }
}

fn print_parameters(owner: HWND) -> Result<PRINTDLGW, String> {
    let mut dialog = parameters(owner)?;
    // The source always prints every line. The driver handles supported copies
    // and collation; the application renders one document, once.
    dialog.Flags =
        PD_RETURNDC | PD_USEDEVMODECOPIESANDCOLLATE | PD_NOSELECTION | PD_NOPAGENUMS | PD_NOWARNING;
    Ok(dialog)
}

pub(in crate::native_printer_setup) fn select_print(
    owner: HWND,
    settings: &PrinterSettings,
) -> Result<Option<SelectedPrinter>, String> {
    let mut dialog = PrintDialog {
        parameters: SetupDialog(print_parameters(owner)?),
        owns_dc: false,
    };
    dialog.parameters.0.hDevMode = allocate(&settings.mode)?;
    dialog.parameters.0.hDevNames = allocate(&settings.names)?;
    // SAFETY: the initialized structure owns movable settings handles. This
    // call runs on the Tauri main thread with the invoking window as owner.
    if unsafe { PrintDlgW(&raw mut dialog.parameters.0) } == 0 {
        // SAFETY: query the error on the calling thread before any other API.
        return match unsafe { CommDlgExtendedError() } {
            0 => Ok(None),
            PDERR_NODEFAULTPRN => Err("No default printer is available. Add or select a printer in Windows.".into()),
            PDERR_PRINTERNOTFOUND => Err("The selected printer is no longer available. Select a printer in Windows and retry.".into()),
            error => Err(format!(
                "The print dialog failed (Windows error 0x{error:08X})."
            )),
        };
    }
    dialog.owns_dc = true;
    if dialog.parameters.0.hDC.is_null() {
        return Err("The selected printer did not return a device context.".into());
    }
    Ok(Some(SelectedPrinter {
        device: device_name(dialog.parameters.0.hDevNames)?,
        settings: PrinterSettings {
            mode: capture(dialog.parameters.0.hDevMode)?,
            names: capture(dialog.parameters.0.hDevNames)?,
        },
        to_file: dialog.parameters.0.Flags & PD_PRINTTOFILE != 0,
    }))
}

fn device_name(handle: HGLOBAL) -> Result<Vec<u16>, String> {
    if handle.is_null() {
        return Err("The selected printer has no device name.".into());
    }
    // SAFETY: the live global object is owned by PrintDialog.
    let length = unsafe { GlobalSize(handle) };
    if length < size_of::<DEVNAMES>() || length > isize::MAX as usize {
        return Err("The selected printer returned invalid device names.".into());
    }
    // SAFETY: this is the handle returned by the successful print dialog.
    let pointer = unsafe { GlobalLock(handle) };
    if pointer.is_null() {
        return Err("The selected printer name could not be read.".into());
    }
    let _lock = GlobalLockGuard(handle);
    // SAFETY: PrintDlg initializes the DEVNAMES header and its selected device
    // string. The reader bounds every access and never reads opaque padding.
    unsafe {
        let header = pointer.cast::<DEVNAMES>().read_unaligned();
        read_device_name(
            pointer.cast(),
            length / size_of::<u16>(),
            usize::from(header.wDeviceOffset),
        )
    }
}

/// # Safety
/// The header-selected string is initialized UTF-16 in the given allocation.
unsafe fn read_device_name(
    pointer: *const u16,
    length: usize,
    offset: usize,
) -> Result<Vec<u16>, String> {
    if offset < size_of::<DEVNAMES>() / size_of::<u16>() || offset >= length {
        return Err("The printer device-name offset is invalid.".into());
    }
    let mut result = Vec::new();
    for index in offset..length {
        // SAFETY: index is within the allocation. The API initializes this
        // string through its terminator; bytes after it are never read.
        let value = unsafe { pointer.add(index).read_unaligned() };
        result.push(value);
        if value == 0 {
            return if result.len() > 1 {
                Ok(result)
            } else {
                Err("The selected printer name is empty.".into())
            };
        }
    }
    Err("The selected printer name has no terminator.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null_mut;
    use windows_sys::Win32::UI::Controls::Dialogs::{PD_PAGENUMS, PD_PRINTSETUP, PD_SELECTION};

    #[test]
    fn print_parameters_request_a_dc_and_driver_copies_for_all_source_lines() {
        let dialog = print_parameters(null_mut()).unwrap();
        let required = PD_RETURNDC | PD_USEDEVMODECOPIESANDCOLLATE | PD_NOSELECTION | PD_NOPAGENUMS;
        assert_eq!(dialog.Flags & required, required);
        assert_eq!(
            dialog.Flags & (PD_PRINTSETUP | PD_SELECTION | PD_PAGENUMS | PD_PRINTTOFILE),
            0
        );
        assert!(dialog.hDevMode.is_null() && dialog.hDevNames.is_null() && dialog.hDC.is_null());
    }

    #[test]
    fn device_name_reader_checks_bounds_and_stops_before_unrelated_data() {
        let words = [0, 4, 0, 0, 80, 0, 999];
        // SAFETY: this test supplies initialized words in one live allocation.
        unsafe {
            assert_eq!(
                read_device_name(words.as_ptr(), words.len(), 4).unwrap(),
                [80, 0]
            );
            assert!(read_device_name(words.as_ptr(), words.len(), 3).is_err());
            assert!(read_device_name(words.as_ptr(), words.len(), words.len()).is_err());
            assert!(read_device_name(words.as_ptr(), 5, 4).is_err());
            assert!(read_device_name(words.as_ptr(), words.len(), 5).is_err());
        }
    }
}
