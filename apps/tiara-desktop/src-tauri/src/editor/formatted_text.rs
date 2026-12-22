use serde::Serialize;
use tiara_circuit::schematic_document::Document;
use tiara_text::equation_text::{self, EquationText, TextFormat};

#[cfg(any(feature = "desktop", test))]
pub(super) mod links;

#[derive(Debug, Serialize)]
pub struct FormattedNote {
    pub id: u32,
    pub content: EquationText,
}

#[derive(Default)]
pub(super) struct Projection {
    pub notes: Vec<FormattedNote>,
    pub notices: Vec<String>,
}

pub(super) fn project(document: &Document) -> Projection {
    let mut projection = Projection::default();
    for note in document
        .notes()
        .iter()
        .filter(|note| note.text_format == TextFormat::Tina)
    {
        match equation_text::parse(&note.text)
            .map_err(|error| error.to_string())
            .and_then(|content| {
                crate::symbol_font::validate(&content)?;
                Ok(content)
            }) {
            Ok(content) => projection.notes.push(FormattedNote {
                id: note.id.number(),
                content,
            }),
            Err(error) => projection
                .notices
                .push(format!("Text {}: {error}", note.id.number())),
        }
    }
    projection
}

#[cfg(test)]
mod tests;
