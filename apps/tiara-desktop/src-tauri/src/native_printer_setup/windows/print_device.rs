//! Worker-owned printer DC, font and GDI operations.

use super::{GlobalLockGuard, allocate};
use crate::native_printer_setup::{PrintOutcome, SelectedPrinter};
use std::mem::size_of;
use std::ptr::{null, null_mut};
use tiara_core::netlist_editor::PrintJobRequest;
use tiara_core::netlist_print::{PageMetrics, TextFit, TextPrinter, TextRun};
use windows_sys::Win32::Foundation::{ERROR_CANCELLED, GlobalFree, HGLOBAL, SIZE, SetLastError};
use windows_sys::Win32::Graphics::Gdi::{
    CreateDCW, CreateFontIndirectW, DeleteDC, DeleteObject, FF_MODERN, FIXED_PITCH, GetDeviceCaps,
    GetTextExtentExPointW, GetTextExtentPoint32W, GetTextMetricsW, HDC, HFONT, HGDIOBJ, HORZRES,
    LOGFONTW, LOGPIXELSY, MM_TEXT, SP_USERABORT, SelectObject, SetBkMode, SetMapMode, SetTextColor,
    TEXTMETRICW, TRANSPARENT, TextOutW, VERTRES,
};
use windows_sys::Win32::Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows_sys::Win32::System::Memory::GlobalLock;

struct GlobalAllocation(HGLOBAL);
impl Drop for GlobalAllocation {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: this allocation was created by allocate and is owned here.
            unsafe {
                GlobalFree(self.0);
            }
        }
    }
}
struct DeviceContext(HDC);
impl Drop for DeviceContext {
    fn drop(&mut self) {
        // SAFETY: CreateDCW transferred this live DC to this worker.
        unsafe {
            DeleteDC(self.0);
        }
    }
}
struct FontSelection {
    dc: HDC,
    font: HFONT,
    previous: HGDIOBJ,
}
impl Drop for FontSelection {
    fn drop(&mut self) {
        // SAFETY: the DC outlives this guard. Restore its previous object before
        // releasing the owned font; stock objects are never deleted.
        unsafe {
            if !self.previous.is_null() {
                SelectObject(self.dc, self.previous);
            }
            DeleteObject(self.font);
        }
    }
}

fn failure(operation: &str) -> String {
    format!("{operation} failed: {}", std::io::Error::last_os_error())
}

fn clear_error() {
    // SAFETY: only resets this worker thread's last-error value before output.
    unsafe {
        SetLastError(0);
    }
}

fn was_cancelled(status: i32, error: Option<i32>) -> bool {
    status == SP_USERABORT || error == i32::try_from(ERROR_CANCELLED).ok()
}

fn create_dc(selection: &SelectedPrinter) -> Result<DeviceContext, String> {
    if selection.device.len() < 2 || selection.device.last() != Some(&0) {
        return Err("The selected printer has no terminated device name.".into());
    }
    let memory = GlobalAllocation(allocate(&selection.settings.mode)?);
    let pointer = if memory.0.is_null() {
        null_mut()
    } else {
        // SAFETY: memory owns this live movable block through the CreateDC call.
        let pointer = unsafe { GlobalLock(memory.0) };
        if pointer.is_null() {
            return Err(failure("Lock printer settings"));
        }
        pointer
    };
    let lock = (!memory.0.is_null()).then(|| GlobalLockGuard(memory.0));
    // SAFETY: the device name is terminated. The aligned global block contains
    // the opaque DEVMODE returned by PrintDlgW; no Rust read of padding occurs.
    // CreateDC consumes its input during the call. No native handle is sent
    // between threads.
    let handle = unsafe { CreateDCW(null(), selection.device.as_ptr(), null(), pointer.cast()) };
    let result = if handle.is_null() {
        Err(failure("Create printer device context"))
    } else {
        Ok(DeviceContext(handle))
    };
    drop(lock);
    drop(memory);
    result
}

fn cap(dc: HDC, index: u32) -> Result<i32, String> {
    let index = i32::try_from(index).map_err(|_| "The printer capability index is invalid.")?;
    // SAFETY: callers supply their live worker-owned DC.
    Ok(unsafe { GetDeviceCaps(dc, index) })
}

fn scaled_font_height(points: i32, dpi: i32) -> Result<i32, String> {
    if points <= 0 || dpi <= 0 {
        return Err("The printer returned invalid font resolution.".into());
    }
    // LOGFONT character height uses points * printer DPI / 72, rounded to the
    // nearest device unit. A negative height requests character height.
    let scaled = (i64::from(points) * i64::from(dpi) + 36) / 72;
    let scaled = i32::try_from(scaled).map_err(|_| "The printer font height is too large.")?;
    Ok(-scaled.max(1))
}

