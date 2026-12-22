//! Main's `FUN_015324C0`: a guarded native read followed by one core paste.

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use tiara_core::netlist_viewer::{ClipboardPayload, SelectionMode};

use super::{
    NEXT_OPERATION, NetlistEditorCommand, NetlistEditorInfo, NetlistEditorState, NetlistSelection,
    NetlistSelectionSource,
};

#[derive(Debug)]
pub struct PreparedPaste {
    session: String,
    revision: u64,
    operation: u64,
    generation: u64,
    source: String,
    file_name: PathBuf,
    selection: NetlistSelection,
    selection_mode: SelectionMode,
}

impl NetlistEditorState {
    pub(crate) fn prepare_paste_command(
        &mut self,
        session: &str,
        revision: u64,
        command: NetlistEditorCommand,
    ) -> Result<PreparedPaste, String> {
        let NetlistEditorCommand::Paste { source } = command else {
            return Err("This command does not read clipboard text for Paste.".into());
        };
        self.prepare_paste(session, revision, source)
    }

    pub(crate) fn prepare_paste(
        &mut self,
        session: &str,
        revision: u64,
        source: NetlistSelectionSource,
    ) -> Result<PreparedPaste, String> {
        self.validate_operation_session(session, revision)?;
        if self.pending_action.is_some()
            || self.document.reset_generation != source.generation
            || self.document.editor.text != source.text
        {
            return Err("This netlist selection is no longer current.".into());
        }
        if self.document.editor.read_only {
            return Err("The netlist source is read-only.".into());
        }
        self.document
            .editor
            .text
            .get(source.selection.start..source.selection.end)
            .ok_or("The netlist selection is not a valid UTF-8 source range.")?;
        let operation = NEXT_OPERATION.fetch_add(1, Ordering::Relaxed);
        self.pending_operation = Some(operation);
        Ok(PreparedPaste {
            session: session.into(),
            revision,
            operation,
            generation: source.generation,
            source: source.text,
            file_name: self.document.file_name.clone(),
            selection: source.selection,
            selection_mode: self.document.editor.selection_mode,
        })
    }

    /// The caller holds the state lock during validation, read and replacement.
    /// Unavailable text is a no-op. Present empty text follows core paste.
    #[allow(
        clippy::needless_pass_by_value,
        reason = "Consume the one-shot paste request after completion."
    )]
    pub(crate) fn finish_paste(
        &mut self,
        prepared: PreparedPaste,
        read: impl FnOnce() -> Result<Option<String>, String>,
    ) -> Result<Option<NetlistEditorInfo>, String> {
        if self.session.as_deref() != Some(prepared.session.as_str())
            || self.revision != prepared.revision
            || self.pending_operation != Some(prepared.operation)
            || self.document.reset_generation != prepared.generation
            || self.document.editor.text != prepared.source
            || self.document.file_name != prepared.file_name
            || self.document.editor.read_only
            || self.document.editor.selection_mode != prepared.selection_mode
            || self.pending_action.is_some()
            || self.open_ready
        {
            return Err("This netlist paste request is no longer current.".into());
        }
        self.pending_operation = None;
        let text = read()?;
        self.paste_available = Some(text.is_some());
        if let Some(text) = text {
            self.document.editor.set_selection(
                prepared.selection.start..prepared.selection.end,
                prepared.selection_mode,
            );
            self.document.editor.paste(&ClipboardPayload {
                text,
                selection_mode: SelectionMode::Normal,
            });
        }
        self.file_outcome = None;
        self.file_error = None;
        self.revision = self.revision.saturating_add(1);
        Ok(self.info())
    }
}

#[cfg(test)]
mod tests;
