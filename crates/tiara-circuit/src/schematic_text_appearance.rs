//! The memo owns a staged appearance. The sheet accepts content and style together.
use super::{
    Arc, Document, Id, NativeText, Note, NoteKind, NotePurpose, Point, SchematicError, Sheet,
    TextFormat, texts,
};
use serde::{Deserialize, Serialize};
use tiara_formats::windows_1252::ansi_byte;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextBorder {
    #[default]
    None,
    Solid,
    Dotted,
}

/// Dialog order: exponent size and overlap, index size and overlap,
/// numerator/denominator distance, and special overlap.
pub(super) const fn native_ratios() -> [u16; 6] {
    [75, 50, 75, 50, 30, 50]
}

/// Font colours use the same low-byte-red encoding as the schematic renderer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextProperties {
    pub font_family: String,
    pub font_size: u32,
    pub font_color: u32,
    pub font_style: u32,
    pub ratios: [u16; 6],
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextAppearance {
    pub border: TextBorder,
    pub background: Option<u32>,
    pub popup: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub properties: Option<TextProperties>,
}

impl TextAppearance {
    #[must_use]
    pub fn native_default() -> Self {
        Self {
            border: TextBorder::Solid,
            background: Some(0x00ff_ffff),
            popup: false,
            properties: Some(TextProperties {
                font_family: "Arial".into(),
                font_size: 8,
                font_color: 0x00ff_0000,
                font_style: 0,
                ratios: native_ratios(),
            }),
        }
    }

