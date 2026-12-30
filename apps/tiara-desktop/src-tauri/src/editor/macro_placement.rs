//! Macro previews use the same symbol resolution and pin checks as placement.
use super::{Editor, ModelPreview, Snapshot, symbols};
use tiara_circuit::schematic_document::{Document, Point, Sheet};

impl Editor {
    pub(super) fn preview_macro_body(&mut self, body: Document) -> Result<ModelPreview, String> {
        Self::resolve_preview(&mut self.symbols, body)
    }

    pub(super) fn resolve_preview(
        library: &mut tiara_circuit::symbol_library::SymbolLibrary,
        body: Document,
    ) -> Result<ModelPreview, String> {
        let interface = body.macro_interface().ok_or("Missing macro interface.")?;
        let drawing = library
            .drawing_of(&interface.symbol())
            .ok_or("This macro symbol is unavailable.")?;
        let mut sheet = Sheet::default();
        sheet.place_macro(body, drawing.pins, Point::new(0, 0))?;
        let symbol = symbols::project_catalogue(sheet.document(), library)
            .pop()
            .filter(|s| s.available && !s.primitives.is_empty())
            .ok_or("The selected symbol cannot be drawn.")?;
        let part = sheet
            .document()
            .parts()
            .first()
            .cloned()
            .ok_or("Missing macro preview.")?;
        Ok(ModelPreview { part, symbol })
    }

    pub(super) fn place_macro_body(
        &mut self,
        body: Document,
        at: Point,
    ) -> Result<Snapshot, String> {
        if self.native_file {
            return Err("Place this macro on a TIARA draft sheet.".into());
        }
        let preview = self.preview_macro_body(body.clone())?;
        let mut candidate = self.sheet.clone();
        candidate.place_macro(body, preview.part.pins, at)?;
        self.accept_sheet(candidate, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiara_circuit::macro_interface::{Interface, PinBinding, Source};

    #[test]
    fn preview_and_placement_share_the_saved_symbol_and_pins() -> Result<(), String> {
        let mut editor = Editor::default();
        let body = Document::default().with_macro_interface(Interface {
            name: "Amp".into(),
            source: Source::Spice {
                link: None,
                library: "local.cir".into(),
                model: "NonInv".into(),
                defaults: String::new(),
                embedded: None,
            },
            terminals: vec!["out".into(), "in".into()],
            pins: vec![
                PinBinding {
                    name: "IN+".into(),
                    terminal: 1,
                },
                PinBinding {
                    name: "OUT".into(),
                    terminal: 0,
                },
            ],
            library: None,
            device: None,
            layout: None,
        })?;
        let preview = editor.preview_macro_body(body.clone())?;
        assert!(editor.sheet.document().parts().is_empty());
        let snap = editor.place_macro_body(body.clone(), Point::new(4, 5))?;
        assert_eq!(snap.parts[0].pins, preview.part.pins);
        assert!(snap.symbols[0].available);
        assert!(snap.symbols[0].automatic);
        assert_eq!(snap.symbols[0].primitives, preview.symbol.primitives);
        let id = snap.parts[0].id;
        assert_eq!(editor.sheet.document().macro_body(id), Some(&body));
        editor.native_file = true;
        assert!(editor.place_macro_body(body, Point::new(12, 5)).is_err());
        assert_eq!(editor.sheet.document().parts().len(), 1);
        Ok(())
    }
}