fn select_font(dc: HDC) -> Result<FontSelection, String> {
    // TIARA uses a readable monospaced 10-point print style. The original
    // inherited font name is not recovered; no source font identity is claimed.
    let mut definition = LOGFONTW {
        lfHeight: scaled_font_height(10, cap(dc, LOGPIXELSY)?)?,
        lfWeight: 400,
        lfPitchAndFamily: FIXED_PITCH | FF_MODERN,
        ..LOGFONTW::default()
    };
    let face = "Consolas".encode_utf16().collect::<Vec<_>>();
    definition.lfFaceName[..face.len()].copy_from_slice(&face);
    // SAFETY: LOGFONTW is initialized, including its terminated face-name array.
    let font = unsafe { CreateFontIndirectW(&raw const definition) };
    if font.is_null() {
        return Err(failure("Create printer font"));
    }
    let mut selected = FontSelection {
        dc,
        font,
        previous: null_mut(),
    };
    // SAFETY: the owned font and DC are live on this worker.
    let previous = unsafe { SelectObject(dc, font) };
    if previous.is_null() || previous.addr() == usize::MAX {
        return Err(failure("Select printer font"));
    }
    selected.previous = previous;
    Ok(selected)
}

/// Map a driver UTF-16 fit count to complete Rust characters.
fn fitted_prefix(text: &str, units: i32) -> Result<(usize, i32), String> {
    let limit =
        usize::try_from(units).map_err(|_| "The printer returned a negative character count.")?;
    let total = text.encode_utf16().count();
    if limit > total {
        return Err("The printer returned an invalid character count.".into());
    }
    let (mut bytes, mut consumed) = (0, 0);
    for (index, character) in text.char_indices() {
        if consumed + character.len_utf16() > limit {
            break;
        }
        consumed += character.len_utf16();
        bytes = index + character.len_utf8();
    }
    Ok((
        bytes,
        i32::try_from(consumed).map_err(|_| "The printer text is too long.")?,
    ))
}

struct NativePrinter {
    // Field order releases the selected font before its DC.
    font: FontSelection,
    dc: DeviceContext,
    to_file: bool,
    cancelled: bool,
}
impl NativePrinter {
    fn new(selection: &SelectedPrinter) -> Result<Self, String> {
        let dc = create_dc(selection)?;
        let font = select_font(dc.0)?;
        let printer = Self {
            font,
            dc,
            to_file: selection.to_file,
            cancelled: false,
        };
        printer.prepare_text()?;
        Ok(printer)
    }
    fn prepare_text(&self) -> Result<(), String> {
        let transparent =
            i32::try_from(TRANSPARENT).map_err(|_| "The printer background mode is invalid.")?;
        // SAFETY: all objects belong to this worker. MM_TEXT makes page caps,
        // measured extents and output positions use the same printer units.
        unsafe {
            if SetMapMode(self.dc.0, MM_TEXT) == 0 {
                return Err(failure("Set printer mapping"));
            }
            let previous = SelectObject(self.dc.0, self.font.font);
            if previous.is_null() || previous.addr() == usize::MAX {
                return Err(failure("Restore printer font"));
            }
            if SetBkMode(self.dc.0, transparent) == 0 {
                return Err(failure("Set printer text background"));
            }
            if SetTextColor(self.dc.0, 0) == u32::MAX {
                return Err(failure("Set printer text color"));
            }
        }
        Ok(())
    }
    fn metrics(&self) -> Result<PageMetrics, String> {
        let mut font = TEXTMETRICW::default();
        // SAFETY: the selected font and output record are live for this call.
        if unsafe { GetTextMetricsW(self.dc.0, &raw mut font) } == 0 {
            return Err(failure("Measure printer font"));
        }
        Ok(PageMetrics {
            width: cap(self.dc.0, HORZRES)?,
            height: cap(self.dc.0, VERTRES)?,
            font_height: font.tmHeight,
            average_char_width: font.tmAveCharWidth,
        })
    }
    fn check(&mut self, status: i32, operation: &str) -> Result<(), String> {
        if status > 0 {
            return Ok(());
        }
        let error = std::io::Error::last_os_error();
        self.cancelled = was_cancelled(status, error.raw_os_error());
        Err(format!("{operation} failed: {error}"))
    }
}

