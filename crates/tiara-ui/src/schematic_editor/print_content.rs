//! Prepared print content. Class identity and saved terminals remain
//! authoritative; symbol lookup only reads the prepared library cache.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use iced::{Color, Point, Vector};
use tiara_core::ddb_device::Figure;
use tiara_core::schematic_document::{Id, Part, Rotation};
use tiara_core::schematic_drawing::{Bounds, PrintItem, UNITS_PER_SQUARE};
use tiara_core::symbol_library::SymbolDrawing;

use super::SchematicEditor;
use super::svg_surface::{SvgSurface, escaped};

const SCALE: f32 = UNITS_PER_SQUARE / super::GRID_STEP;

impl SchematicEditor {
    /// Read before view/print production, including all imported macro bodies.
    pub(super) fn warm_print_symbols(&mut self) {
        let mut symbols = Vec::new();
        for circuit in self.workspace.all() {
            collect_symbols(circuit.sheet().document(), self, &mut symbols);
        }
        for symbol in symbols {
            let _ = self.symbols.drawing_of(&symbol);
        }
    }

    pub(super) fn print_content(&self) -> BTreeMap<Id, PrintItem> {
        let document = self.sheet().document();
        let mut content = BTreeMap::new();
        for part in document.parts() {
            let class = document.native_component_class(part.id);
            content.insert(
                part.id,
                part_item(part, class, self.cached_part_drawing(part)),
            );
        }
        for shape in document.shapes() {
            let mut surface = SvgSurface::default();
            let geometry =
                super::shape_drawing(shape.kind, shape.from, shape.to, Color::BLACK).primitives;
            if geometry.is_empty() {
                surface.text(
                    &format!("Unsupported shape: {:?}", shape.kind),
                    point(shape.from),
                    7.0,
                );
            } else {
                for drawing in geometry {
                    surface.drawing(&drawing, SCALE);
                }
            }
            content.insert(shape.id, surface.finish());
        }
        for wire in document.wires() {
            let mut surface = SvgSurface::default();
            for drawing in super::wire_drawing(wire.from, wire.to, Color::BLACK).primitives {
                surface.drawing(&drawing, SCALE);
            }
            content.insert(wire.id, surface.finish());
        }
        for note in document.notes() {
            let mut surface = SvgSurface::default();
            surface.text(note.literal_display_text(), point(note.at), 7.0);
            content.insert(note.id, surface.finish());
        }
        content
    }
}

fn collect_symbols(
    document: &tiara_core::schematic_document::Document,
    editor: &SchematicEditor,
    symbols: &mut Vec<tiara_core::device_catalogue::Symbol>,
) {
    for part in document.parts() {
        let symbol = part
            .catalogue
            .as_ref()
            .map(|identity| identity.symbol.clone())
            .or_else(|| {
                part.registry
                    .as_ref()
                    .map(|identity| identity.symbol.clone())
            })
            .or_else(|| {
                document.native_component_class(part.id).map_or_else(
                    || editor.symbol_for(&part.kind),
                    |class| {
                        tiara_core::stock_components::kind_for_native_tag(class)
                            .and_then(tiara_core::symbol_library::stock_symbol)
                    },
                )
            });
        if let Some(symbol) = symbol {
            if !symbols.contains(&symbol) {
                symbols.push(symbol);
            }
        }
        if let Some(body) = document.macro_body(part.id) {
            collect_symbols(body, editor, symbols);
        }
    }
}

