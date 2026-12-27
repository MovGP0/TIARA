use std::fmt;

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
            self.remember();
            candidate.modified = true;
            self.document = candidate;
        }
        Ok(SpiceTextChange {
            changed,
            placed,
            updated,
        })
    }
}

#[cfg(test)]
#[path = "schematic_spice_commands_tests.rs"]
mod tests;
