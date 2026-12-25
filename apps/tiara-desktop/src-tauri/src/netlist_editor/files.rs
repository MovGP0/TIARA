//! File ownership. Native selection and reads stay outside this module.

use std::path::Path;
use std::sync::atomic::Ordering;

use tiara_core::netlist_editor::{SaveFileRequest, SavePlan};

use super::{FileOutcome, NEXT_OPERATION, NetlistEditorInfo, NetlistEditorState, PendingAction};

mod open;

#[derive(Debug)]
pub struct PreparedNetlistSave {
    session: String,
    revision: u64,
    operation: u64,
    after_save: Option<PendingAction>,
    pub(crate) request: SaveFileRequest,
}

#[derive(Debug)]
pub enum NetlistSavePlan {
    Done(Option<Box<NetlistEditorInfo>>),
    SelectPath(PreparedNetlistSave),
    Write(PreparedNetlistSave),
}

impl NetlistEditorState {
    /// Prepares main's `FUN_015320C0` without holding a lock across the picker.
    ///
    /// # Errors
    /// Rejects stale revisions, other pending saves and unresolved close questions.
    pub(crate) fn prepare_save_as(
        &mut self,
        session: &str,
        revision: u64,
    ) -> Result<PreparedNetlistSave, String> {
        self.validate_operation_session(session, revision)?;
        if self.pending_action.is_some() {
            return Err("Finish the current Netlist Editor operation first.".into());
        }
        let request = self.document.plan_save_as(self.document.file_name.clone());
        Ok(self.stage_save(session, revision, request))
    }

    /// Prepares main's `FUN_01532020`: no I/O, select a path, or write the owned path.
    /// A pending close is completed only when its source has been saved.
    ///
    /// # Errors
    /// Rejects stale owners/revisions and concurrent file operations.
    pub(crate) fn prepare_save(
        &mut self,
        session: &str,
        revision: u64,
    ) -> Result<NetlistSavePlan, String> {
        self.validate_operation_session(session, revision)?;
        Ok(match self.document.plan_save() {
            SavePlan::Noop => {
                if let Some(action) = self.pending_action {
                    self.perform_action(action);
                }
                self.file_outcome = None;
                self.revision = self.revision.saturating_add(1);
                NetlistSavePlan::Done(self.info().map(Box::new))
            }
            SavePlan::SelectPath => {
                let request = self.document.plan_save_as(self.document.file_name.clone());
                NetlistSavePlan::SelectPath(self.stage_save(session, revision, request))
            }
            SavePlan::Write(request) => {
                NetlistSavePlan::Write(self.stage_save(session, revision, request))
            }
        })
    }

    fn stage_save(
        &mut self,
        session: &str,
        revision: u64,
        request: SaveFileRequest,
    ) -> PreparedNetlistSave {
        let operation = NEXT_OPERATION.fetch_add(1, Ordering::Relaxed);
        self.pending_operation = Some(operation);
        self.file_outcome = None;
        self.file_error = None;
        PreparedNetlistSave {
            session: session.into(),
            revision,
            operation,
            after_save: self.pending_action,
            request,
        }
    }

    /// A validated completion writes the captured text before it adopts the path.
    /// The writer must protect all current circuit inputs before any file write.
    ///
    /// # Errors
    /// Stale completions never call the writer. A write failure keeps the draft,
    /// file path, recent files and revision, and releases the operation for retry.
    pub(crate) fn finish_save(
        &mut self,
        prepared: PreparedNetlistSave,
        destination: Option<&Path>,
        write: impl FnOnce(&SaveFileRequest) -> Result<(), String>,
    ) -> Result<Option<NetlistEditorInfo>, String> {
        if self.session.as_deref() != Some(prepared.session.as_str())
            || self.revision != prepared.revision
            || self.pending_operation != Some(prepared.operation)
            || self.pending_action != prepared.after_save
        {
            return Err("This netlist file request is no longer current.".into());
        }
        self.pending_operation = None;
        self.file_outcome = Some(if let Some(destination) = destination {
            let mut request = prepared.request;
            request.path = destination.to_path_buf();
            write(&request)?;
            self.document.complete_save(&request);
            FileOutcome::Saved
        } else {
            FileOutcome::Cancelled
        });
        if let Some(action) = prepared.after_save
            && matches!(self.file_outcome, Some(FileOutcome::Saved))
            && !self.document.editor.modified
        {
            self.perform_action(action);
        }
        self.revision = self.revision.saturating_add(1);
        Ok(self.info())
    }
}

#[cfg(test)]
mod save_tests;
#[cfg(test)]
mod tests;
