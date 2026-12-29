//! Project the reviewed drawing onto the draft grid. Keep distinct pixel
//! coordinates distinct, including on very short leads and parallel wires.
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use tiara_circuit::schematic_document::{
    Document, Point, Rotation, Sheet, WireKind, virtual_connections::ConnectionEnd,
};
use tiara_core::macro_file::{Macro, Tsm};
use tiara_format_ports::Export;
use tiara_formats::numeric_format::parse_engineering_number;

#[cfg(test)]
mod tests;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    parts: Vec<Part>,
    wires: Vec<Wire>,
    labels: Vec<Label>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    kind: String,
    label: String,
    value: String,
    a: Point,
    b: Point,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    a: Point,
    b: Point,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Label {
    text: String,
    at: Point,
}

const fn aligned(a: Point, b: Point) -> bool {
    (a.x == b.x) != (a.y == b.y)
}

fn inside(p: Point, a: Point, b: Point) -> bool {
    p != a
        && p != b
        && (a.x.min(b.x)..=a.x.max(b.x)).contains(&p.x)
        && (a.y.min(b.y)..=a.y.max(b.y)).contains(&p.y)
}

impl Part {
    fn number(&self) -> &str {
        let unit = match self.kind.as_str() {
            "R" => "Ω",
            "V" => "V",
            "C" => "F",
            "L" => "H",
            _ => "",
        };
        let value = self.value.trim();
        value.strip_suffix(unit).unwrap_or(value).trim()
    }

    fn validate(&self, references: &mut BTreeSet<String>) -> Result<(), String> {
        if self.kind == "GND" {
            return if self.a == self.b && self.value.is_empty() {
                Ok(())
            } else {
                Err("Ground needs one terminal and no value.".into())
            };
        }
        if !matches!(self.kind.as_str(), "R" | "V" | "C" | "L") {
            return Err("Choose a supported component type.".into());
        }
        let name = &self.label;
        if name.len() > 32
            || !name
                .strip_prefix(&self.kind)
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
            || !references.insert(name.clone())
        {
            return Err(format!(
                "Give each {} a unique numbered reference, e.g. {}1.",
                self.kind, self.kind
            ));
        }
        if !aligned(self.a, self.b) {
            return Err(format!(
                "{name} needs two different pins in one row or column."
            ));
        }
        if self.value.len() > 48
            || !parse_engineering_number(self.number())
                .is_ok_and(|v| v.is_finite() && (self.kind == "V" || v > 0.))
        {
            return Err(format!("Check the {} value for {name}.", self.kind));
        }
        Ok(())
    }
}

impl Candidate {
    fn sites(&self) -> Result<BTreeSet<Point>, String> {
        if !(1..=128).contains(&self.parts.len())
            || self.wires.len() > 512
            || self.labels.len() > 128
        {
            return Err("Review 1–128 parts, up to 512 wires and up to 128 labels at once.".into());
        }
        let mut refs = BTreeSet::new();
        let mut sites = BTreeSet::new();
        let mut edges = BTreeSet::new();
        for part in &self.parts {
            part.validate(&mut refs)?;
            sites.extend([part.a, part.b]);
        }
        for wire in &self.wires {
            let (a, b) = (wire.a, wire.b);
            if !aligned(a, b) || !edges.insert((a.min(b), a.max(b))) {
                return Err("Use distinct horizontal or vertical wire segments.".into());
            }
            sites.extend([a, b]);
        }
        if sites
            .iter()
            .any(|p| !(0..2048).contains(&p.x) || !(0..2048).contains(&p.y))
        {
            return Err("Place each terminal inside the image.".into());
        }
        for p in &sites {
            if self.parts.iter().any(|s| inside(*p, s.a, s.b)) {
                return Err("Move the terminal inside a component to its pin.".into());
            }
            if self.wires.iter().any(|s| inside(*p, s.a, s.b)) {
                return Err(format!(
                    "Split the wire at ({}, {}) to make this junction.",
                    p.x, p.y
                ));
            }
        }
        Ok(sites)
    }