impl TextPrinter for NativePrinter {
    fn fit(&mut self, text: &str, width: i32) -> Result<TextFit, String> {
        let mut wide = text.encode_utf16().collect::<Vec<_>>();
        let length = i32::try_from(wide.len()).map_err(|_| "The printer text is too long.")?;
        wide.push(0);
        let mut count = 0;
        let mut extent = SIZE::default();
        // SAFETY: the terminated UTF-16 text, count and extent outputs are valid.
        if unsafe {
            GetTextExtentExPointW(
                self.dc.0,
                wide.as_ptr(),
                length,
                width,
                &raw mut count,
                null_mut(),
                &raw mut extent,
            )
        } == 0
        {
            return Err(failure("Fit printer text"));
        }
        let (bytes, units) = fitted_prefix(text, count)?;
        if units == 0 {
            return Ok(TextFit {
                bytes: 0,
                width: 0,
                height: 0,
            });
        }
        // SAFETY: remeasure only the complete-character prefix. The extent from
        // GetTextExtentExPointW describes the full input, not that prefix.
        if unsafe { GetTextExtentPoint32W(self.dc.0, wide.as_ptr(), units, &raw mut extent) } == 0 {
            return Err(failure("Measure fitted printer text"));
        }
        Ok(TextFit {
            bytes,
            width: extent.cx,
            height: extent.cy,
        })
    }
    fn begin_document(&mut self, title: &str) -> Result<(), String> {
        let title = title.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
        let output = [70, 73, 76, 69, 58, 0]; // FILE:
        let info = DOCINFOW {
            cbSize: i32::try_from(size_of::<DOCINFOW>())
                .map_err(|_| "The print document structure is too large.")?,
            lpszDocName: title.as_ptr(),
            lpszOutput: if self.to_file {
                output.as_ptr()
            } else {
                null()
            },
            ..DOCINFOW::default()
        };
        // SAFETY: all input strings and the document record remain live until
        // the synchronous call returns. This function runs on a worker.
        clear_error();
        let status = unsafe { StartDocW(self.dc.0, &raw const info) };
        self.check(status, "Start print document")
    }
    fn begin_page(&mut self) -> Result<(), String> {
        // SAFETY: the core job guard has started this worker's document.
        clear_error();
        let status = unsafe { StartPage(self.dc.0) };
        self.check(status, "Start print page")?;
        self.prepare_text()
    }
    fn draw(&mut self, run: &TextRun) -> Result<(), String> {
        let text = run.text.encode_utf16().collect::<Vec<_>>();
        let length = i32::try_from(text.len()).map_err(|_| "The printer text is too long.")?;
        // SAFETY: text has length initialized UTF-16 units and core layout
        // validates the explicit position against the printable page.
        clear_error();
        let status =
            i32::from(unsafe { TextOutW(self.dc.0, run.x, run.y, text.as_ptr(), length) } != 0);
        self.check(status, "Print source text")
    }
    fn end_page(&mut self) -> Result<(), String> {
        // SAFETY: the core job lifecycle owns the current page.
        clear_error();
        let status = unsafe { EndPage(self.dc.0) };
        self.check(status, "End print page")
    }
    fn end_document(&mut self) -> Result<(), String> {
        // SAFETY: the core lifecycle ends the active document once.
        clear_error();
        let status = unsafe { EndDoc(self.dc.0) };
        self.check(status, "End print document")
    }
    fn abort_document(&mut self) {
        // SAFETY: called by the core guard only after a document started. Abort
        // errors must not replace the output failure or panic during unwinding.
        unsafe {
            AbortDoc(self.dc.0);
        }
    }
}

pub(in crate::native_printer_setup) fn print_source(
    selection: &SelectedPrinter,
    job: &PrintJobRequest,
) -> Result<PrintOutcome, String> {
    let mut printer = NativePrinter::new(selection)?;
    let metrics = printer.metrics()?;
    let result = tiara_core::netlist_print::print(job, metrics, &mut printer);
    if printer.cancelled {
        return Ok(PrintOutcome::Cancelled);
    }
    result.map(|()| PrintOutcome::Submitted)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_user_cancel_is_distinct_from_other_spool_failures() {
        assert!(was_cancelled(SP_USERABORT, Some(0)));
        assert!(was_cancelled(0, Some(1223)));
        assert!(!was_cancelled(0, Some(5)));
        assert!(!was_cancelled(-2, Some(0)));
        assert!(!was_cancelled(0, None));
    }
    #[test]
    fn fit_mapping_never_splits_a_surrogate_pair_or_utf8_character() {
        assert_eq!(fitted_prefix("AΩ😀Z", 0).unwrap(), (0, 0));
        assert_eq!(fitted_prefix("AΩ😀Z", 2).unwrap(), (3, 2));
        assert_eq!(fitted_prefix("AΩ😀Z", 3).unwrap(), (3, 2));
        assert_eq!(fitted_prefix("AΩ😀Z", 4).unwrap(), (7, 4));
        assert_eq!(fitted_prefix("AΩ😀Z", 5).unwrap(), (8, 5));
        assert!(fitted_prefix("A", -1).is_err());
        assert!(fitted_prefix("A", 2).is_err());
    }
    #[test]
    fn font_height_uses_printer_resolution_and_checks_limits() {
        assert_eq!(scaled_font_height(10, 600).unwrap(), -83);
        assert_eq!(scaled_font_height(10, 300).unwrap(), -42);
        assert_eq!(scaled_font_height(1, 1).unwrap(), -1);
        assert!(scaled_font_height(0, 600).is_err());
        assert!(scaled_font_height(10, 0).is_err());
        assert!(scaled_font_height(i32::MAX, i32::MAX).is_err());
    }
}
