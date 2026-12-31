//! Apply a schematic language overlay to the saved text identities on one sheet.

use super::{Document, Id, Note, Sheet};
use crate::equation_text::TextFormat;
use crate::schematic_file::{self, texts};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use tiara_format_schematic_xml::Schematic;

#[derive(Clone, Debug, Serialize)]
pub struct XmlTextChange {
    id: String,
    before: String,
    after: String,
    #[serde(skip)]
    format: TextFormat,
}

/// Prepared edits are bound to both the visible document and its native source.
#[derive(Debug)]
pub struct XmlTranslation {
    source: Document,
    changes: BTreeMap<Id, XmlTextChange>,
}

fn bindings(document: &Document) -> Result<BTreeMap<String, (&Note, bool)>, String> {
    let notes: BTreeMap<_, _> = document
        .notes()
        .iter()
        .filter(|note| note.native_text.is_some())
        .map(|note| (note.id.number(), note))
        .collect();
    let ids = notes.keys().copied().collect::<BTreeSet<_>>();
    let records = schematic_file::source_records(document, &ids).map_err(|why| why.to_string())?;
    let mut keys = BTreeMap::new();
    for (number, record) in records {
        if let Some((id, formatted)) = texts::translation_key(&record)
            && keys
                .insert(id.clone(), (notes[&number], formatted))
                .is_some()
        {
            return Err(format!("Duplicate text ID '{id}' in the source circuit."));
        }
    }
    Ok(keys)
}

impl XmlTranslation {
    /// Resolve every entry using the active native circuit's text records.
    /// No part of the overlay is applied until the complete match succeeds.
    ///
    /// # Errors
    /// Rejects missing or ambiguous identities, special notes, unsupported
    /// overlays and malformed equation markup.
    pub fn prepare(document: &Document, xml: &Schematic) -> Result<Self, String> {
        if !xml.is_translation() {
            return Err(
                "Choose a text-only XML translation with a source ID on every note.".into(),
            );
        }
        if document.native_source().is_none() {
            return Err(
                "Open the matching native .tsc circuit before importing its XML translation."
                    .into(),
            );
        }
        let mut keys = bindings(document)?;
        let mut changes = BTreeMap::new();
        for entry in xml.texts() {
            let id = entry.id.as_deref().ok_or("Missing source text ID.")?;
            let (note, formatted) = keys.remove(id).ok_or_else(|| {
                format!(
                    "No matching text ID '{id}' on the active circuit. Open the original .tsc file."
                )
            })?;
            if !note.is_editable_text() {
                return Err(format!(
                    "Text ID '{id}' does not refer to an editable text note."
                ));
            }
            // Native paragraph lists have separators between lines. A Delphi
            // string-list XML export also terminates the last paragraph.
            let body = entry.content.strip_suffix('\n').unwrap_or(&entry.content);
            let format = texts::native_format(body, formatted);
            let (after, format) = Sheet::note_source(body.to_owned(), format, true)
                .map_err(|why| format!("Text ID '{id}': {why}"))?;
            if note.text != after {
                changes.insert(
                    note.id,
                    XmlTextChange {
                        id: id.to_owned(),
                        before: note.text.clone(),
                        after,
                        format,
                    },
                );
            }
        }
        Ok(Self {
            source: document.clone(),
            changes,
        })
    }

    /// The exact old and new text to show for confirmation.
    pub fn changes(&self) -> impl ExactSizeIterator<Item = &XmlTextChange> {
        self.changes.values()
    }

    /// Check the source bytes too. Two visually identical sheets can have
    /// different text identities or a different record-to-object mapping.
    #[must_use]
    pub fn is_current(&self, document: &Document) -> bool {
        self.source.same_block(document) && self.source.native_ids() == document.native_ids()
    }

    /// Commit all changes in one undo step, preserving selection and geometry.
    ///
    /// # Errors
    /// A stale source or a failed native save preflight leaves the sheet intact.
    pub fn apply(self, sheet: &mut Sheet) -> Result<(), String> {
        if !self.is_current(sheet.document()) {
            return Err("The source circuit changed. Import the translation again.".into());
        }
        if self.changes.is_empty() {
            return Ok(());
        }
        let mut candidate = sheet.clone();
        let mut changes = self.changes;
        candidate.remember();
        for note in &mut candidate.document.notes {
            if let Some(change) = changes.remove(&note.id) {
                let style = note
                    .native_text
                    .as_mut()
                    .ok_or("Missing native text record.")?;
                style
                    .line_attributes
                    .resize(change.after.split('\n').count(), 0);
                note.text = change.after;
                note.text_format = change.format;
            }
        }
        schematic_file::validate_write(&candidate).map_err(|why| why.to_string())?;
        *sheet = candidate;
        Ok(())
    }
}
