//! Page layout with an explicit vector-geometry boundary. The UI supplies
//! measured SVG fragments; this module has no renderer or font dependency.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::Deserialize;

use crate::page_setup::{PageSetup, UNITS_PER_MM};
use crate::schematic_document::{Document, Id, Part, Point, ShapeKind};

pub const UNITS_PER_SQUARE: f32 = 12.0;

/// Bounds in unplaced print points, including measured glyphs and paint.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Bounds {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Bounds {
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    #[must_use]
    pub fn grow(self, amount: f32) -> Self {
        Self {
            left: self.left - amount,
            top: self.top - amount,
            right: self.right + amount,
            bottom: self.bottom + amount,
        }
    }

    #[must_use]
    pub fn translated(self, x: f32, y: f32) -> Self {
        Self {
            left: self.left + x,
            top: self.top + y,
            right: self.right + x,
            bottom: self.bottom + y,
        }
    }
}

/// Trusted, generated SVG in world coordinates. Its producer escapes text;
/// raw file content is never passed through this boundary as SVG markup.
#[derive(Debug, Clone)]
pub struct PrintItem {
    pub svg: String,
    pub bounds: Bounds,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub left: f32,
    pub top: f32,
    pub scale: f32,
}

/// Placement without a vector provider. Missing component geometry is named.
#[must_use]
pub fn place(document: &Document, page: &PageSetup) -> Placement {
    place_items(&items(document, &BTreeMap::new()), page)
}

/// One placement for complete measured content. A fixed lower scale clamp
/// would crop very large drawings, so this layout permits smaller scales.
#[must_use]
pub fn place_items(items: &[PrintItem], page: &PageSetup) -> Placement {
    let (left, top, width, height) = page.printable();
    let left = left * UNITS_PER_MM;
    let top = top * UNITS_PER_MM;
    let width = width * UNITS_PER_MM;
    let height = height * UNITS_PER_MM;
    let Some(bounds) = items
        .iter()
        .map(|item| item.bounds)
        .filter(|bounds| bounds.right > bounds.left || bounds.bottom > bounds.top)
        .reduce(Bounds::union)
    else {
        return Placement {
            left,
            top,
            scale: 1.0,
        };
    };
    let across = (bounds.right - bounds.left).max(1.0);
    let down = (bounds.bottom - bounds.top).max(1.0);
    // Reserve page-space clearance for cosmetic pens even at very small scales.
    let available_width = 2.0_f32
        .mul_add(-UNITS_PER_SQUARE, width)
        .max(f32::MIN_POSITIVE);
    let available_height = 2.0_f32
        .mul_add(-UNITS_PER_SQUARE, height)
        .max(f32::MIN_POSITIVE);
    let scale = (available_width / across)
        .min(available_height / down)
        .clamp(f32::MIN_POSITIVE, 1.0);
    Placement {
        left: bounds.left.mul_add(
            -scale,
            f32::mul_add(across, -scale, width).mul_add(0.5, left),
        ),
        top: bounds
            .top
            .mul_add(-scale, f32::mul_add(down, -scale, height).mul_add(0.5, top)),
        scale,
    }
}

/// Document anchors. The print adapter supplies complete vector bounds.
#[must_use]
pub fn extent(document: &Document) -> Option<(Point, Point)> {
    let places = document
        .parts()
        .iter()
        .map(|part| part.at)
        .chain(
            document
                .wires()
                .iter()
                .flat_map(|wire| [wire.from, wire.to]),
        )
        .chain(
            document
                .shapes()
                .iter()
                .flat_map(|shape| [shape.from, shape.to]),
        )
        .chain(document.notes().iter().flat_map(|note| {
            std::iter::once(note.at).chain(note.marker.map(|marker| marker.reference))
        }));
    places.fold(None, |extent, point| {
        Some(extent.map_or((point, point), |(from, to): (Point, Point)| {
            (
                Point::new(from.x.min(point.x), from.y.min(point.y)),
                Point::new(to.x.max(point.x), to.y.max(point.y)),
            )
        }))
    })
}

/// A page without a symbol provider. Missing bodies are marked explicitly.
#[must_use]
pub fn to_svg(document: &Document, page: &PageSetup) -> String {
    to_svg_with_content(document, page, &BTreeMap::new())
}

/// The same page for preview and file output, with renderer-supplied content.
#[must_use]
pub fn to_svg_with_content(
    document: &Document,
    page: &PageSetup,
    content: &BTreeMap<Id, PrintItem>,
) -> String {
    let items = items(document, content);
    let placed = place_items(&items, page);
    let (across, down) = page.size_in_units();
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{across:.1}pt\" height=\"{down:.1}pt\" viewBox=\"0 0 {across:.1} {down:.1}\">\n<rect width=\"100%\" height=\"100%\" fill=\"white\"/>\n<g data-print-sheet=\"true\" transform=\"translate({} {}) scale({})\">\n",
        placed.left, placed.top, placed.scale
    );
    for item in items {
        out.push_str(&item.svg);
    }
    out.push_str("</g>\n</svg>\n");
    out
}

