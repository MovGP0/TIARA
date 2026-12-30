//! Place the shell's editor contents on the sheet without running them.

use super::{Editor, Point, Snapshot, TextAppearance, validate_entry_text};
use tiara_circuit::schematic_document::Note;
use tiara_core::python_shell::{FontSettings, PlaceRequest, PythonMode, prepare_place};

impl Editor {
    pub(crate) fn python_script(&self, id: u32) -> Option<&Note> {
        self.sheet
            .document()
            .notes()
            .iter()
            .find(|note| note.id.number() == id && note.is_python_script())
    }

    pub(crate) fn replace_python_script(
        &mut self,
        id: u32,
        source: &str,
        font: &FontSettings,
    ) -> Result<Snapshot, String> {
        let note = self
            .python_script(id)
            .ok_or("The Python script no longer exists.")?;
        let (text, appearance) = prepare_script(source, font, note.text_appearance())?;
        let mut candidate = self.sheet.clone();
        candidate
            .replace_python_script(note.id, text, appearance)
            .map_err(|why| why.to_string())?;
        self.accept_sheet(candidate, false)
    }

    pub(crate) fn place_python_script(
        &mut self,
        source: &str,
        at: Point,
        font: &FontSettings,
    ) -> Result<Snapshot, String> {
        let (text, appearance) = prepare_script(source, font, TextAppearance::native_default())?;
        let mut candidate = self.sheet.clone();
        candidate
            .write_python_script(text, at, self.native_file, appearance)
            .map_err(|why| why.to_string())?;
        self.accept_sheet(candidate, false)
    }
}

fn prepare_script(
    source: &str,
    font: &FontSettings,
    mut appearance: TextAppearance,
) -> Result<(String, TextAppearance), String> {
    validate_entry_text(source)?;
    let PlaceRequest::SchematicText {
        text,
        subtype: 7,
        font,
    } = prepare_place(PythonMode::Normal, source, font, false).request
    else {
        return Err("The Python Shell did not supply schematic script text.".into());
    };
    // The shell editor uses CSS pixels and schematic text stores whole points.
    let points = (font.size * 0.75).round();
    if !(1.0..=512.0).contains(&points) {
        return Err("The Python font must fit the schematic range of 1 to 512 points.".into());
    }
    if appearance.properties.is_none() {
        appearance.properties = TextAppearance::native_default().properties;
    }
    let properties = appearance
        .properties
        .as_mut()
        .ok_or("Missing schematic font.")?;
    properties.font_family = font.family;
    properties.font_style =
        (properties.font_style & !3) | u32::from(font.bold) | (u32::from(font.italic) << 1);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Rounded to whole points and checked against the schematic range"
    )]
    let size = points as u32;
    properties.font_size = size;
    Ok((text, appearance))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiara_circuit::{schematic_document::Sheet, schematic_file};

    #[test]
    fn python_placement_keeps_literal_source_and_font_across_undo_and_save()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let source = "# Ω\nprint(r'\\f(1,2)')\n# Hide from here\nraise SystemExit(1)\n";
        let font = FontSettings {
            family: "Consolas".into(),
            size: 16.,
            bold: true,
            italic: true,
        };
        let at = Point::new(6, 8);
        for native in [false, true] {
            let path = dir
                .path()
                .join(if native { "example.tsc" } else { "example.tsm" });
            let mut editor = Editor::default();
            if native {
                schematic_file::write(&path, &mut Sheet::default())?;
                editor.open(&path)?;
            }
            let placed = editor.place_python_script(source, at, &font)?;
            let note = &placed.notes[0];
            assert!(note.is_python_script());
            assert!(!note.is_editable_text());
            assert_eq!(note.literal_display_text(), source);
            assert_eq!(note.at, at);
            assert_eq!(
                note.native_text.as_ref().map(|text| text.mode),
                native.then_some(7)
            );
            let style = note
                .text_appearance()
                .properties
                .ok_or("Missing script font")?;
            assert_eq!(style.font_family, font.family);
            assert_eq!(style.font_size, 12);
            assert_eq!(style.font_style, 3);
            assert_eq!(placed.selected, [note.id.number()]);
            assert!(placed.modified);
            editor.sheet.undo();
            assert!(editor.sheet.document().notes().is_empty());
            editor.sheet.redo();
            assert_eq!(editor.sheet.document().notes(), placed.notes);
            editor.save(&path)?;
            let restored = editor.open(&path)?;
            assert_eq!(restored.notes, placed.notes);
            let id = note.id.number();
            assert_eq!(editor.python_script(id), Some(note));
            let changed = FontSettings {
                family: "Courier New".into(),
                size: 20.,
                italic: false,
                ..font.clone()
            };
            let edited = editor.replace_python_script(id, "print('new')", &changed)?;
            let updated = &edited.notes[0];
            assert_eq!(updated.id, note.id);
            assert_eq!(updated.at, at);
            let properties = updated.text_appearance().properties.ok_or("Missing font")?;
            assert_eq!(properties.font_family, changed.family);
            assert_eq!(properties.font_size, 15);
            assert_eq!(properties.font_style, 1);
            assert_eq!(properties.font_color, style.font_color);
            assert!(updated.is_python_script());
            assert_eq!(updated.text, "print('new')");
            editor.sheet.undo();
            assert_eq!(editor.sheet.document().notes(), restored.notes);
            editor.sheet.redo();
            editor.save(&path)?;
            assert_eq!(editor.open(&path)?.notes, edited.notes);
        }
        Ok(())
    }

    #[test]
    fn invalid_python_text_or_font_does_not_change_the_sheet() -> Result<(), String> {
        let mut editor = Editor::default();
        let mut font = FontSettings::default();
        let at = Point::new(2, 4);
        let ordinary = editor.sheet.write_text("ordinary".into(), at);
        let before = serde_json::to_value(editor.snapshot()).map_err(|why| why.to_string())?;
        assert!(editor.python_script(ordinary.number()).is_none());
        assert!(
            editor
                .replace_python_script(ordinary.number(), "print(2)", &font)
                .is_err()
        );
        assert!(editor.place_python_script("bad\0text", at, &font).is_err());
        assert!(
            editor
                .place_python_script(&"Ω".repeat(32_769), at, &font)
                .is_err()
        );
        font.size = f32::NAN;
        assert!(editor.place_python_script("print(1)", at, &font).is_err());
        assert_eq!(
            serde_json::to_value(editor.snapshot()).map_err(|why| why.to_string())?,
            before
        );
        Ok(())
    }
}
