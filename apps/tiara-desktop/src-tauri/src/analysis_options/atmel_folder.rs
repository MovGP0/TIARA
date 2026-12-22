//! Ownership of the asynchronous Atmel Studio folder selector.

use std::path::PathBuf;

use super::{AnalysisOptionsReply, AnalysisOptionsState, token};

#[derive(Debug)]
pub struct AtmelFolderRequest {
    session: String,
    request: String,
    pub(crate) initial: PathBuf,
}

impl AnalysisOptionsState {
    /// Prepares main's `FUN_014EF670` folder selection without holding a lock.
    ///
    /// # Errors
    /// Rejects a stale child or a second picker for the same child.
    pub(crate) fn prepare_atmel_folder(
        &mut self,
        session: &str,
    ) -> Result<AtmelFolderRequest, String> {
        let child = self.child_mut(session)?;
        let request = token("atmel-folder");
        child.atmel_folder = Some(request.clone());
        child.error = None;
        Ok(AtmelFolderRequest {
            session: session.into(),
            request,
            initial: child.dialog.working().atmel_studio_path.clone(),
        })
    }

    /// Stages the selected folder. Main does not validate this toolchain here.
    /// Cancel keeps the prior path. Only parent acceptance writes preferences.
    ///
    /// # Errors
    /// Rejects results for a replaced child or an already completed request.
    #[allow(
        clippy::needless_pass_by_value,
        reason = "Completion consumes the prepared picker request so it cannot be reused"
    )]
    pub(crate) fn finish_atmel_folder(
        &mut self,
        request: AtmelFolderRequest,
        selected: Option<PathBuf>,
        help_available: bool,
    ) -> Result<AnalysisOptionsReply, String> {
        let child = self.child_session_mut(&request.session)?;
        if child.atmel_folder.as_deref() != Some(request.request.as_str()) {
            return Err("This Atmel Studio folder request is no longer current.".into());
        }
        child.atmel_folder = None;
        child.dialog.select_atmel_studio_path(selected);
        Ok(self.reply(help_available, false))
    }
}
