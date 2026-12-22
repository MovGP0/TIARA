//! Memo clipboard routes for `CSysTextDlg`, `FUN_0146C6B0` and `FUN_0146C6D0`.

use super::{Editor, MAX_TEXT_BYTES, validate_entry_text};

impl Editor {
    /// # Errors
    /// Refuses expired ownership or a clipboard read that cannot be preserved.
    pub fn read_text_for_paste(
        &self,
        token: &str,
        read: impl FnOnce() -> Result<Option<String>, String>,
    ) -> Result<Option<String>, String> {
        self.current_text_session(token)?;
        let text = read()?;
        if let Some(text) = &text {
            // Count the textarea representation so Copy's CRLF expansion can
            // round-trip at the entry limit. Return the source unchanged.
            validate_entry_text(&text.replace("\r\n", "\n").replace('\r', "\n"))?;
        }
        Ok(text)
    }

    /// # Errors
    /// Refuses an expired owner or a clipboard payload that cannot be preserved.
    pub fn copy_text(
        &self,
        token: &str,
        text: &str,
        write: impl FnOnce(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        self.current_text_session(token)?;
        if text.len() > MAX_TEXT_BYTES {
            return Err("The selected text must contain at most 65,536 UTF-8 bytes.".into());
        }
        if text.contains('\0') {
            return Err("The text clipboard cannot represent NUL in the selection.".into());
        }
        if text.is_empty() {
            return Ok(());
        }
        write(&clipboard_text(text, cfg!(windows)))
    }
}

fn clipboard_text(text: &str, windows: bool) -> String {
    if windows {
        text.replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\n', "\r\n")
    } else {
        text.into()
    }
}

#[cfg(test)]
mod paste_tests;
#[cfg(test)]
mod tests;
