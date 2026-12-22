use super::PrinterSettings;
use std::mem::{MaybeUninit, size_of};
use std::ptr::{copy_nonoverlapping, null_mut};
use windows_sys::Win32::Foundation::{GlobalFree, HGLOBAL, HWND};
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows_sys::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, PD_NOWARNING, PD_PRINTSETUP, PDERR_NODEFAULTPRN, PDERR_PRINTERNOTFOUND,
    PRINTDLGW, PrintDlgW,
};

mod print_device;
mod print_dialog;
pub(super) use print_device::print_source;
pub(super) use print_dialog::select_print;

struct SetupDialog(PRINTDLGW);

impl Drop for SetupDialog {
    fn drop(&mut self) {
        for handle in [self.0.hDevMode, self.0.hDevNames] {
            if !handle.is_null() {
                // SAFETY: these are the current handles returned by PrintDlgW,
                // or allocations transferred to this dialog before dispatch.
                unsafe {
                    GlobalFree(handle);
                }
            }
        }
        // No RETURNDC/RETURNIC flag is used. hDC is undefined and is not owned.
    }
}

struct GlobalLockGuard(HGLOBAL);
impl Drop for GlobalLockGuard {
    fn drop(&mut self) {
        // SAFETY: constructed only after a successful GlobalLock of this handle.
        unsafe {
            GlobalUnlock(self.0);
        }
    }
}

fn parameters(owner: HWND) -> Result<PRINTDLGW, String> {
    Ok(PRINTDLGW {
        lStructSize: u32::try_from(size_of::<PRINTDLGW>())
            .map_err(|_| "The printer dialog structure is too large.")?,
        hwndOwner: owner,
        Flags: PD_PRINTSETUP | PD_NOWARNING,
        nMinPage: 1,
        nMaxPage: u16::MAX,
        nFromPage: 1,
        nToPage: 1,
        nCopies: 1,
        ..PRINTDLGW::default()
    })
}

fn allocate(bytes: &[MaybeUninit<u8>]) -> Result<HGLOBAL, String> {
    if bytes.is_empty() {
        return Ok(null_mut());
    }
    // SAFETY: GlobalAlloc creates the movable block required by PRINTDLGW.
    let handle = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len()) };
    if handle.is_null() {
        return Err("Printer settings memory could not be allocated.".into());
    }
    // SAFETY: handle is a live allocation owned here.
    let pointer = unsafe { GlobalLock(handle) };
    if pointer.is_null() {
        // SAFETY: ownership has not yet been transferred to SetupDialog.
        unsafe {
            GlobalFree(handle);
        }
        return Err("Printer settings memory could not be locked.".into());
    }
    let _lock = GlobalLockGuard(handle);
    // SAFETY: both allocations contain bytes.len() elements, do not overlap,
    // and MaybeUninit preserves opaque driver bytes and padding without reading them.
    unsafe {
        copy_nonoverlapping(bytes.as_ptr(), pointer.cast(), bytes.len());
    }
    Ok(handle)
}

fn capture(handle: HGLOBAL) -> Result<Vec<MaybeUninit<u8>>, String> {
    if handle.is_null() {
        return Ok(Vec::new());
    }
    // SAFETY: PrintDlgW returned this live global memory handle.
    let length = unsafe { GlobalSize(handle) };
    if length == 0 || length > isize::MAX as usize {
        return Err("The printer returned an invalid settings size.".into());
    }
    // SAFETY: the global object remains owned by SetupDialog for this copy.
    let pointer = unsafe { GlobalLock(handle) };
    if pointer.is_null() {
        return Err("The selected printer settings could not be read.".into());
    }
    let _lock = GlobalLockGuard(handle);
    // SAFETY: GlobalSize bounds the allocation, length fits isize, and the
    // element type permits any driver-private bytes, including padding.
    Ok(unsafe { std::slice::from_raw_parts(pointer.cast::<MaybeUninit<u8>>(), length) }.to_vec())
}

pub(super) fn show(
    owner: HWND,
    settings: &PrinterSettings,
) -> Result<Option<PrinterSettings>, String> {
    let mut dialog = SetupDialog(parameters(owner)?);
    dialog.0.hDevMode = allocate(&settings.mode)?;
    dialog.0.hDevNames = allocate(&settings.names)?;
    // SAFETY: PRINTDLGW has the documented size, valid owner and movable owned
    // global handles. This function is dispatched on the Tauri main thread.
    let accepted = unsafe { PrintDlgW(&raw mut dialog.0) } != 0;
    if !accepted {
        // SAFETY: queried on the same thread immediately after the failed call.
        return match unsafe { CommDlgExtendedError() } {
            0 => Ok(None),
            PDERR_NODEFAULTPRN => Err("No default printer is available. Add or select a printer in Windows.".into()),
            PDERR_PRINTERNOTFOUND => Err("The selected printer is no longer available. Select a printer in Windows and retry.".into()),
            error => Err(format!("Printer Setup failed (Windows error 0x{error:08X}).")),
        };
    }
    Ok(Some(PrinterSettings {
        mode: capture(dialog.0.hDevMode)?,
        names: capture(dialog.0.hDevNames)?,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Controls::Dialogs::{PD_RETURNDC, PD_RETURNDEFAULT, PD_RETURNIC};

    #[test]
    fn setup_parameters_cannot_start_a_print_job_or_request_a_device_context() {
        let dialog = parameters(null_mut()).unwrap();
        assert_eq!(
            usize::try_from(dialog.lStructSize).unwrap(),
            size_of::<PRINTDLGW>()
        );
        assert_ne!(dialog.Flags & PD_PRINTSETUP, 0);
        assert_eq!(
            dialog.Flags & (PD_RETURNDC | PD_RETURNIC | PD_RETURNDEFAULT),
            0
        );
        assert!(dialog.hDevMode.is_null() && dialog.hDevNames.is_null() && dialog.hDC.is_null());
        assert!(dialog.lpfnPrintHook.is_none() && dialog.lpfnSetupHook.is_none());
    }
}
