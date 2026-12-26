//! Ownership of the asynchronous toolchain and library folder selectors.

use std::path::PathBuf;

use super::{AnalysisOptionsReply, AnalysisOptionsState, token};

#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Folder {
    Atmel,
    Arduino,
    Library,
}

#[derive(Debug)]
pub struct AtmelFolderRequest {
    session: String,
    request: String,
    pub(crate) initial: PathBuf,
    pub(crate) folder: Folder,
}

impl AnalysisOptionsState {
    /// Prepares main's `FUN_014EF670` folder selection without holding a lock.
    ///
    /// # Errors
    /// Rejects a stale child or a second picker for the same child.
    pub(crate) fn prepare_folder(
        &mut self,
        session: &str,
        folder: Folder,
    ) -> Result<AtmelFolderRequest, String> {
        let child = match folder {
            Folder::Library => self.manager_mut(session)?,
            _ => self.child_mut(session)?,
        };
        if child.atmel_folder.is_some() {
            return Err("Close the folder picker first.".into());
        }
        let request = token("options-folder");
        child.atmel_folder = Some(request.clone());
        child.error = None;
        Ok(AtmelFolderRequest {
            session: child.id.clone(),
            request,
            folder,
            initial: match folder {
                Folder::Atmel => child.dialog.working().atmel_studio_path.clone(),
                Folder::Arduino => child.dialog.working().arduino_path.clone(),
                Folder::Library => PathBuf::new(),
            },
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
            return Err("This folder request is no longer current.".into());
        }
        child.atmel_folder = None;
        match request.folder {
            Folder::Atmel => child.dialog.select_atmel_studio_path(selected),
            Folder::Arduino => {
                child.error = child
                    .dialog
                    .select_arduino_path(selected, &mut super::tools::Discovery)
                    .err()
                    .map(|why| why.to_string());
            }
            Folder::Library => {
                if let Some(path) = selected {
                    child
                        .manager
                        .as_mut()
                        .ok_or("The HDL Library Manager has closed.")?
                        .add(&path);
                }
            }
        }
        Ok(self.reply(help_available, false))
    }
}
