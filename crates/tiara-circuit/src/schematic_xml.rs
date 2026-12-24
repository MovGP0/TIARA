//! Flat TINA schematic XML projection.
//!
//! Component pins and value semantics
//! depend on the caller's device library. Language overlays without a
//! position need a binding to the corresponding note on the source sheet.
//!
//! The template retains graphical and parameter data. Only replacement
//! of the original text payloads can be written back to that template.
//! For newly generated flat palette sheets use [`Draft`].
#[path = "schematic_xml_draft.rs"]
mod draft;
use crate::equation_text::TextFormat;
use crate::schematic_document::{Document, NoteKind, Pin, Point, Rotation, Sheet};
use crate::schematic_file::NATIVE_UNITS_PER_GRID_SQUARE;
pub use draft::Draft;
use std::collections::BTreeMap;
use std::io;
use tiara_format_ports::{ExportMapper, ImportMapper};
use tiara_format_schematic_xml::{Component, Item, Point as Native, Schematic};

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub struct Symbol {
    pub kind: String,
    pub label: String,
    pub value: String,
    pub pins: Vec<Pin>,
}

/// Resolve each device using its original XML identity and parameters.
pub struct Mapper<F> {
    pub resolve: F,
    pub translations: BTreeMap<String, Point>,
}

fn grid(p: Native) -> io::Result<Point> {
    let unit = NATIVE_UNITS_PER_GRID_SQUARE;
    if p.x % unit != 0 || p.y % unit != 0 {
        return Err(invalid("Schematic position is off the TIARA grid"));
    }
    Ok(Point::new(p.x / unit, p.y / unit))
}

impl<F: Fn(&Component) -> io::Result<Symbol>> ImportMapper<Schematic, Document> for Mapper<F> {
    type Error = io::Error;
    fn to_model(&self, file: &Schematic) -> io::Result<Document> {
        self.project(file, |sheet, id, pins| {
            sheet.load_grid_pins(id, pins, false);
        })
    }
}

impl<F: Fn(&Component) -> io::Result<Symbol>> Mapper<F> {
    fn project(
        &self,
        file: &Schematic,
        attach: fn(&mut Sheet, crate::schematic_document::Id, Vec<Pin>),
    ) -> io::Result<Document> {
        let mut sheet = Sheet::default();
        for item in file.items() {
            match item {
                Item::Text(t) => {
                    let at = if let Some(at) = t.position {
                        grid(at)?
                    } else {
                        t.id.as_ref()
                            .and_then(|id| self.translations.get(id))
                            .copied()
                            .ok_or_else(|| {
                                invalid("Schematic translation needs its original note position")
                            })?
                    };
                    sheet.push_note(
                        NoteKind::Text,
                        at,
                        t.content.clone(),
                        TextFormat::Plain,
                        None,
                    );
                }
                Item::Wire(w) => {
                    if w.start.is_some() || w.stop.is_some() {
                        return Err(invalid(
                            "Schematic wire endpoint IDs require terminal binding",
                        ));
                    }
                    let points = w
                        .points
                        .iter()
                        .copied()
                        .map(grid)
                        .collect::<io::Result<Vec<_>>>()?;
                    if points.windows(2).any(|p| p[0] == p[1]) {
                        return Err(invalid("Zero length schematic segment"));
                    }
                    sheet.load_wire(&points, None);
                }
                Item::Component(c) => {
                    if c.subcircuit {
                        return Err(invalid("Schematic subcircuits need a hierarchy mapping"));
                    }
                    let at = grid(c.position)?;
                    let symbol = (self.resolve)(c)?;
                    if symbol.pins.is_empty()
                        || symbol.pins.iter().any(|pin| {
                            pin.offset.x.unsigned_abs() > i16::MAX as u32
                                || pin.offset.y.unsigned_abs() > i16::MAX as u32
                        })
                    {
                        return Err(invalid("Missing or invalid schematic symbol pins"));
                    }
                    let rotation = Rotation::from_degrees(360 - u32::from(c.orientation));
                    let id = sheet.load_part(
                        symbol.kind,
                        at,
                        rotation,
                        c.mirrored,
                        symbol.label,
                        symbol.value,
                    );
                    attach(&mut sheet, id, symbol.pins);
                }
                Item::Other(_) => {
                    return Err(invalid("Unsupported schematic element in flat sheet"));
                }
            }
        }
        Ok(sheet.document().clone())
    }
}

pub struct Template<'a, F> {
    pub file: &'a Schematic,
    pub mapper: &'a Mapper<F>,
}

impl<F: Fn(&Component) -> io::Result<Symbol>> ExportMapper<Document, Schematic>
    for Template<'_, F>
{
    type Error = io::Error;
    fn to_record(&self, doc: &Document) -> io::Result<Schematic> {
        let texts = doc
            .notes()
            .iter()
            .map(|n| n.text.as_str())
            .collect::<Vec<_>>();
        let edited = self.file.with_texts(&texts)?;
        let mut saved = Sheet::holding(doc.clone());
        saved.clear_selection();
        saved.mark_saved();
        if &self.mapper.to_model(&edited)? != saved.document() {
            return Err(invalid("Schematic XML templates support text changes only"));
        }
        Ok(edited)
    }
}

#[cfg(test)]
#[path = "schematic_xml_tests.rs"]
mod tests;
