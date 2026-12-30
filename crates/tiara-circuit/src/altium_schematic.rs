//! Single-sheet electrical export with generic rectangular symbol bodies.
//!
//! One grid square becomes 100 mils. Parts are placed as drawn, including
//! rotated and mirrored pins. Pin names double as designators because the
//! sheet has no separate physical pad number. Graphics and simulation
//! parameters outside the value field are outside this projection.
use crate::ddb_device::Facing;
use crate::netlist::{nets, wire_nets};
use crate::schematic_document::{Document, Part, Point, Rotation};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use tiara_format_altium_schematic::{
    Component, Direction, Label, Pin, Point as Location, Sheet, Wire,
};
use tiara_format_ports::ExportMapper;

pub struct Mapper;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

const fn direction(part: &Part, facing: Facing) -> Direction {
    let base = match facing {
        Facing::Left if part.mirrored => 0,
        Facing::Right if !part.mirrored => 0,
        Facing::Left | Facing::Right => 2,
        Facing::Up => 1,
        Facing::Down => 3,
    };
    let turn = match part.rotation {
        Rotation::None => 0,
        Rotation::Quarter => 1,
        Rotation::Half => 2,
        Rotation::ThreeQuarters => 3,
    };
    match (base + 4 - turn) % 4 {
        0 => Direction::East,
        1 => Direction::North,
        2 => Direction::West,
        _ => Direction::South,
    }
}

fn check(part: &Part) -> io::Result<()> {
    if part.hidden || part.pins.is_empty() {
        return Err(invalid(&format!(
            "{} needs a visible component with explicit pins for SchDoc export",
            part.label
        )));
    }
    // A bonded pad may join a wired pad without changing the number of nets.
    // Generic component bodies cannot carry these implicit connections.
    if crate::library_symbol::embedded(part).is_some_and(|body| {
        !body.supplies.is_empty()
            || !body.bonds.is_empty()
            || body.package.is_some()
            || body.power.is_some()
    }) {
        return Err(invalid(&format!(
            "{} uses hidden supplies, power markers or internal pad bonds unsupported by SchDoc export",
            part.label
        )));
    }
    // Leave room for both mirroring and turning before calling Pin::at.
    let safe = |p: Point| p.x.unsigned_abs() <= 1_000_000 && p.y.unsigned_abs() <= 1_000_000;
    if !safe(part.at) || part.pins.iter().any(|pin| !safe(pin.offset)) {
        return Err(invalid("SchDoc pin transform outside safe range"));
    }
    Ok(())
}

// TIARA joins wire ends only. An endpoint in the middle of a segment
// can create an unintended junction when opened in another editor.
fn validate_connections(doc: &Document) -> io::Result<()> {
    let mut ends: BTreeSet<_> = doc.wires().iter().flat_map(|w| [w.from, w.to]).collect();
    let mut loose = BTreeSet::new();
    for at in doc.parts().iter().flat_map(Part::joins) {
        if !ends.contains(&at) && !loose.insert(at) {
            return Err(invalid("Coincident pins need explicit wire connections"));
        }
    }
    ends.append(&mut loose);
    // Both endpoints have already been checked against the 795 square span.
    for wire in doc.wires() {
        let start = wire.from;
        let dx = wire.to.x - start.x;
        let dy = wire.to.y - start.y;
        let (mut steps, mut rem) = (dx.abs(), dy.abs());
        while rem != 0 {
            (steps, rem) = (rem, steps % rem);
        }
        if steps == 0 {
            return Err(invalid("Zero length SchDoc wire"));
        }
        for i in 1..steps {
            if ends.contains(&Point::new(
                start.x + i * dx / steps,
                start.y + i * dy / steps,
            )) {
                return Err(invalid(
                    "SchDoc needs split wires at intermediate connections",
                ));
            }
        }
    }
    Ok(())
}

impl ExportMapper<Document, Sheet> for Mapper {
    type Error = io::Error;
    fn to_record(&self, doc: &Document) -> io::Result<Sheet> {
        let mut points = BTreeSet::new();
        for part in doc.parts() {
            check(part)?;
            if doc.macro_body(part.id).is_some() || doc.is_jumper(part) {
                return Err(invalid("SchDoc export needs a flat sheet without jumpers"));
            }
            points.insert(part.at);
            points.extend(part.joins());
        }
        for wire in doc.wires() {
            points.extend([wire.from, wire.to]);
        }
        let left = points.iter().map(|p| p.x).min().unwrap_or(0);
        let top = points.iter().map(|p| p.y).max().unwrap_or(0);
        let location = |p: Point| -> io::Result<Location> {
            let convert = |a: i32, b: i32| {
                a.checked_sub(b)
                    .filter(|d| (0..=795).contains(d))
                    .map(|d| 50 + 10 * d)
                    .ok_or_else(|| invalid("Sheet is too large for SchDoc export"))
            };
            Ok(Location {
                x: convert(p.x, left)?,
                y: convert(top, p.y)?,
            })
        };
        let mut result = Sheet::default();
        for part in doc.parts() {
            // The draft palette stores offsets only. Its default Left is
            // not a real orientation. Keep explicit native/library facings.
            let draft = part.catalogue.is_none()
                && !part.has_verified_grid_origin()
                && crate::draft_symbols::for_part(part).is_some();
            let mut pins = Vec::new();
            for pin in &part.pins {
                pins.push(Pin {
                    name: pin.name.clone(),
                    designator: pin.name.clone(),
                    at: location(pin.at(part.at, part.rotation, part.mirrored))?,
                    direction: direction(
                        part,
                        if draft {
                            match (pin.offset.x, pin.offset.y) {
                                (0, y) if y < 0 => Facing::Up,
                                (0, y) if y > 0 => Facing::Down,
                                (x, 0) if x > 0 => Facing::Right,
                                _ => pin.facing,
                            }
                        } else {
                            pin.facing
                        },
                    ),
                });
            }
            result.components.push(Component {
                reference: part.label.clone(),
                library: part.kind.clone(),
                comment: part.value.clone(),
                at: location(part.at)?,
                pins,
            });
        }
        let mut names = BTreeMap::new();
        for wire in doc.wires() {
            let start = location(wire.from)?;
            let end = location(wire.to)?;
            result.wires.push(Wire { start, end });
            if let Some(label) = wire.named_identifier()
                && names
                    .insert(wire.from, &label.name)
                    .is_some_and(|s| s != &label.name)
            {
                return Err(invalid("Conflicting SchDoc net labels"));
            }
        }
        validate_connections(doc)?;
        let wires = wire_nets(doc.wires());
        if nets(doc).len() != wires.len() {
            return Err(invalid("SchDoc requires explicit wired connections"));
        }
        let mut used = BTreeSet::new();
        for net in wires {
            if net.is_a_bus {
                return Err(invalid("SchDoc buses need explicit members"));
            }
            let labels: BTreeSet<_> = net
                .places
                .iter()
                .filter_map(|p| names.get(p).copied())
                .collect();
            if let Some(name) = labels.first() {
                if labels.len() != 1 || !used.insert(name.to_ascii_uppercase()) {
                    return Err(invalid("Conflicting SchDoc net names"));
                }
                result.labels.push(Label {
                    at: location(net.places[0])?,
                    text: (*name).clone(),
                });
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
#[path = "altium_schematic_tests.rs"]
mod tests;
