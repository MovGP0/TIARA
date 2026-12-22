#[cfg(windows)]
pub(super) fn open(url: &url::Url) -> Result<(), String> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

    let target: Vec<_> = url.as_str().encode_utf16().chain([0]).collect();
    let verb: Vec<_> = "open".encode_utf16().chain([0]).collect();
    // Both NUL-terminated strings stay live for the shell call. No parameters are passed.
    let opened = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if opened as isize <= 32 {
        return Err("Windows could not open this hyperlink in the default browser.".into());
    }
    Ok(())
}

#[cfg(not(windows))]
pub(super) fn open(url: &url::Url) -> Result<(), String> {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut child = std::process::Command::new(opener)
        .arg(url.as_str())
        .spawn()
        .map_err(|error| {
            format!("Could not open this hyperlink in the default browser: {error}")
        })?;
    tauri::async_runtime::spawn_blocking(move || {
        let _ = child.wait();
    });
    Ok(())
}
