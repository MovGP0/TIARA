//! Main's `FUN_01531F80`: adopt a selected file only after a successful read.

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use super::{FileOutcome, NEXT_OPERATION, NetlistEditorInfo, NetlistEditorState};

#[derive(Debug)]
pub struct PreparedNetlistOpen {
    session: String,
    revision: u64,
    operation: u64,
    pub(crate) path: PathBuf,
}

impl NetlistEditorState {
    /// Starts the separately acknowledged continuation after Save or Discard.
    /// The current document remains intact during selection and reading.
    pub(crate) fn prepare_open(
        &mut self,
        session: &str,
        revision: u64,
    ) -> Result<PreparedNetlistOpen, String> {
        if self.session.as_deref() != Some(session)
            || self.revision != revision
            || !self.open_ready
            || self.pending_action.is_some()
            || self.pending_operation.is_some()
        {
            return Err("This netlist open request is no longer current.".into());
        }
        let operation = NEXT_OPERATION.fetch_add(1, Ordering::Relaxed);
        self.pending_operation = Some(operation);
        self.file_outcome = None;
        self.file_error = None;
        Ok(PreparedNetlistOpen {
            session: session.into(),
            revision,
            operation,
            path: self.document.file_name.clone(),
        })
    }

    /// Checks the owner after the unlocked picker/read, before source adoption.
    /// Read failures return an acknowledged state, including any preceding Save.
    #[allow(
        clippy::needless_pass_by_value,
        reason = "Consume the one-shot open request so it cannot be completed twice."
    )]
    pub(crate) fn finish_open(
        &mut self,
        prepared: PreparedNetlistOpen,
        result: Result<Option<(PathBuf, String)>, String>,
    ) -> Result<Option<NetlistEditorInfo>, String> {
        if self.session.as_deref() != Some(prepared.session.as_str())
            || self.revision != prepared.revision
            || self.pending_operation != Some(prepared.operation)
            || !self.open_ready
            || self.pending_action.is_some()
        {
            return Err("This netlist open request is no longer current.".into());
        }
        self.pending_operation = None;
        self.open_ready = false;
        self.file_outcome = Some(match result {
            Ok(Some((path, text))) => {
                self.document.load(path, text);
                self.close_search();
                FileOutcome::Opened
            }
            Ok(None) => FileOutcome::Cancelled,
            Err(error) => {
                self.file_error = Some(error);
                FileOutcome::Failed
            }
        });
        self.revision = self.revision.saturating_add(1);
        Ok(self.info())
    }
}

#[cfg(test)]
mod io_tests;
#[cfg(test)]
mod tests;