fn items(document: &Document, content: &BTreeMap<Id, PrintItem>) -> Vec<PrintItem> {
    let mut result = Vec::new();
    for wire in document.wires() {
        result.push(content.get(&wire.id).cloned().unwrap_or_else(|| {
            let (x1, y1) = at(wire.from); let (x2, y2) = at(wire.to);
            PrintItem { svg: format!("<line x1=\"{x1}\" y1=\"{y1}\" x2=\"{x2}\" y2=\"{y2}\" stroke=\"black\" stroke-width=\"0.8\"/>\n"), bounds: between(wire.from, wire.to).grow(0.4) }
        }));
    }
    for shape in document.shapes() {
        result.push(content.get(&shape.id).cloned().unwrap_or_else(|| {
            let bounds = between(shape.from, shape.to);
            let svg = match shape.kind {
                ShapeKind::Line => format!("<path d=\"M{} {}L{} {}\" fill=\"none\" stroke=\"black\"/>", at(shape.from).0, at(shape.from).1, at(shape.to).0, at(shape.to).1),
                ShapeKind::Rectangle => format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"black\"/>", bounds.left, bounds.top, bounds.right - bounds.left, bounds.bottom - bounds.top),
                ShapeKind::Ellipse => format!("<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"none\" stroke=\"black\"/>", f32::midpoint(bounds.left, bounds.right), f32::midpoint(bounds.top, bounds.bottom), (bounds.right - bounds.left) / 2.0, (bounds.bottom - bounds.top) / 2.0),
                kind => return text_item(&format!("Unsupported shape: {kind:?}"), bounds.left, bounds.top, 7.0),
            };
            PrintItem { svg, bounds: bounds.grow(1.0) }
        }));
    }
    for part in document.parts() {
        result.push(
            content
                .get(&part.id)
                .cloned()
                .unwrap_or_else(|| missing_part(part, document.native_component_class(part.id))),
        );
    }
    for note in document.notes() {
        let (x, y) = at(note.at);
        if let Some(marker) = note.marker {
            let (reference_x, reference_y) = at(marker.reference);
            result.push(PrintItem {
                svg: format!("<line x1=\"{x}\" y1=\"{y}\" x2=\"{reference_x}\" y2=\"{reference_y}\" stroke=\"black\" stroke-dasharray=\"4 3\"/>"),
                bounds: between(note.at, marker.reference).grow(0.5),
            });
        }
        if note.text_format.is_plain() && (note.is_parameter_text() || note.is_spice_command_text())
        {
            let mut line_y = y;
            let lines = if note.is_parameter_text() {
                crate::global_parameters::parameter_display_lines(&note.text)
            } else {
                note.text.lines().collect()
            };
            for line in lines {
                result.push(text_item(line, x, line_y, 7.0));
                line_y += 8.75;
            }
            continue;
        }
        result.push(content.get(&note.id).cloned().unwrap_or_else(|| {
            let text = if note.marker.is_some() && note.text.is_empty() {
                note.kind.default_text()
            } else {
                note.literal_display_text()
            };
            text_item(text, x, y, 7.0)
        }));
    }
    result
}

fn missing_part(part: &Part, class: Option<u16>) -> PrintItem {
    let (x, y) = at(part.at);
    let notice = class.map_or_else(
        || format!("Symbol unavailable: {}", part.kind),
        |class| format!("Native class 0x{class:04X}: symbol unavailable"),
    );
    let mut item = text_item(&notice, x, y + 48.0, 6.0);
    let _ = write!(
        item.svg,
        "<g data-print-unavailable-part=\"{}\"><rect x=\"{x}\" y=\"{y}\" width=\"24\" height=\"12\" fill=\"none\" stroke=\"black\"/></g>",
        part.id.number()
    );
    item.bounds = item.bounds.union(Bounds {
        left: x,
        top: y,
        right: x + 24.0,
        bottom: y + 26.0,
    });
    for (text, offset, size) in [
        (part.kind.as_str(), 9.0, 7.0),
        (part.label.as_str(), 23.0, 6.0),
        (part.value.as_str(), 35.0, 6.0),
    ] {
        let text = text_item(text, x, y + offset, size);
        item.svg.push_str(&text.svg);
        item.bounds = item.bounds.union(text.bounds);
    }
    for (name, pin) in part.pin_places() {
        let (px, py) = at(pin);
        let _ = write!(
            item.svg,
            "<circle data-print-pin=\"{}\" cx=\"{px}\" cy=\"{py}\" r=\"2\" fill=\"black\"/>",
            attribute(name)
        );
        item.bounds = item.bounds.union(Bounds {
            left: px - 2.0,
            top: py - 2.0,
            right: px + 2.0,
            bottom: py + 2.0,
        });
    }
    item
}

fn text_item(text: &str, x: f32, y: f32, size: f32) -> PrintItem {
    #[allow(
        clippy::cast_precision_loss,
        reason = "fallback labels have bounded document text lengths"
    )]
    let width = text.len() as f32 * size * 2.0;
    PrintItem {
        svg: format!(
            "<text x=\"{x}\" y=\"{y}\" font-family=\"sans-serif\" font-size=\"{size}\">{}</text>\n",
            escaped(text)
        ),
        bounds: Bounds {
            left: x,
            top: y - size,
            right: x + width,
            bottom: y + size,
        },
    }
}

fn between(from: Point, to: Point) -> Bounds {
    let (x1, y1) = at(from);
    let (x2, y2) = at(to);
    Bounds {
        left: x1.min(x2),
        top: y1.min(y2),
        right: x1.max(x2),
        bottom: y1.max(y2),
    }
}

fn at(point: Point) -> (f32, f32) {
    (
        whole(point.x) * UNITS_PER_SQUARE,
        whole(point.y) * UNITS_PER_SQUARE,
    )
}

#[allow(
    clippy::cast_precision_loss,
    reason = "drawing coordinates use f32 in both renderer backends"
)]
const fn whole(value: i32) -> f32 {
    value as f32
}

pub(crate) fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub(crate) fn attribute(text: &str) -> String {
    escaped(text).replace('"', "&quot;").replace('\'', "&apos;")
}

#[cfg(test)]
#[path = "schematic_drawing_tests.rs"]
mod schematic_drawing_tests;
