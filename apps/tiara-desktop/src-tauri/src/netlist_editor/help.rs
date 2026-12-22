//! Main's `MINetlistEditorClick` routes to the installed context topic.

use tiara_core::netlist_editor::HELP_CONTEXT_ID;

use super::{NetlistEditorCommand, NetlistEditorInfo, NetlistEditorState};

impl NetlistEditorState {
    pub(crate) fn set_help_available(&mut self, available: bool) -> Option<NetlistEditorInfo> {
        self.help_available = available;
        self.info()
    }

    /// The native adapter keeps the state lock through validation and dispatch.
    pub(crate) fn show_help(
        &mut self,
        session: &str,
        revision: u64,
        command: &NetlistEditorCommand,
        show: impl FnOnce(u32) -> Result<(), String>,
    ) -> Result<Option<NetlistEditorInfo>, String> {
        if !matches!(command, NetlistEditorCommand::Help) {
            return Err("This command does not open Netlist Editor help.".into());
        }
        self.validate_operation_session(session, revision)?;
        if self.pending_action.is_some() {
            return Err("Resolve the unsaved netlist question first.".into());
        }
        if !self.help_available {
            return Err("No installed Netlist Editor help file was found.".into());
        }
        show(HELP_CONTEXT_ID)?;
        self.file_outcome = None;
        self.file_error = None;
        self.revision = self.revision.saturating_add(1);
        Ok(self.info())
    }
}

#[cfg(test)]
mod tests;