    pub(crate) fn validate(&self, native: Option<&NativeText>) -> Result<(), SchematicError> {
        let invalid = |why: &str| SchematicError::Corrupt(why.into());
        if self.popup && native.is_some_and(|text| !text.supports_popup) {
            return Err(invalid(
                "This legacy TSC text record has no popup mode field.",
            ));
        }
        // An existing native object can carry a system colour or an unusual
        // font. Leave unchanged settings intact when editing other fields.
        if self.background.is_some_and(|color| color > 0x00ff_ffff)
            && native.is_none_or(|text| text.background != self.background)
        {
            return Err(invalid("The background needs a 24-bit colour."));
        }
        let Some(p) = &self.properties else {
            return Ok(());
        };
        if native.is_none_or(|text| text.font_family != p.font_family) {
            if p.font_family.trim().is_empty()
                || p.font_family.chars().count() > 254
                || p.font_family.chars().any(char::is_control)
            {
                return Err(invalid("Enter a font family of 1 to 254 characters."));
            }
            if native.is_some() && !p.font_family.chars().all(|c| ansi_byte(c).is_some()) {
                return Err(invalid(
                    "This TSC font name cannot be encoded in Windows-1252.",
                ));
            }
        }
        if !(1..=512).contains(&p.font_size)
            && native.is_none_or(|text| text.font_size != p.font_size)
        {
            return Err(invalid("Font size must be 1 to 512 points."));
        }
        if p.font_color > 0x00ff_ffff && native.is_none_or(|text| text.font_color != p.font_color) {
            return Err(invalid("The text needs a 24-bit colour."));
        }
        if p.font_style > 15 && native.is_none_or(|text| text.font_style != p.font_style) {
            return Err(invalid("Unknown font style flags."));
        }
        for (index, value) in p.ratios.iter().enumerate() {
            if (*value > 500 || (*value == 0 && matches!(index, 0 | 2)))
                && native.is_none_or(|text| text.ratios[index] != *value)
            {
                return Err(invalid(
                    "Layout percentages must be 0 to 500 with positive script sizes.",
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn apply(self, native: &mut NativeText) {
        native.mode = if self.popup { 3 } else { 0 };
        native.border = self.border != TextBorder::None;
        native.border_style = self.border;
        native.background = self.background;
        if let Some(style) = self.properties {
            native.font_family = style.font_family;
            native.font_size = style.font_size;
            native.font_color = style.font_color;
            native.font_style = style.font_style;
            native.ratios = style.ratios;
        }
    }

    fn draft(self) -> Option<Self> {
        (self != Self::default()).then_some(self)
    }
}

impl Note {
    /// A legacy TSC object has no byte for the popup choice.
    #[must_use]
    pub fn supports_popup_text(&self) -> bool {
        self.is_editable_text()
            && self
                .native_text
                .as_ref()
                .is_none_or(|text| text.supports_popup)
    }

    #[must_use]
    pub fn text_appearance(&self) -> TextAppearance {
        let Some(native) = &self.native_text else {
            return self.appearance.clone().unwrap_or_default();
        };
        TextAppearance {
            border: if native.border && native.border_style == TextBorder::None {
                TextBorder::Solid
            } else {
                native.border_style
            },
            background: native.background,
            popup: native.mode == 3,
            properties: Some(TextProperties {
                font_family: native.font_family.clone(),
                font_size: native.font_size,
                font_color: native.font_color,
                font_style: native.font_style,
                ratios: native.ratios,
            }),
        }
    }
}

impl Document {
    /// Guard the draft codec against conflicting or invalid note metadata.
    #[must_use]
    pub fn valid_text_appearances(&self) -> bool {
        self.notes.iter().all(|note| {
            if note.purpose == NotePurpose::PythonScript
                && (!note.is_python_script()
                    || note.marker.is_some()
                    || !note.text_format.is_plain()
                    || note
                        .native_text
                        .as_ref()
                        .is_some_and(|text| text.mode != texts::PYTHON_SCRIPT))
            {
                return false;
            }
            note.appearance.as_ref().is_none_or(|style| {
                note.native_text.is_none()
                    && (note.is_editable_text() || (note.is_python_script() && !style.popup))
                    && style.validate(None).is_ok()
            })
        }) && self.macro_bodies.values().all(Self::valid_text_appearances)
    }
}

impl Sheet {
    /// Place the Python Shell source as literal, non-executing schematic text.
    /// # Errors
    /// Rejects invalid styles, unsupported native coordinates or missing identities
    /// before recording any edit.
    pub fn write_python_script(
        &mut self,
        text: String,
        at: Point,
        native: bool,
        appearance: TextAppearance,
    ) -> Result<Id, SchematicError> {
        if appearance.popup {
            return Err(SchematicError::Corrupt(
                "Python source cannot use popup text mode.".into(),
            ));
        }
        self.insert_styled_note(
            text,
            at,
            TextFormat::Plain,
            native,
            appearance,
            NotePurpose::PythonScript,
        )
    }

    /// Insert an ordinary text note in one undo step.
    /// # Errors
    /// Malformed text or invalid appearance leaves the sheet unchanged.
    pub fn write_styled_text(
        &mut self,
        text: String,
        at: Point,
        format: TextFormat,
        native: bool,
        appearance: TextAppearance,
    ) -> Result<Id, SchematicError> {
        self.insert_styled_note(text, at, format, native, appearance, NotePurpose::Plain)
    }

    fn insert_styled_note(
        &mut self,
        text: String,
        at: Point,
        format: TextFormat,
        native: bool,
        appearance: TextAppearance,
        purpose: NotePurpose,
    ) -> Result<Id, SchematicError> {
        if self.document.next_id == u32::MAX {
            return Err(SchematicError::Corrupt(
                "No schematic text identity remains.".into(),
            ));
        }
        let (text, format) = Self::note_source(text, format, native)?;
        let (draft, object) = if native && purpose == NotePurpose::PythonScript {
            (None, Some(texts::python_script(at, &text, appearance)?))
        } else if native {
            let (record, mut style) = texts::create(at, &text, format)?;
            appearance.validate(Some(&style))?;
            appearance.apply(&mut style);
            (None, Some((record, style)))
        } else {
            appearance.validate(None)?;
            (appearance.draft(), None)
        };
        let id = self.add_note(NoteKind::Text, at, text, format);
        if let Some(note) = self.document.notes.last_mut() {
            note.purpose = purpose;
            note.appearance = draft;
            if let Some((record, style)) = object {
                note.native_text = Some(style);
                self.document
                    .native_paste_records
                    .insert(id, Arc::new(record));
            }
        }
        Ok(id)
    }

    /// Commit the memo and its staged text settings together.
    /// # Errors
    /// Rejects an invalid style, invalid source, marker or special-purpose note.
    pub fn replace_styled_text(
        &mut self,
        id: Id,
        text: String,
        format: TextFormat,
        appearance: TextAppearance,
    ) -> Result<(), SchematicError> {
        self.replace_ordinary_text(id, text, format, Some(appearance))
    }

    pub(super) fn replace_ordinary_text(
        &mut self,
        id: Id,
        text: String,
        format: TextFormat,
        appearance: Option<TextAppearance>,
    ) -> Result<(), SchematicError> {
        let index = self
            .document
            .notes
            .iter()
            .position(|note| note.id == id && note.is_editable_text())
            .ok_or(SchematicError::NativeWriteUnsupported)?;
        self.replace_note_body(index, text, format, appearance)
    }

    /// Edit a Python note without changing the note identity, placement or subtype.
    /// # Errors
    /// Refuses other types of notes, invalid properties and popup text.
    pub fn replace_python_script(
        &mut self,
        id: Id,
        text: String,
        appearance: TextAppearance,
    ) -> Result<(), SchematicError> {
        let index = self
            .document
            .notes
            .iter()
            .position(|note| note.id == id && note.is_python_script() && !appearance.popup)
            .ok_or(SchematicError::NativeWriteUnsupported)?;
        self.replace_note_body(index, text, TextFormat::Plain, Some(appearance))
    }

    fn replace_note_body(
        &mut self,
        index: usize,
        text: String,
        format: TextFormat,
        appearance: Option<TextAppearance>,
    ) -> Result<(), SchematicError> {
        let mut next = self.document.notes[index].clone();
        let id = next.id;
        let (text, format) = Self::note_source(text, format, next.native_text.is_some())?;
        if let Some(style) = appearance {
            style.validate(next.native_text.as_ref())?;
            if let Some(native) = &mut next.native_text {
                style.apply(native);
                if next.purpose == NotePurpose::PythonScript {
                    native.mode = texts::PYTHON_SCRIPT;
                }
            } else {
                next.appearance = style.draft();
            }
        }
        if text != next.text
            && let Some(native) = &mut next.native_text
        {
            native.line_attributes.resize(text.split('\n').count(), 0);
        }
        next.text = text;
        next.text_format = format;
        if next != self.document.notes[index] {
            self.remember();
            self.document.notes[index] = next;
            self.select(id, false);
        }
        Ok(())
    }
}