pub(super) fn part_item(
    part: &Part,
    class: Option<u16>,
    drawing: Option<&SymbolDrawing>,
) -> PrintItem {
    let mut surface = SvgSurface::default();
    let at = point(part.at);
    let mut notices = Vec::new();
    let _ = write!(
        surface.svg,
        "<g data-print-part=\"{}\" data-source-class=\"{}\"><title>{}</title><desc>{}</desc>",
        part.id.number(),
        class.map_or_else(|| "none".to_owned(), |class| format!("0x{class:04X}")),
        escaped(&part.label),
        escaped(&part.value)
    );
    let own = (class.is_none() && part.catalogue.is_none() && part.registry.is_none())
        .then(|| tiara_core::draft_symbols::definition(&part.kind))
        .flatten()
        .filter(|definition| definition.matches(part));
    if let Some(own) = own {
        let bounds = orient_bounds(own.bounds.grow(0.9), part).translated(at.x, at.y);
        surface.raw(&format!("<g data-draft-kind=\"{}\" transform=\"translate({} {}) rotate({}) scale({} 1)\" fill=\"none\" stroke=\"black\" stroke-width=\"1.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{}</g>", escaped(&part.kind), at.x, at.y, part.rotation.degrees(), if part.mirrored { -1 } else { 1 }, own.svg()), bounds);
    } else if let Some(drawing) = drawing {
        if let Some(mirror_body) = super::symbol_alignment(part, drawing) {
            let figures = drawing
                .figures
                .iter()
                .filter(|figure| !matches!(figure, Figure::Pin { .. }))
                .cloned()
                .collect::<Vec<_>>();
            if let Some(item) = super::symbol_drawing(
                &figures,
                part.rotation,
                part.mirrored ^ mirror_body,
                SCALE,
                Color::BLACK,
            ) {
                for mut primitive in item.primitives {
                    primitive.translate(Vector::new(at.x, at.y));
                    surface.drawing(&primitive, 1.0);
                }
            }
            notices.extend(super::native_notices(&drawing.figures));
        } else {
            notices.push("Symbol geometry differs from saved pins.".to_owned());
        }
    } else {
        notices.push(class.map_or_else(
            || format!("Symbol unavailable: {}", part.kind),
            |class| format!("Native class 0x{class:04X}: symbol unavailable"),
        ));
    }
    for (name, pin) in part.pin_places() {
        let pin = point(pin);
        surface.raw(
            &format!(
                "<circle data-print-pin=\"{}\" cx=\"{}\" cy=\"{}\" r=\"2.5\" fill=\"black\"/>",
                escaped(name),
                pin.x,
                pin.y
            ),
            Bounds {
                left: pin.x - 2.5,
                top: pin.y - 2.5,
                right: pin.x + 2.5,
                bottom: pin.y + 2.5,
            },
        );
    }
    let body = surface.bounds.unwrap_or(Bounds {
        left: at.x,
        top: at.y,
        right: at.x,
        bottom: at.y,
    });
    surface.text(&part.label, Point::new(body.left, body.top - 16.0), 6.0);
    surface.text(&part.value, Point::new(body.left, body.top - 8.0), 6.0);
    let mut y = body.bottom + 5.0;
    if part.hidden {
        notices.push("out of circuit".into());
    }
    for notice in notices {
        surface.text(&notice, Point::new(body.left, y), 6.0);
        y += 9.0;
    }
    surface.svg.push_str("</g>");
    surface.finish()
}

fn orient_bounds(bounds: Bounds, part: &Part) -> Bounds {
    let mut result: Option<Bounds> = None;
    for (x, y) in [
        (bounds.left, bounds.top),
        (bounds.left, bounds.bottom),
        (bounds.right, bounds.top),
        (bounds.right, bounds.bottom),
    ] {
        let x = if part.mirrored { -x } else { x };
        let (x, y) = match part.rotation {
            Rotation::None => (x, y),
            Rotation::Quarter => (-y, x),
            Rotation::Half => (-x, -y),
            Rotation::ThreeQuarters => (y, -x),
        };
        let corner = Bounds {
            left: x,
            top: y,
            right: x,
            bottom: y,
        };
        result = Some(result.map_or(corner, |previous| previous.union(corner)));
    }
    result.unwrap_or(bounds)
}

#[allow(
    clippy::cast_precision_loss,
    reason = "document coordinates use the renderer's f32 coordinate range"
)]
fn point(point: tiara_core::schematic_document::Point) -> Point {
    Point::new(
        point.x as f32 * UNITS_PER_SQUARE,
        point.y as f32 * UNITS_PER_SQUARE,
    )
}
