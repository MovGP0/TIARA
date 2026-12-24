//! Proteus 8 electrical projection. DSN pin offsets and junctions identify
//! nets. The source schematic retains physical coordinates, shapes and flags.
//!
//! The sheet contains explicit terminals and no implicit power connections.
use crate::connection_grid::Grid;
use crate::netlist::nets;
use crate::schematic_document::{Document, Point, Sheet};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use tiara_format_pdsprj::{Component, Project, Schematic, Terminal};
use tiara_format_ports::ImportMapper;

pub struct Mapper;

mod combinational;
#[cfg(test)]
#[path = "proteus/combinational_tests.rs"]
mod combinational_tests;
mod layered;
pub use combinational::{LogicDrawing, LogicPart, Projection};
pub use layered::to_logic_drawing;
mod digital;
#[cfg(test)]
#[path = "proteus/generator_tests.rs"]
mod generator_tests;
mod generators;
pub use generators::{DcContact, DcDrive};
pub use routing::{to_native_reviewed, to_native_with_dc};
mod logic;
mod native;
pub mod operating_point;
pub use logic::GatePreview;
#[cfg(test)]
#[path = "proteus/logic_tests.rs"]
mod logic_tests;
mod model_match;
#[cfg(test)]
mod requirement_tests;
mod requirements;
pub use model_match::{ModelCandidate, match_model};
#[cfg(test)]
mod model_match_tests;
pub use requirements::{ModelGroup, ModelPin, ModelSource, ModelUnit};
mod routing;
mod voltmeter;
mod wiper;
pub use wiper::Wiper;
#[cfg(test)]
mod wiper_tests;
pub use native::{Connection, Device, Inspection, inspect};
pub use routing::to_native;
pub use voltmeter::Meter;

type Contact = (u32, usize);

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn terminal_name(terminal: &Terminal) -> io::Result<&str> {
    // Default names inferred from the Proteus terminal conventions. Explicit
    // names take precedence. Never treat a bus as a scalar connection.
    match (terminal.symbol.as_str(), terminal.label.text.as_str()) {
        ("$TERGROUND", "") => Ok("GND"),
        ("$TERPOWER", "") => Ok("VCC"),
        (
            "$TERGROUND" | "$TERPOWER" | "$TERDEFAULT" | "$TERINPUT" | "$TEROUTPUT" | "$TERBIDIR",
            name,
        ) => Ok(name),
        _ => Err(invalid("Unsupported Proteus terminal")),
    }
}

#[derive(Default)]
struct Network<'a> {
    contacts: Vec<Contact>,
    name: Option<&'a str>,
}

fn networks<'a>(source: &'a Schematic) -> io::Result<Vec<Network<'a>>> {
    let mut links = BTreeMap::<u32, Vec<u32>>::new();
    let mut labels: BTreeMap<&str, u32> = BTreeMap::new();
    let mut join = |a, b| {
        links.entry(a).or_default().push(b);
        links.entry(b).or_default().push(a);
    };
    for junction in &source.junctions {
        let mut attached = junction.wires.iter().copied().filter(|&w| w != 0);
        if let Some(first) = attached.next() {
            for next in attached {
                join(first, next);
            }
        }
    }
    // Inline generators in version 830 can split one node into two wire
    // records. Require both the pointer and the contact at that endpoint.
    let wires: BTreeMap<_, _> = source.wires.iter().map(|w| (w.offset, &w.points)).collect();
    for generator in &source.generators {
        let [a, b] = generator.wires;
        for id in [a, b].into_iter().filter(|&id| id != 0) {
            if wires.get(&id).is_none_or(|line| {
                line.first() != Some(&generator.position)
                    && line.last() != Some(&generator.position)
            }) {
                return Err(invalid(
                    "Proteus generator wire misses the generator contact",
                ));
            }
        }
        if b != 0 {
            if a == 0 || a == b {
                return Err(invalid("Invalid Proteus generator pair"));
            }
            join(a, b);
        }
    }
    let mut names = BTreeMap::new();
    let mut assign = |wire, name: &'a str| -> io::Result<()> {
        if wire == 0 || name.is_empty() {
            return Ok(());
        }
        if names.insert(wire, name).is_some_and(|prev| prev != name) {
            return Err(invalid("Conflicting Proteus wire names"));
        }
        if let Some(earlier) = labels.insert(name, wire) {
            join(earlier, wire);
        }
        Ok(())
    };
    for wire in &source.wires {
        if let Some(label) = &wire.label {
            assign(wire.offset, &label.text)?;
        }
    }
    for terminal in &source.terminals {
        assign(terminal.wire, terminal_name(terminal)?)?;
    }
    let mut rows = vec![];
    let mut row_of = BTreeMap::new();
    for wire in &source.wires {
        let mut pending = vec![wire.offset];
        if row_of.contains_key(&wire.offset) {
            continue;
        }
        let mut net = Network::default();
        while let Some(id) = pending.pop() {
            if row_of.insert(id, rows.len()).is_some() {
                continue;
            }
            if let Some(&name) = names.get(&id)
                && net.name.replace(name).is_some_and(|old| old != name)
            {
                return Err(invalid("Conflicting Proteus net names"));
            }
            if let Some(next) = links.get(&id) {
                pending.extend(next);
            }
        }
        rows.push(net);
    }
    let mut attach = |wire, contact| -> io::Result<()> {
        if wire != 0 {
            let &row = row_of
                .get(&wire)
                .ok_or_else(|| invalid("Invalid wire offset"))?;
            rows[row].contacts.push(contact);
        }
        Ok(())
    };
    for part in &source.components {
        for (i, pin) in part.pins.iter().enumerate() {
            attach(pin.wire, (part.offset, i))?;
        }
    }
    for terminal in &source.terminals {
        attach(terminal.wire, (terminal.offset, 0))?;
    }
    for generator in &source.generators {
        attach(generator.wires[0], (generator.offset, 0))?;
    }
    Ok(rows)
}

