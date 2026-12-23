//! Multisim electrical import. Node and component names are display strings.
//!
//! Connections use the file's numeric IDs, even for repeated ground names.
//! Preserve the Design separately for graphics, model data and file export.
use crate::connection_grid::Grid;
use crate::netlist::nets;
use crate::schematic_document::{Id, Point, Sheet};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use tiara_format_ms14::{Component, Design};
use tiara_format_ports::ImportMapper;

pub struct Mapper;

pub struct Circuit {
    pub sheet: Sheet,
    /// Source component IDs mapped to the generated sheet.
    pub parts: BTreeMap<u64, Id>,
    /// Source node IDs in sheet wiring order, including empty nodes.
    pub nodes: Vec<u64>,
}

// Recognize only parameter slots named directly in the known templates.
// Keep instruments and unfamiliar models opaque. Never run template text.
fn display(component: &Component) -> (&'static str, &str) {
    let template = component.template.as_deref().unwrap_or_default();
    let mut fields = template.split_ascii_whitespace();
    let (kind, slot) = match (fields.next(), fields.next(), fields.next(), fields.next()) {
        (Some("r%p"), Some("%t1"), Some("%t2"), Some("#1")) => ("Resistor", 1),
        (Some("c%p"), Some("%t1"), Some("%t2"), Some("#1")) => ("Capacitor", 1),
        (Some("l%p"), Some("%t1"), Some("%t2"), Some("#1")) => ("Inductor", 1),
        (Some("v%p"), Some("%t1"), Some("%t2"), Some("dc")) if fields.next() == Some("#3") => {
            ("Multisim DC source", 3)
        }
        _ => return ("Multisim component", ""),
    };
    (
        kind,
        component.parameters.get(slot).map_or("", String::as_str),
    )
}

impl ImportMapper<Design, Circuit> for Mapper {
    type Error = io::Error;

    fn to_model(&self, design: &Design) -> io::Result<Circuit> {
        let model = design.circuit()?;
        let mut grid = Grid::new(model.nodes.iter().map(|n| n.ports.as_slice()));
        let mut sheet = Sheet::default();
        let mut parts = BTreeMap::new();
        let mut source_ids = BTreeMap::new();
        for part in &model.components {
            let at = Point::new(grid.column, 0);
            let mut pins = Vec::new();
            for p in &part.ports {
                pins.push(grid.pin(at, &p.id, &p.name)?);
            }
            if pins.is_empty() {
                grid.column = grid
                    .column
                    .checked_add(2)
                    .ok_or_else(|| io::Error::other("Too many Multisim components"))?;
            }
            let (kind, value) = display(part);
            let id = sheet.load_pinned_part(kind, at, &part.reference, value, pins);
            parts.insert(part.id, id);
            for p in &part.ports {
                source_ids.insert((id, p.name.as_str()), p.id);
            }
        }
        grid.wire(&mut sheet, model.nodes.iter().map(|n| n.name.as_str()))?;
        let actual = nets(sheet.document());
        if actual.len() != model.nodes.len()
            || actual.iter().zip(&model.nodes).any(|(net, source)| {
                let mapped: BTreeSet<_> = net
                    .pins
                    .iter()
                    .filter_map(|(id, name)| source_ids.get(&(*id, name.as_str())).copied())
                    .collect();
                mapped.len() != net.pins.len() || mapped != source.ports.iter().copied().collect()
            })
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Multisim connections changed on the TIARA grid",
            ));
        }
        Ok(Circuit {
            sheet,
            parts,
            nodes: model.nodes.iter().map(|n| n.id).collect(),
        })
    }
}

#[cfg(test)]
#[path = "multisim_tests.rs"]
mod tests;
