//! QSPICE electrical sheet import. The source retains symbol graphics,
//! simulation directives, attributes and embedded data. Nothing is executed.
use crate::equation_text::TextFormat;
use crate::netlist::{on_segment, wire_nets};
use crate::schematic_document::{Document, NoteKind, Pin, Point, Rotation, Sheet};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use tiara_format_ports::{ExportMapper, ImportMapper};
use tiara_format_qsc::{Component, Drawing, Point as SourcePoint, Schematic};

pub struct Mapper;
fn invalid(s: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}

/// Use the largest common grid that divides all electrical positions.
/// Keep sub-grid origins distinct even when source points differ by one unit.
fn scale(d: &Drawing) -> i32 {
    let coords = d
        .components
        .iter()
        .flat_map(|c| std::iter::once(c.at).chain(c.pins.iter().map(|p| p.offset)))
        .chain(d.wires.iter().flat_map(|w| [w.from, w.to]))
        .chain(d.labels.iter().map(|n| n.at))
        .chain(d.junctions.iter().copied());
    coords.flatten().fold(100, |mut a, n| {
        let mut b = n.rem_euclid(a);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    })
}

struct Grid(i32);
impl Grid {
    fn point(&self, [x, y]: SourcePoint) -> io::Result<Point> {
        if x.unsigned_abs() > 100_000_000 || y.unsigned_abs() > 100_000_000 {
            return Err(invalid("QSCH position outside supported grid"));
        }
        Ok(Point::new(x / self.0, -y / self.0))
    }
    fn component(&self, sheet: &mut Sheet, c: &Component) -> io::Result<()> {
        let at = self.point(c.at)?;
        let mirrored = c.orientation >= 8;
        let quarter = usize::from(c.orientation % 8 / 2);
        // Invert source Y. QSPICE mirrors after rotating, TIARA before.
        let rotation = Rotation::ALL[if mirrored { quarter } else { (4 - quarter) % 4 }];
        let mut pins = Vec::new();
        for p in &c.pins {
            let Point { x, y } = self.point(p.offset)?;
            // Odd eighth turns expand the diagonal by sqrt(2).
            let offset = if c.orientation % 2 == 1 {
                Point::new(x + y, y - x)
            } else {
                Point::new(x, y)
            };
            pins.push(Pin::new(&p.name, offset));
        }
        let kind = if c.kind.is_empty() {
            &c.symbol
        } else {
            &c.kind
        };
        let id = sheet.load_part(kind, at, rotation, mirrored, &c.reference, &c.value);
        sheet.load_grid_pins(id, pins, c.disabled);
        Ok(())
    }

    fn connections(&self, sheet: &mut Sheet, d: &Drawing) -> io::Result<()> {
        let mut split = d
            .junctions
            .iter()
            .map(|&p| self.point(p))
            .collect::<io::Result<BTreeSet<_>>>()?;
        let mut named = BTreeMap::<Point, &str>::new();
        for label in &d.labels {
            let at = self.point(label.at)?;
            split.insert(at);
            named.insert(at, &label.name);
            if label.name == "0" || label.name.eq_ignore_ascii_case("GND") {
                sheet.load_pinned_part("GND", at, "GND", "", vec![Pin::new("1", Point::default())]);
            }
        }
        if d.wires.len().saturating_mul(split.len()) > 16_000_000 {
            return Err(invalid("QSCH junction expansion is too large"));
        }
        for wire in &d.wires {
            let from = self.point(wire.from)?;
            let to = self.point(wire.to)?;
            if from == to {
                return Err(invalid("Zero-length QSCH wire"));
            }
            let mut line = vec![from, to];
            line.extend(split.iter().copied().filter(|&p| on_segment(p, from, to)));
            line.sort_by_key(|p| p.x.abs_diff(from.x) + p.y.abs_diff(from.y));
            line.dedup();
            if !wire.net.is_empty() {
                named.entry(from).or_insert(&wire.net);
            }
            sheet.load_wire(&line, Some((wire.net.clone(), false)));
        }

        // TIARA wire captions alone do not join disjoint wire groups. Add
        // explicit links between groups sharing a named net, never at crossings.
        let groups = wire_nets(sheet.document().wires());
        let mut anchors = BTreeMap::new();
        for group in groups {
            let mut linked = BTreeSet::new();
            for point in group.places {
                if let Some(name) = named.remove(&point) {
                    let key = net_name(name);
                    if !key.is_empty() && linked.insert(key) {
                        link(sheet, &mut anchors, key, point);
                    }
                }
            }
        }
        for (point, name) in named {
            if !name.is_empty() {
                link(sheet, &mut anchors, net_name(name), point);
            }
        }
        Ok(())
    }
}

const fn net_name(name: &str) -> &str {
    if name.eq_ignore_ascii_case("GND") {
        "0"
    } else {
        name
    }
}

fn link<'a>(
    sheet: &mut Sheet,
    anchors: &mut BTreeMap<&'a str, Point>,
    name: &'a str,
    point: Point,
) {
    let start = *anchors.entry(name).or_insert(point);
    if start != point {
        sheet.load_wire(&[start, point], Some((name.to_owned(), false)));
    }
}

impl ImportMapper<Schematic, Document> for Mapper {
    type Error = io::Error;
    fn to_model(&self, file: &Schematic) -> io::Result<Document> {
        let drawing = file.drawing()?;
        let grid = Grid(scale(&drawing));
        let mut sheet = Sheet::default();
        for component in &drawing.components {
            grid.component(&mut sheet, component)?;
        }
        grid.connections(&mut sheet, &drawing)?;
        for note in drawing.notes {
            sheet.push_note(
                NoteKind::Text,
                grid.point(note.at)?,
                note.text,
                TextFormat::Plain,
                None,
            );
        }
        Ok(sheet.document().clone())
    }
}

/// Apply label and value edits against the original symbol definitions.
/// Reject unrelated edits so that no changed geometry or wiring is lost.
pub struct Template<'a>(pub &'a Schematic);
impl ExportMapper<Document, Schematic> for Template<'_> {
    type Error = io::Error;
    fn to_record(&self, doc: &Document) -> io::Result<Schematic> {
        let mut out = self.0.clone();
        let mut parts = doc.parts().iter();
        for tag in out
            .root
            .children
            .iter_mut()
            .filter(|f| f.name == "component")
        {
            let part = parts
                .next()
                .ok_or_else(|| invalid("Missing QSCH component"))?;
            tag.set_captions(&part.label, &part.value)?;
        }
        let mut saved = Sheet::holding(doc.clone());
        saved.clear_selection();
        saved.mark_saved();
        if &Mapper.to_model(&out)? != saved.document() {
            return Err(invalid("Only QSCH component caption edits are supported"));
        }
        Ok(out)
    }
}

#[cfg(test)]
#[path = "qspice_tests.rs"]
mod tests;
