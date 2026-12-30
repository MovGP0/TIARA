use std::fmt;
use std::sync::Arc;

use crate::equation_text::TextFormat;
use crate::schematic_file::{self, Error, texts};
use crate::spice_commands::{CommandRow, complete_commands};

use super::{Id, Note, NoteKind, NotePurpose, Point, Sheet};

#[derive(Debug, Clone, Copy)]
pub enum SpiceTextAction {
    Accept,
    Place { at: Point },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpiceTextChange {
    pub changed: bool,
    pub placed: Option<Id>,
    pub updated: Option<Id>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpiceTextError {
    InvalidAttachment,
    IdentityOverflow,
}

impl fmt::Display for SpiceTextError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidAttachment => "The SPICE command text no longer exists.",
            Self::IdentityOverflow => {
                "No schematic object identity remains for the SPICE command text."
            }
        })
    }
}

impl std::error::Error for SpiceTextError {}

impl Sheet {
    /// Only the visible subtype-4 attachment has a verified native writer.
    /// Unknown text could hide another attachment, so do not add a duplicate.
    #[must_use]
    pub fn supports_native_spice_note(&self) -> bool {
        !self.inside_macro()
            && self.document.native_source().is_some()
            && self.document.opaque_native_text_records() == 0
            && self.document.spice_commands().is_empty()
            && schematic_file::spice_command_text(&self.document).is_ok()
    }

    /// Create or update one native annotation without manufacturing a
    /// separate persistent command list. Execute still uses its own batch.
    ///
    /// # Errors
    /// Rejects ambiguous storage, incomplete rows, lossy conversions and
    /// changes that cannot be read back before modifying the undo history.
    pub fn write_native_spice_note(
        &mut self,
        rows: &[CommandRow],
        action: SpiceTextAction,
    ) -> Result<bool, String> {
        if !self.supports_native_spice_note() {
            return Err(Error::NativeSpiceCommandsUnsupported.to_string());
        }
        let text = native_paragraphs(rows)?;
        let mut candidate = Self::holding(self.document.clone());
        if let Some(id) = self.document.last_spice_command_text() {
            let note = candidate
                .document
                .notes
                .iter_mut()
                .find(|note| note.id == id)
                .ok_or("Missing SPICE command note.")?;
            if note.text == text {
                return Ok(false);
            }
            let attributes = &mut note
                .native_text
                .as_mut()
                .ok_or("Missing native text properties.")?
                .line_attributes;
            let count = text.split('\n').count();
            if count != attributes.len() && attributes.iter().any(|&value| value != 0) {
                return Err(
                    "Cannot change the number of paragraphs with native formatting indices.".into(),
                );
            }
            attributes.resize(count, 0);
            note.text = text;
        } else {
            let SpiceTextAction::Place { at } = action else {
                return Err("Choose Add to schematic to save commands in a native note.".into());
            };
            if candidate.document.next_id == u32::MAX {
                return Err(SpiceTextError::IdentityOverflow.to_string());
            }
            let (record, native) = texts::spice_note(at, &text).map_err(|why| why.to_string())?;
            candidate.load_native_text(at, text, TextFormat::Plain, native);
            let id = candidate
                .document
                .last_spice_command_text()
                .ok_or("Missing SPICE command note.")?;
            candidate
                .document
                .native_paste_records
                .insert(id, Arc::new(record));
        }
        candidate.document.modified = true;
        schematic_file::validate_write(&candidate).map_err(|why| why.to_string())?;
        self.accept_edit(candidate.document);
        Ok(true)
    }

    /// Rebuilds the circuit command list and applies any text change in one
    /// undo step. This follows `FUN_01472630` and `FUN_014727e0`: incomplete
    /// rows are omitted, and empty commands clear the list but retain text.
    /// Syntax checking and Execute dispatch belong to the caller.
    ///
    /// # Errors
    /// Invalid attachments and exhausted identities change no document state.
    /// Native owners must preflight a candidate before publishing it.
    pub fn edit_spice_commands(
        &mut self,
        rows: &[CommandRow],
        attached: Option<Id>,
        action: SpiceTextAction,
    ) -> Result<SpiceTextChange, SpiceTextError> {
        if attached.is_some_and(|id| {
            !self
                .document
                .notes
                .iter()
                .any(|note| note.id == id && note.is_spice_command_text())
        }) {
            return Err(SpiceTextError::InvalidAttachment);
        }
        let commands = complete_commands(rows);
        let mut candidate = self.document.clone();
        candidate.spice_commands.clone_from(&commands);
        let mut placed = None;
        let mut updated = None;
        if !commands.is_empty() {
            if let Some(id) = attached {
                let note = candidate
                    .notes
                    .iter_mut()
                    .find(|note| note.id == id)
                    .ok_or(SpiceTextError::InvalidAttachment)?;
                note.text = commands.join("\n");
                updated = Some(id);
            } else if let SpiceTextAction::Place { at } = action {
                candidate.next_id = candidate
                    .next_id
                    .checked_add(1)
                    .ok_or(SpiceTextError::IdentityOverflow)?;
                let id = Id(candidate.next_id);
                candidate.notes.push(Note {
                    marker: None,
                    native_text: None,
                    appearance: None,
                    rounded_native_terminals: false,
                    native_caption_absent: false,
                    id,
                    kind: NoteKind::Text,
                    purpose: NotePurpose::SpiceCommands,
                    text_format: crate::equation_text::TextFormat::Plain,
                    at,
                    text: commands.join("\n"),
                });
                placed = Some(id);
            }
        }
        let changed = !self.document.same_contents(&candidate);
        if changed {
            self.accept_edit(candidate);
        }
        Ok(SpiceTextChange {
            changed,
            placed,
            updated,
        })
    }
}

fn native_paragraphs(rows: &[CommandRow]) -> Result<String, String> {
    let mut paragraphs = Vec::new();
    for row in rows {
        if row.command.is_empty() && row.value.is_empty() {
            continue;
        }
        if row.command.trim().is_empty()
            || row.value.trim().is_empty()
            || row.command.contains(char::is_whitespace)
            || row.command.contains('\0')
            || row.value.contains(['\n', '\r', '\0'])
        {
            return Err(
                "Enter a command and a single-line value for each native paragraph.".into(),
            );
        }
        paragraphs.push(format!("{} {}", row.command, row.value));
    }
    if paragraphs.is_empty() {
        return Err("Enter a complete command before saving a native note.".into());
    }
    Ok(paragraphs.join("\n"))
}

#[cfg(test)]
#[path = "schematic_spice_commands_tests.rs"]
mod tests;
