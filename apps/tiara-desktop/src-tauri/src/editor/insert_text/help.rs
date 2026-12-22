//! Form `HelpContext` in `CSysTextDlg.FormCreate`, `FUN_0146A2A0`.

use super::Editor;

const HELP_CONTEXT: u32 = 0x20b;

impl Editor {
    /// Dispatch form help while retaining the current insertion owner.
    ///
    /// # Errors
    /// Rejects missing, closed, replaced or changed source ownership and missing
    /// installed Windows help. Provider failure never consumes the draft.
    pub fn show_text_help(
        &self,
        token: &str,
        available: bool,
        show: impl FnOnce(u32) -> Result<(), String>,
    ) -> Result<(), String> {
        self.current_text_session(token)?;
        if !available {
            return Err("No installed Windows help file was found.".into());
        }
        show(HELP_CONTEXT)
    }
}

#[cfg(test)]
mod tests;
