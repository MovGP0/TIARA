//! Captured Cut and Copy requests. Clipboard access follows final validation.

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use tiara_core::netlist_viewer::ClipboardPayload;

use super::{
    NEXT_OPERATION, NetlistEditorCommand, NetlistEditorInfo, NetlistEditorState, NetlistSelection,
    NetlistSelectionSource,
};

#[derive(Debug)]
pub struct PreparedClipboardWrite {
    session: String,
    revision: u64,
    operation: u64,
    generation: u64,
    source: String,
    file_name: PathBuf,
    selection: NetlistSelection,
    payload: ClipboardPayload,
    read_only: bool,
    kind: ClipboardWrite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardWrite {
    Cut,
    Copy,
}

impl NetlistEditorState {
    /// Refreshes clipboard availability without changing document or revision.
    pub(crate) fn clipboard_status(
        &mut self,
        session: &str,
        revision: u64,
        available: impl FnOnce() -> bool,
    ) -> Result<Option<NetlistEditorInfo>, String> {
        self.validate_operation_session(session, revision)?;
        if self.pending_action.is_some() {
            return Err("Resolve the unsaved netlist question first.".into());
        }
        self.paste_available = Some(available());
        Ok(self.info())
    }

    pub(crate) fn prepare_clipboard_command(
        &mut self,
        session: &str,
        revision: u64,
        command: NetlistEditorCommand,
    ) -> Result<Option<PreparedClipboardWrite>, String> {
        let (source, kind) = match command {
            NetlistEditorCommand::Cut { source } => (source, ClipboardWrite::Cut),
            NetlistEditorCommand::Copy { source } => (source, ClipboardWrite::Copy),
            _ => return Err("This command does not write to the clipboard.".into()),
        };
        self.prepare_clipboard_write(session, revision, source, kind)
    }

    /// Captures a validated source range without changing selection or history.
    /// An empty range performs no clipboard operation.
    pub(crate) fn prepare_clipboard_write(
        &mut self,
        session: &str,
        revision: u64,
        source: NetlistSelectionSource,
        kind: ClipboardWrite,
    ) -> Result<Option<PreparedClipboardWrite>, String> {
        self.validate_operation_session(session, revision)?;
        if self.pending_action.is_some()
            || self.document.reset_generation != source.generation
            || self.document.editor.text != source.text
        {
            return Err("This netlist selection is no longer current.".into());
        }
        let editor = &self.document.editor;
        if editor.read_only && kind == ClipboardWrite::Cut {
            return Err("The netlist source is read-only.".into());
        }
        let selection = source.selection;
        let selected = editor
            .text
            .get(selection.start..selection.end)
            .ok_or("The netlist selection is not a valid UTF-8 source range.")?;
        if selected.is_empty() {
            return Ok(None);
        }
        if selected.contains('\0') {
            return Err("The text clipboard cannot represent NUL in the selected source.".into());
        }
        let operation = NEXT_OPERATION.fetch_add(1, Ordering::Relaxed);
        self.pending_operation = Some(operation);
        Ok(Some(PreparedClipboardWrite {
            session: session.into(),
            revision,
            operation,
            generation: source.generation,
            source: source.text,
            file_name: self.document.file_name.clone(),
            selection,
            payload: ClipboardPayload {
                text: selected.into(),
                selection_mode: editor.selection_mode,
            },
            read_only: editor.read_only,
            kind,
        }))
    }

    /// The caller holds the state lock across output and any requested cut.
    /// Failure preserves the complete document and revision, and permits retry.
    pub(crate) fn finish_clipboard_write(
        &mut self,
        prepared: PreparedClipboardWrite,
        write: impl FnOnce(&ClipboardPayload) -> Result<(), String>,
    ) -> Result<Option<NetlistEditorInfo>, String> {
        if self.session.as_deref() != Some(prepared.session.as_str())
            || self.revision != prepared.revision
            || self.pending_operation != Some(prepared.operation)
            || self.document.reset_generation != prepared.generation
            || self.document.editor.text != prepared.source
            || self.document.file_name != prepared.file_name
            || self.document.editor.read_only != prepared.read_only
            || self.document.editor.selection_mode != prepared.payload.selection_mode
            || self.pending_action.is_some()
            || self.open_ready
        {
            return Err("This netlist clipboard request is no longer current.".into());
        }
        self.pending_operation = None;
        let payload = prepared.payload;
        write(&payload)?;
        if prepared.kind == ClipboardWrite::Cut {
            self.document.editor.set_selection(
                prepared.selection.start..prepared.selection.end,
                payload.selection_mode,
            );
            // The validated payload is already written. Core records one undo
            // entry and caret. Copy leaves every document field unchanged.
            let _ = self.document.editor.cut_selection();
        }
        self.file_outcome = None;
        self.file_error = None;
        self.paste_available = Some(true);
        self.revision = self.revision.saturating_add(1);
        Ok(self.info())
    }

    #[cfg(test)]
    fn prepare_cut(
        &mut self,
        session: &str,
        revision: u64,
        source: NetlistSelectionSource,
    ) -> Result<Option<PreparedClipboardWrite>, String> {
        self.prepare_clipboard_write(session, revision, source, ClipboardWrite::Cut)
    }

    #[cfg(test)]
    fn finish_cut(
        &mut self,
        prepared: PreparedClipboardWrite,
        write: impl FnOnce(&ClipboardPayload) -> Result<(), String>,
    ) -> Result<Option<NetlistEditorInfo>, String> {
        self.finish_clipboard_write(prepared, write)
    }
}

#[cfg(test)]
mod copy_tests;
#[cfg(test)]
mod status_tests;
#[cfg(test)]
mod tests;
