//! Single-sheet Multisim Live electrical import.
//!
//! Use net members and the active symbol pin map. Graphic paths and
//! connector labels remain in the session. A connector without verified
//! electrical membership prevents conversion to a solvable sheet.
use crate::connection_grid::Grid;
use crate::netlist::nets;
use crate::schematic_document::{Document, Point, Sheet};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use tiara_format_msjs::Session;
use tiara_format_ports::{ExportMapper, ImportMapper};

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

// Only explicit string values from recognized passive parameter slots
// have a direct display equivalent. Leave model expressions unevaluated.
fn nominal(part: &tiara_format_msjs::Component) -> &str {
    let slot = match part.kind.as_str() {
        "Resistor" => "R",
        "Capacitor" => "C",
        "Inductor" => "L",
        _ => return "",
    };
    part.parameters
        .get(slot)
        .and_then(|v| v.string_value.as_deref())
        .unwrap_or_default()
}

pub struct Mapper;

impl ImportMapper<Session, Document> for Mapper {
    type Error = io::Error;
    fn to_model(&self, file: &Session) -> io::Result<Document> {
        let model = file.circuit()?;
        // Nets are validated against placed symbol pins. A connector has
        // no such pin map, so its matrix or display name cannot bind it.
        if let Some(first) = model.connectors.first() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!(
                    "MSJS connector {} ({}) has no verified electrical connection. Inspect the original session before conversion.",
                    first.guid, first.component
                ),
            ));
        }
        let mut sheet = Sheet::default();
        let mut grid = Grid::new(model.nets.iter().map(|n| n.objects.as_slice()));
        let mut endpoints = BTreeMap::new();
        for part in &model.components {
            let at = Point::new(grid.column, 0);
            let mut pins = Vec::new();
            for pin in &part.pins {
                pins.push(grid.pin(at, &pin.endpoint, &pin.name)?);
            }
            if pins.is_empty() {
                grid.column = grid
                    .column
                    .checked_add(2)
                    .ok_or_else(|| invalid("Too many MSJS parts"))?;
            }
            let id = sheet.load_pinned_part(&part.kind, at, &part.reference, nominal(part), pins);
            for pin in &part.pins {
                endpoints.insert((id, pin.name.as_str()), &pin.endpoint);
            }
        }
        grid.wire(&mut sheet, model.nets.iter().map(|n| n.name.as_str()))?;
        let wired = nets(sheet.document());
        if wired.len() != model.nets.len()
            || wired.iter().zip(&model.nets).any(|(actual, source)| {
                let observed: BTreeSet<_> = actual
                    .pins
                    .iter()
                    .filter_map(|(id, pin)| endpoints.get(&(*id, pin.as_str())).copied())
                    .collect();
                observed.len() != actual.pins.len() || observed != source.objects.iter().collect()
            })
        {
            return Err(invalid(
                "MSJS electrical connections changed on the TIARA grid",
            ));
        }
        Ok(sheet.document().clone())
    }
}

/// Apply only reference renumbering to the original session.
pub struct Template<'a>(pub &'a Session);

impl ExportMapper<Document, Session> for Template<'_> {
    type Error = io::Error;
    fn to_record(&self, doc: &Document) -> io::Result<Session> {
        let model = self.0.circuit()?;
        let labels = model
            .components
            .iter()
            .zip(doc.parts())
            .map(|(source, p)| (source.guid.clone(), p.label.clone()))
            .collect();
        let result = self.0.renumber(&labels)?;
        let mut saved = Sheet::holding(doc.clone());
        saved.clear_selection();
        saved.mark_saved();
        if &Mapper.to_model(&result)? != saved.document() {
            return Err(invalid("Only MSJS reference numbers can be changed"));
        }
        Ok(result)
    }
}

#[cfg(test)]
#[path = "multisim_live_tests.rs"]
mod tests;
