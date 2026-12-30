//! Native text availability, corresponding to the reference idle command refresh.

#[cfg(windows)]
pub(super) fn text_available<R: tauri::Runtime>(_app: &tauri::AppHandle<R>) -> bool {
    use windows_sys::Win32::System::DataExchange::IsClipboardFormatAvailable;
    use windows_sys::Win32::System::Ole::CF_UNICODETEXT;

    // SAFETY: This scalar format query takes no pointers and does not open or
    // read clipboard contents. Windows also reports convertible text formats.
    unsafe { IsClipboardFormatAvailable(u32::from(CF_UNICODETEXT)) != 0 }
}

#[cfg(not(windows))]
pub(super) fn text_available<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> bool {
    use tauri_plugin_clipboard_manager::ClipboardExt;

    app.clipboard().read_text().is_ok()
}
