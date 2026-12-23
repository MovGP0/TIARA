//! Electrical projection of scalar EDIF netlists.
//!
//! The editable sheet uses a connection grid: one column per pin and one
//! horizontal row per net. This deliberately does not trace page graphics.
//! Retain the EDIF document to preserve layout, libraries and vendor fields.
use crate::netlist::nets;
use crate::schematic_document::{Document, Id, Pin, Point, Sheet};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use tiara_format_edif::{Instance, Net, Netlist, PinRef};
use tiara_format_ports::{ExportMapper, ImportMapper};

pub struct Circuit {
    pub name: String,
    pub sheet: Sheet,
    /// Explicit interface terminals are distinct from component pins, even
    /// if a designator happens to match a terminal's name.
    pub terminals: Vec<Id>,
}

pub struct Mapper;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

struct Grid<'a> {
    row: BTreeMap<&'a PinRef, usize>,
    lines: Vec<Vec<Point>>,
    column: i32,
}

impl<'a> Grid<'a> {
    fn new(model: &'a Netlist) -> Self {
        Self {
            row: model
                .nets
                .iter()
                .enumerate()
                .flat_map(|(i, net)| net.joined.iter().map(move |pin| (pin, i)))
                .collect(),
            lines: vec![Vec::new(); model.nets.len()],
            column: 0,
        }
    }

    fn pin(&mut self, at: Point, key: &PinRef, name: &str) -> io::Result<Pin> {
        let x = self.column;
        self.column = self
            .column
            .checked_add(2)
            .ok_or_else(|| invalid("Too many EDIF pins"))?;
        let y = if let Some(&row) = self.row.get(key) {
            let y = i32::try_from(row)
                .ok()
                .and_then(|i| i.checked_mul(2))
                .and_then(|y| y.checked_add(2))
                .ok_or_else(|| invalid("Too many EDIF nets"))?;
            self.lines[row].push(Point::new(x, y));
            y
        } else {
            -2
        };
        Ok(Pin::new(name, Point::new(x - at.x, y)))
    }
}

impl ImportMapper<Netlist, Circuit> for Mapper {
    type Error = io::Error;
    fn to_model(&self, model: &Netlist) -> io::Result<Circuit> {
        model.validate()?;
        let mut grid = Grid::new(model);
        let mut sheet = Sheet::default();
        for part in &model.instances {
            let at = Point::new(grid.column, 0);
            let mut pins = Vec::new();
            for port in &part.ports {
                pins.push(grid.pin(
                    at,
                    &PinRef {
                        instance: Some(part.reference.clone()),
                        port: port.clone(),
                    },
                    port,
                )?);
            }
            if pins.is_empty() {
                grid.column = grid
                    .column
                    .checked_add(2)
                    .ok_or_else(|| invalid("Too many EDIF instances"))?;
            }
            sheet.load_pinned_part(&part.cell, at, &part.reference, &part.value, pins);
        }
        let mut terminals = Vec::new();
        for port in &model.ports {
            let at = Point::new(grid.column, 0);
            let pin = grid.pin(
                at,
                &PinRef {
                    instance: None,
                    port: port.clone(),
                },
                "port",
            )?;
            terminals.push(sheet.load_pinned_part("EDIF terminal", at, port, "", vec![pin]));
        }
        for (mut line, net) in grid.lines.into_iter().zip(&model.nets) {
            if let [point] = line.as_slice() {
                // Keep a single-ended net distinct from an unwired pin.
                line.push(Point::new(point.x + 1, point.y));
            }
            sheet.load_wire(&line, Some((net.name.clone(), true)));
        }
        let circuit = Circuit {
            name: model.name.clone(),
            sheet,
            terminals,
        };
        // Check for unintended joins introduced by sheet-specific semantics.
        let mapped: Netlist = self.to_record(&circuit)?;
        if mapped.instances != model.instances
            || mapped.ports != model.ports
            || mapped.nets.len() != model.nets.len()
            || mapped.nets.iter().zip(&model.nets).any(|(a, b)| {
                a.name != b.name
                    || a.joined.iter().collect::<BTreeSet<_>>() != b.joined.iter().collect()
            })
        {
            return Err(invalid("EDIF connections changed on the TIARA grid"));
        }
        Ok(circuit)
    }
}

