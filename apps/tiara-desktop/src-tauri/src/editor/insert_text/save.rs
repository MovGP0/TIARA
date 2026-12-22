//! `SaveAsMnuClick`, `FUN_0146C470`: save the live source through a fresh picker.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::{Editor, Workspace, files::EquationFileDialog, validate_entry_text};

static NEXT_SAVE: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub(super) struct PendingTextSave {
    token: String,
    body: String,
    destination: Option<PathBuf>,
}

#[derive(Debug)]
pub struct TextFileSaveRequest {
    entry: String,
    token: String,
    dialog: EquationFileDialog,
}

impl TextFileSaveRequest {
    #[must_use]
    pub const fn dialog(&self) -> &EquationFileDialog {
        &self.dialog
    }
}

impl Editor {
    /// Capture the complete live memo before selecting an output file.
    /// # Errors
    /// Refuses stale entry/native storage or invalid source before the picker.
    pub fn prepare_text_file_save(
        &mut self,
        entry: &str,
        body: String,
    ) -> Result<TextFileSaveRequest, String> {
        self.current_text_session(entry)?;
        validate_entry_text(&body)?;
        let token = format!("text-save-{}", NEXT_SAVE.fetch_add(1, Ordering::Relaxed));
        let session = self
            .insert_text
            .as_mut()
            .ok_or("This text entry is no longer active.")?;
        session.file_save = Some(PendingTextSave {
            token: token.clone(),
            body,
            destination: None,
        });
        Ok(TextFileSaveRequest {
            entry: entry.into(),
            token,
            dialog: EquationFileDialog::default(),
        })
    }

    fn pending_text_save(&self, entry: &str, token: &str) -> Result<&PendingTextSave, String> {
        self.current_text_session(entry)?
            .file_save
            .as_ref()
            .filter(|pending| pending.token == token)
            .ok_or_else(|| "This equation save request is no longer active.".into())
    }
}

impl Workspace {
    /// Retain a destination behind an opaque handle; this step never writes.
    /// # Errors
    /// Refuses expired selection, changed owners and aliases of any open circuit.
    pub fn stage_text_file_save(
        &mut self,
        request: &TextFileSaveRequest,
        destination: Option<&Path>,
    ) -> Result<Option<String>, String> {
        self.active()
            .pending_text_save(&request.entry, &request.token)?;
        let destination = destination.filter(|path| !path.as_os_str().is_empty());
        if let Some(path) = destination {
            self.protect_output_path(path)?;
        }
        let session = self
            .active_mut()
            .insert_text
            .as_mut()
            .ok_or("This text entry is no longer active.")?;
        let pending = session
            .file_save
            .as_mut()
            .ok_or("This equation save request is no longer active.")?;
        if let Some(path) = destination {
            pending.destination = Some(path.to_path_buf());
            Ok(Some(request.token.clone()))
        } else {
            session.file_save = None;
            Ok(None)
        }
    }

    /// Write only after the frontend has checked its captured draft again.
    /// Keep the workspace lock across the bounded write to retain source ownership.
    /// # Errors
    /// Refuses expired handles, changed owners, protected paths and provider errors.
    pub fn write_text_file_save(
        &mut self,
        entry: &str,
        token: &str,
        write: impl FnOnce(&Path, &str) -> Result<(), String>,
    ) -> Result<(), String> {
        let pending = self.active().pending_text_save(entry, token)?;
        let destination = pending
            .destination
            .as_deref()
            .ok_or("Choose an equation destination before writing.")?;
        self.protect_output_path(destination)?;
        write(destination, &pending.body)?;
        if let Some(session) = &mut self.active_mut().insert_text {
            session.file_save = None;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
