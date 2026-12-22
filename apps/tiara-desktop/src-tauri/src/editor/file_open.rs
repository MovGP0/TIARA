use std::path::Path;

use super::{Editor, Snapshot, context::DocumentContext};

#[derive(Debug)]
pub struct PreparedFileOpen {
    context: DocumentContext,
}

impl Editor {
    /// Captures the document before an unsaved-work question or file picker.
    #[must_use]
    pub fn prepare_file_open(&self) -> PreparedFileOpen {
        PreparedFileOpen {
            context: DocumentContext::capture(self),
        }
    }

    /// Opens the chosen circuit only for the document that started the action.
    /// # Errors
    /// Refuses stale document/scope state and propagates the atomic file loader's
    /// read/format errors. Cancellation returns the current snapshot unchanged.
    pub fn finish_file_open(
        &mut self,
        prepared: &PreparedFileOpen,
        destination: Option<&Path>,
    ) -> Result<Snapshot, String> {
        let Some(destination) = destination else {
            return Ok(self.snapshot());
        };
        if !prepared.context.is_current(self) {
            return Err(
                "The circuit or scope changed while Open was active. Start Open again.".into(),
            );
        }
        self.open(destination)
    }
}

#[cfg(feature = "desktop")]
#[must_use]
pub fn examples_folder() -> Option<std::path::PathBuf> {
    let explicit = std::env::var_os("TIARA_EXAMPLES").map(std::path::PathBuf::from);
    let installation = std::env::var_os("TIARA_TINA_HOME").map(std::path::PathBuf::from);
    let executable = std::env::current_exe().ok();
    examples_folder_from(
        explicit.as_deref(),
        executable.as_deref(),
        installation.as_deref(),
    )
}

#[cfg(any(feature = "desktop", test))]
fn examples_folder_from(
    explicit: Option<&Path>,
    executable: Option<&Path>,
    installation: Option<&Path>,
) -> Option<std::path::PathBuf> {
    if let Some(explicit) = explicit {
        return explicit.is_dir().then(|| explicit.to_path_buf());
    }
    executable
        .and_then(Path::parent)
        .map(|parent| parent.join("Examples"))
        .into_iter()
        .chain(installation.map(|folder| folder.join("Examples")))
        .find(|folder| folder.is_dir())
}

#[cfg(test)]
#[path = "file_open_tests.rs"]
mod tests;