impl ExportMapper<Circuit, Netlist> for Mapper {
    type Error = io::Error;
    fn to_record(&self, circuit: &Circuit) -> io::Result<Netlist> {
        project(circuit.sheet.document(), &circuit.name, &circuit.terminals)
    }
}

impl ExportMapper<Document, Netlist> for Mapper {
    type Error = io::Error;
    fn to_record(&self, document: &Document) -> io::Result<Netlist> {
        project(document, "TIARA", &[])
    }
}

fn project(doc: &Document, name: &str, terminals: &[Id]) -> io::Result<Netlist> {
    let mut result = Netlist {
        name: name.to_owned(),
        ports: vec![],
        instances: vec![],
        nets: vec![],
    };
    let mut lookup = BTreeMap::new();
    let mut remaining: BTreeSet<_> = terminals.iter().copied().collect();
    if remaining.len() != terminals.len() {
        return Err(invalid("Duplicate EDIF terminal ID"));
    }
    for part in doc.parts().iter().filter(|part| !part.hidden) {
        let terminal = remaining.remove(&part.id);
        lookup.insert(part.id, (&part.label, terminal));
        if terminal {
            if part.pins.len() != 1
                || part.pins[0].name != "port"
                || !part.value.is_empty()
                || part.kind != "EDIF terminal"
            {
                return Err(invalid("Changed EDIF interface terminal"));
            }
            result.ports.push(part.label.clone());
        } else {
            result.instances.push(Instance {
                reference: part.label.clone(),
                cell: part.kind.clone(),
                value: part.value.clone(),
                ports: part
                    .pins
                    .iter()
                    .map(|p| p.name.clone())
                    .chain(
                        crate::library_symbol::supplies(part)
                            .iter()
                            .map(|p| p.number.clone()),
                    )
                    .collect(),
            });
        }
    }
    if !remaining.is_empty() {
        return Err(invalid("Missing EDIF terminal"));
    }
    let mut names = BTreeMap::new();
    for wire in doc.wires() {
        if let Some(id) = &wire.identifier
            && names
                .insert(wire.from, &id.name)
                .is_some_and(|old| old != &id.name)
        {
            return Err(invalid("Conflicting TIARA wire labels"));
        }
    }
    for net in nets(doc) {
        if net.is_a_bus {
            return Err(invalid("EDIF bus mapping requires explicit members"));
        }
        if net
            .parts
            .iter()
            .any(|id| !net.pins.iter().any(|(connected, _)| id == connected))
        {
            return Err(invalid("Cannot export connected parts without named pins"));
        }
        let labels: BTreeSet<_> = net
            .places
            .iter()
            .filter_map(|p| names.get(p).copied())
            .collect();
        if labels.len() > 1 {
            return Err(invalid("Conflicting TIARA wire labels"));
        }
        let mut record = Net {
            name: labels
                .first()
                .map_or_else(|| net.name(), |name| (*name).clone()),
            joined: vec![],
        };
        for (id, pin) in net.pins {
            let &(label, terminal) = lookup
                .get(&id)
                .ok_or_else(|| invalid("Unknown TIARA terminal"))?;
            record.joined.push(if terminal {
                PinRef {
                    instance: None,
                    port: label.clone(),
                }
            } else {
                PinRef {
                    instance: Some(label.clone()),
                    port: pin,
                }
            });
        }
        result.nets.push(record);
    }
    result.validate()?;
    Ok(result)
}

#[cfg(test)]
#[path = "edif_tests.rs"]
mod tests;