    pub(crate) fn draft(&self) -> Result<Document, String> {
        let sites = self.sites()?;
        let xs = self.axis(&sites, |p| p.x);
        let ys = self.axis(&sites, |p| p.y);
        let grid = |p: Point| Point::new(xs[&p.x], ys[&p.y]);
        let mut sheet = Sheet::default();
        let mut ends = BTreeMap::new();
        for part in &self.parts {
            place(&mut sheet, &mut ends, part, grid(part.a), grid(part.b))?;
        }
        for wire in &self.wires {
            draw(&mut sheet, &mut ends, grid(wire.a), grid(wire.b));
        }
        for label in &self.labels {
            if !sites.contains(&label.at)
                || label.text.is_empty()
                || label.text.len() > 64
                || !label
                    .text
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_')
            {
                return Err("Attach a simple net name to a pin or wire end.".into());
            }
            let at = grid(label.at);
            let &(end, origin) = ends.get(&at).ok_or("Missing terminal for net label.")?;
            sheet.add_virtual_label(
                end,
                &format!("@{}", label.text),
                Point::new(at.x - origin.x + 1, at.y - origin.y - 1),
            )?;
        }
        sheet.clear_selection();
        let draft = Macro {
            circuit: sheet.document().clone(),
            ..Default::default()
        };
        Tsm.export(&draft, &mut std::io::sink())
            .map_err(|why| why.to_string())?;
        Ok(draft.circuit)
    }

    // One grid interval per ~10 pixels. A built-in two-pole has pins
    // three squares each side of its origin, even for a tiny input image.
    fn axis(&self, sites: &BTreeSet<Point>, coord: fn(Point) -> i32) -> BTreeMap<i32, i32> {
        let mut positions = BTreeMap::new();
        let mut previous = None;
        let mut grid = 6;
        // Y coordinates in particular arrive out of order and with duplicates.
        let pixels: BTreeSet<_> = sites.iter().copied().map(coord).collect();
        for pixel in pixels {
            if let Some(last) = previous {
                grid += i32::max(1, (pixel - last + 5) / 10);
            }
            for part in &self.parts {
                let (a, b) = (coord(part.a), coord(part.b));
                if a != b && a.max(b) == pixel {
                    grid = grid.max(positions[&a.min(b)] + 6);
                }
            }
            positions.insert(pixel, grid);
            previous = Some(pixel);
        }
        positions
    }
}

type Ends = BTreeMap<Point, (ConnectionEnd, Point)>;

fn draw(sheet: &mut Sheet, ends: &mut Ends, a: Point, b: Point) {
    if let Some(id) = sheet.draw_wire(a, b, WireKind::Wire) {
        for p in [a, b] {
            ends.entry(p)
                .or_insert((ConnectionEnd { id, pin: None }, a));
        }
    }
}

fn place(
    sheet: &mut Sheet,
    ends: &mut Ends,
    part: &Part,
    a: Point,
    b: Point,
) -> Result<(), String> {
    let (pins, _) = super::definition(&part.kind);
    let at = Point::new(i32::midpoint(a.x, b.x), i32::midpoint(a.y, b.y));
    let rotation = Rotation::ALL
        .into_iter()
        .find(|&r| {
            pins.first().is_some_and(|pin| {
                let p = pin.at(at, r, false);
                (p.x - at.x).signum() == (a.x - b.x).signum()
                    && (p.y - at.y).signum() == (a.y - b.y).signum()
            })
        })
        .ok_or("Cannot orient the draft symbol.")?;
    let id = if part.kind == "GND" {
        sheet.place_pinned("GND", at, pins)
    } else {
        sheet.place_with_pins(&part.kind, at, rotation, false, &part.label, pins)
    };
    sheet.set_value(id, part.number());
    let joins = sheet
        .document()
        .parts()
        .last()
        .ok_or("Missing component.")?
        .joins();
    for (n, (pin, terminal)) in joins.into_iter().zip([a, b]).enumerate() {
        ends.insert(
            pin,
            (
                ConnectionEnd {
                    id,
                    pin: Some(n + 1),
                },
                pin,
            ),
        );
        draw(sheet, ends, pin, terminal);
    }
    Ok(())
}
