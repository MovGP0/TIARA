//! `OpenMnuClick`, `FUN_0146C2D0`: reset dialog, load memo, refresh an active View.

use std::path::{Path, PathBuf};

use super::{Editor, validate_entry_text};

#[derive(Debug, PartialEq, Eq)]
pub struct EquationFileDialog {
    pub file_name: &'static str,
    pub filter_name: &'static str,
    pub extension: &'static str,
}

impl Default for EquationFileDialog {
    fn default() -> Self {
        Self {
            file_name: "tinaequ.teq",
            filter_name: "Tina equation (*.teq)",
            extension: "teq",
        }
    }
}

#[derive(Debug)]
pub struct TextFileOpenRequest {
    session: String,
    dialog: EquationFileDialog,
}

#[derive(Debug)]
pub struct TextFileRead {
    session: String,
    result: Result<Option<String>, String>,
}

impl TextFileOpenRequest {
    #[must_use]
    pub const fn dialog(&self) -> &EquationFileDialog {
        &self.dialog
    }

    /// Perform dialog and file I/O outside the editor lock using injected ports.
    /// Empty successful paths follow the recovered no-op branch.
    pub fn read_with(
        self,
        choose: impl FnOnce(&EquationFileDialog) -> Result<Option<PathBuf>, String>,
        read: impl FnOnce(&Path) -> Result<String, String>,
    ) -> TextFileRead {
        let result = choose(&self.dialog).and_then(|selected| {
            selected
                .filter(|path| !path.as_os_str().is_empty())
                .map(|path| read(&path))
                .transpose()
        });
        TextFileRead {
            session: self.session,
            result,
        }
    }
}

impl Editor {
    /// # Errors
    /// Refuses expired entry ownership or unsupported native storage before I/O.
    pub fn prepare_text_file_open(&self, token: &str) -> Result<TextFileOpenRequest, String> {
        self.current_text_session(token)?;
        Ok(TextFileOpenRequest {
            session: token.into(),
            dialog: EquationFileDialog::default(),
        })
    }

    /// Check the captured entry again after file selection and before reading.
    /// # Errors
    /// Refuses a replaced, closed or changed entry, scope or storage mode.
    pub fn validate_text_file_open(&self, request: &TextFileOpenRequest) -> Result<(), String> {
        self.current_text_session(&request.session)?;
        Ok(())
    }

    /// Return source only after checking the entry again following dialog/read.
    /// # Errors
    /// Refuses changed ownership, read errors and invalid decoded memo text.
    pub fn finish_text_file_open(&self, loaded: TextFileRead) -> Result<Option<String>, String> {
        self.current_text_session(&loaded.session)?;
        let source = loaded.result?;
        if let Some(text) = &source {
            validate_entry_text(text)?;
        }
        Ok(source)
    }
}

#[cfg(test)]
mod tests;
