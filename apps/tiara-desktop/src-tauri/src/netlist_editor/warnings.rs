//! Recovered Show Warnings changes display state, not compiler state.

use super::{NetlistEditorCommand, NetlistEditorInfo, NetlistEditorState, WarningVisibility};

impl NetlistEditorState {
    /// Restore the retained display choice when a window opens.
    pub(crate) const fn restore_warnings(&mut self, visible: bool) {
        self.warnings = if visible {
            WarningVisibility::Visible
        } else {
            WarningVisibility::Hidden
        };
    }

    /// Reimplements `FUN_01533ba0`; store only an accepted, owned display change.
    pub(crate) fn toggle_warnings(
        &mut self,
        session: &str,
        revision: u64,
        command: &NetlistEditorCommand,
        store: impl FnOnce(bool),
    ) -> Result<Option<NetlistEditorInfo>, String> {
        if !matches!(command, NetlistEditorCommand::ToggleWarnings) {
            return Err("This command does not change Netlist Editor warning visibility.".into());
        }
        self.validate_operation_session(session, revision)?;
        if self.pending_action.is_some() {
            return Err("Resolve the unsaved netlist question first.".into());
        }
        self.warnings = self.warnings.toggled();
        store(self.warnings == WarningVisibility::Visible);
        self.file_outcome = None;
        self.file_error = None;
        self.revision = self.revision.saturating_add(1);
        Ok(self.info())
    }
}

#[cfg(test)]
mod tests;