fn pin_names(component: &Component) -> Vec<String> {
    // Some virtual instruments have no names in the cache. Use ordinal
    // placeholders for the entire part if names are missing or ambiguous.
    let mut unique = BTreeSet::new();
    let mut names = vec![];
    for pin in &component.pins {
        let Some(name) = pin
            .name
            .as_deref()
            .filter(|s| !s.is_empty() && unique.insert(*s))
        else {
            return (1..=component.pins.len())
                .map(|i| format!("#{i}"))
                .collect();
        };
        names.push(name.to_owned());
    }
    names
}

impl ImportMapper<Project, Document> for Mapper {
    type Error = io::Error;
    fn to_model(&self, file: &Project) -> io::Result<Document> {
        let source = file.schematic()?;
        let rows = networks(&source)?;
        let mut grid = Grid::new(rows.iter().map(|n| n.contacts.as_slice()));
        let mut sheet = Sheet::default();
        let mut lookup = BTreeMap::new();
        for part in &source.components {
            let at = Point::new(grid.column, 0);
            let mut pins = vec![];
            let names = pin_names(part);
            for (i, name) in names.iter().enumerate() {
                pins.push(grid.pin(at, &(part.offset, i), name)?);
            }
            if pins.is_empty() {
                grid.column = grid
                    .column
                    .checked_add(2)
                    .ok_or_else(|| invalid("Too many Proteus parts"))?;
            }
            let id = sheet.load_pinned_part(
                &part.device,
                at,
                &part.reference.text,
                &part.value.text,
                pins,
            );
            for (i, name) in names.into_iter().enumerate() {
                lookup.insert((id, name), (part.offset, i));
            }
        }
        for terminal in &source.terminals {
            let at = Point::new(grid.column, 0);
            let endpoint = (terminal.offset, 0);
            let pin = grid.pin(at, &endpoint, "port")?;
            let id = sheet.load_pinned_part(
                &terminal.symbol,
                at,
                terminal_name(terminal)?,
                "",
                vec![pin],
            );
            lookup.insert((id, "port".to_owned()), endpoint);
        }
        for generator in &source.generators {
            let at = Point::new(grid.column, 0);
            let endpoint = (generator.offset, 0);
            let pin = grid.pin(at, &endpoint, "port")?;
            let id =
                sheet.load_pinned_part(&generator.symbol, at, &generator.label.text, "", vec![pin]);
            lookup.insert((id, "port".to_owned()), endpoint);
        }
        grid.wire(&mut sheet, rows.iter().map(|n| n.name.unwrap_or_default()))?;
        let actual = nets(sheet.document());
        if actual.len() != rows.len()
            || actual.iter().zip(&rows).any(|(net, source)| {
                let observed: BTreeSet<_> = net.pins.iter().filter_map(|k| lookup.get(k)).collect();
                observed.len() != net.pins.len() || observed != source.contacts.iter().collect()
            })
        {
            return Err(invalid("Proteus connections changed on the TIARA grid"));
        }
        Ok(sheet.document().clone())
    }
}

#[cfg(test)]
#[path = "proteus_tests.rs"]
mod tests;
