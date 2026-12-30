//! An approved exit remembers paths. Reopen each through the normal circuit loader.
use super::{Snapshot, Workspace};
use tiara_core::editor_settings::SavedWorkspace;

#[cfg(test)]
#[path = "resume_tests.rs"]
mod tests;

impl Workspace {
    pub(crate) fn saved_circuits(&self) -> Option<SavedWorkspace> {
        let mut saved = SavedWorkspace::default();
        for (index, tab) in self.open.iter().enumerate() {
            let Some(path) = tab.editor.path.as_deref() else {
                continue;
            };
            let Ok(path) = std::path::absolute(path) else {
                continue;
            };
            if path.to_str().is_none() {
                // A non-Unicode path cannot round-trip in the JSON file.
                continue;
            }
            if index == self.active {
                saved.active = Some(saved.files.len());
            }
            saved.files.push(path);
        }
        (!saved.files.is_empty()).then_some(saved)
    }

    /// Called once, after the new workspace has received its editor preferences.
    pub(crate) fn restore_circuits(&mut self, saved: &SavedWorkspace) {
        let mut active = None;
        let mut skipped = Vec::new();
        for (index, path) in saved.files.iter().enumerate() {
            if !path.is_absolute() || !path.is_file() || self.open(path).is_err() {
                skipped.push(path.file_name().unwrap_or_default().to_string_lossy());
            } else if saved.active == Some(index) {
                active = Some(self.active);
            }
        }
        // Open reuses the blank startup document and deduplicates aliases. Keep
        // the first available circuit active if the previous one is unavailable.
        self.active = active.unwrap_or(0);
        if !skipped.is_empty() {
            self.startup_notice = Some(format!("Could not reopen {}.", skipped.join(", ")));
        }
    }

    pub(crate) fn initial_snapshot(&mut self) -> Snapshot {
        let mut snapshot = self.snapshot();
        if let Some(message) = self.startup_notice.take() {
            snapshot.notices.push(message);
        }
        snapshot
    }
}
