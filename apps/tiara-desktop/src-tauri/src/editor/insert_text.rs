//! Text entry for main's `mnText` -> `menu_insert_text` flow.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_circuit::schematic_document::{Id, NoteKind, Point, Sheet, TextAppearance};
use tiara_text::equation_text::TextFormat;

use super::{Editor, Snapshot, Workspace, context::DocumentContext};

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);
const MAX_TEXT_BYTES: usize = 65_536;

pub(super) fn place_note(
    sheet: &mut Sheet,
    kind: NoteKind,
    at: Point,
    native: bool,
) -> Result<(), String> {
    if kind != NoteKind::Text {
        return Err("An analysis marker requires two terminals".into());
    }
    if native {
        sheet
            .write_native_text(kind.default_text().into(), at, TextFormat::Plain)
            .map_err(|error| error.to_string())?;
    } else {
        sheet.write(kind, at);
    }
    Ok(())
}

#[cfg(any(feature = "desktop", test))]
mod clipboard;
#[cfg(any(feature = "desktop", test))]
mod files;
#[cfg(feature = "desktop")]
pub use files::EquationFileDialog;
#[cfg(any(feature = "desktop", test))]
mod help;
#[cfg(any(feature = "desktop", test))]
mod preview;
#[cfg(any(feature = "desktop", test))]
mod python;
#[cfg(any(feature = "desktop", test))]
mod save;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent host and document capabilities in the IPC response"
)]
pub struct TextInsertionInfo {
    pub session: String,
    pub at: Point,
    pub help_available: bool,
    pub clipboard_available: bool,
    pub file_dialogs_available: bool,
    pub appearance: TextAppearance,
    pub popup_available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub existing: Option<TextEntry>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextEntry {
    body: String,
    text_format: TextFormat,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum TextInsertionAction {
    Accept {
        body: String,
    },
    AcceptEquation {
        body: String,
    },
    AcceptStyled {
        body: String,
        format: TextFormat,
        appearance: TextAppearance,
    },
    Cancel,
}

#[derive(Debug)]
pub(super) struct Session {
    token: String,
    context: DocumentContext,
    at: Point,
    note: Option<Id>,
    native_file: bool,
    #[cfg(any(feature = "desktop", test))]
    file_save: Option<save::PendingTextSave>,
}

impl Editor {
    /// Entry precedes document mutation, as in main's `insert_text_object`.
    /// # Errors
    /// Refuses an outdated circuit or scope owner.
    pub fn open_insert_text(
        &mut self,
        owner: &str,
        at: Point,
    ) -> Result<TextInsertionInfo, String> {
        if owner != self.interactive_owner() {
            return Err("The circuit or scope changed. Select Text again.".into());
        }
        let appearance = if self.native_file {
            TextAppearance::native_default()
        } else {
            TextAppearance::default()
        };
        Ok(self.begin_text_entry(at, None, appearance, true))
    }

    /// Open an ordinary note in the same memo used for insertion.
    /// # Errors
    /// Refuses an outdated owner or a note without an editable text body.
    pub fn open_edit_text(&mut self, owner: &str, id: u32) -> Result<TextInsertionInfo, String> {
        if owner != self.interactive_owner() {
            return Err("The circuit or scope changed. Select the text again.".into());
        }
        let note = self
            .sheet
            .document()
            .notes()
            .iter()
            .find(|note| {
                note.id.number() == id
                    && note.is_editable_text()
                    && (!self.native_file || note.native_text.is_some())
            })
            .ok_or("The selected object has no editable text body.")?;
        let at = note.at;
        let existing = TextEntry {
            body: note.text.clone(),
            text_format: note.text_format,
        };
        Ok(self.begin_text_entry(
            at,
            Some((note.id, existing)),
            note.text_appearance(),
            note.supports_popup_text(),
        ))
    }

    fn begin_text_entry(
        &mut self,
        at: Point,
        existing: Option<(Id, TextEntry)>,
        appearance: TextAppearance,
        popup_available: bool,
    ) -> TextInsertionInfo {
        let token = format!("text-{}", NEXT_SESSION.fetch_add(1, Ordering::Relaxed));
        self.insert_text = Some(Session {
            token: token.clone(),
            context: DocumentContext::capture(self),
            at,
            note: existing.as_ref().map(|(id, _)| *id),
            native_file: self.native_file,
            #[cfg(any(feature = "desktop", test))]
            file_save: None,
        });
        TextInsertionInfo {
            session: token,
            at,
            help_available: false,
            clipboard_available: false,
            file_dialogs_available: false,
            appearance,
            popup_available,
            existing: existing.map(|(_, entry)| entry),
        }
    }

    /// # Errors
    /// Rejects stale entry, unsupported native storage and invalid source.
    /// Cancel closes only its own session and does not change the sheet.
    pub fn change_insert_text(
        &mut self,
        token: &str,
        action: TextInsertionAction,
    ) -> Result<Option<Snapshot>, String> {
        let (body, format, style) = match action {
            TextInsertionAction::Accept { body } => (body, TextFormat::Plain, None),
            TextInsertionAction::AcceptEquation { body } => (body, TextFormat::Tina, None),
            TextInsertionAction::AcceptStyled {
                body,
                format,
                appearance,
            } => (body, format, Some(appearance)),
            TextInsertionAction::Cancel => {
                self.text_session(token)?;
                self.insert_text = None;
                return Ok(None);
            }
        };
        let session = self.current_text_session(token)?;
        validate_entry_text(&body)?;
        if format == TextFormat::Tina {
            let content =
                tiara_text::equation_text::parse(&body).map_err(|error| error.to_string())?;
            crate::symbol_font::validate(&content)?;
        }
        let mut candidate = self.sheet.clone();
        if let Some(appearance) = style {
            if let Some(id) = session.note {
                candidate
                    .replace_styled_text(id, body, format, appearance)
                    .map_err(|error| error.to_string())?;
            } else {
                candidate
                    .write_styled_text(body, session.at, format, session.native_file, appearance)
                    .map_err(|error| error.to_string())?;
            }
        } else if let Some(id) = session.note {
            candidate
                .replace_text(id, body, format)
                .map_err(|error| error.to_string())?;
        } else if session.native_file {
            candidate
                .write_native_text(body, session.at, format)
                .map_err(|error| error.to_string())?;
        } else if format == TextFormat::Tina {
            candidate
                .write_equation_text(body, session.at)
                .map_err(|error| error.to_string())?;
        } else {
            candidate.write_text(body, session.at);
        }
        let snapshot = self.accept_sheet(candidate, false)?;
        self.insert_text = None;
        Ok(Some(snapshot))
    }

    fn text_session(&self, token: &str) -> Result<&Session, String> {
        self.insert_text
            .as_ref()
            .filter(|session| session.token == token)
            .ok_or_else(|| "This text entry session is no longer active.".into())
    }

    fn current_text_session(&self, token: &str) -> Result<&Session, String> {
        let session = self.text_session(token)?;
        if !session.context.is_current(self) {
            return Err("The circuit or scope changed. Close and reopen Text.".into());
        }
        if self.native_file != session.native_file {
            return Err("The Native TSC storage format changed. Close and reopen Text.".into());
        }
        Ok(session)
    }
}

fn validate_entry_text(body: &str) -> Result<(), String> {
    if body.len() > MAX_TEXT_BYTES {
        return Err("Text must contain at most 65,536 UTF-8 bytes.".into());
    }
    if body
        .chars()
        .any(|value| value.is_control() && !matches!(value, '\t' | '\r' | '\n'))
    {
        return Err("Text contains an unsupported control character.".into());
    }
    Ok(())
}

impl Workspace {
    /// # Errors
    /// The active editor must own the entry token and its captured scope.
    pub fn change_insert_text(
        &mut self,
        token: &str,
        action: TextInsertionAction,
    ) -> Result<Option<Snapshot>, String> {
        let document = self.active_mut().change_insert_text(token, action)?;
        Ok(document.map(|snapshot| self.decorate(snapshot)))
    }
}

#[cfg(test)]
mod fraction_tests;
#[cfg(test)]
mod symbol_tests;
#[cfg(test)]
mod tests;
