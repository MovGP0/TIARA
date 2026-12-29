//! Drafts can carry validated timing models without an installed symbol
//! library. Only draw a model when the saved pin geometry matches the glyph.
use super::{Document, Figure, Part, PartSymbol, Place, ShapeMode, SymbolDrawing, project_part};
use tiara_circuit::{
    ddb_device::Facing,
    ddb_graphics::{Shape, Text},
    schematic_document::{DigitalModel, Point},
    schematic_file::digital::{self, Device, GateModel},
};

const fn outline(from: Place, to: Place) -> Figure {
    Figure::Shape(Shape {
        mode: ShapeMode::Rectangle,
        from,
        to,
        stroke: [0; 3],
        fill: None,
        width: 0,
    })
}

const fn point(x: i16, y: i16) -> Place {
    Place { x, y }
}

const fn line(x: i16, y: i16, x2: i16, y2: i16) -> Figure {
    Figure::Line {
        from: point(x, y),
        to: point(x2, y2),
    }
}

pub(super) fn draft(part: &Part, doc: &Document, class: u16) -> Option<PartSymbol> {
    let (name, figures) = match part.pins.as_slice() {
        [pin]
            if tiara_circuit::stock_components::kind_for_native_tag(class) == Some("Output")
                && pin.name == "1"
                && pin.offset == Point::default()
                && pin.facing == Facing::Left =>
        {
            ("Output", output_marker())
        }
        [pin]
            if class == digital::SINGLE_PULSE
                && pin.name == "1"
                && pin.offset == Point::default()
                && pin.facing == Facing::Right
                && part.native_pulse_sequence().is_some() =>
        {
            ("Pulse source", pulse_source())
        }
        [a, y]
            if a.facing == Facing::Left
                && y.facing == Facing::Right
                && a.offset == Point::new(-3, 0)
                && y.offset == Point::new(3, 0)
                && matches!(
                    doc.digital_binding(part)?.1.model,
                    DigitalModel::Device(Device::Gate(GateModel::Sn7404))
                ) =>
        {
            ("SN7404", inverter())
        }
        [a, b, y]
            if a.facing == Facing::Left
                && b.facing == Facing::Left
                && y.facing == Facing::Right
                && a.offset == Point::new(-3, -2)
                && b.offset == Point::new(-3, 2)
                && y.offset == Point::new(3, 0) =>
        {
            let (name, mark) = match doc.digital_binding(part)?.1.model {
                DigitalModel::Device(Device::Gate(GateModel::Sn7432)) => ("SN7432", "≥1"),
                DigitalModel::Device(Device::Gate(GateModel::Sn7408)) => ("SN7408", "&"),
                _ => return None,
            };
            (
                name,
                vec![
                    outline(point(-16, -22), point(16, 22)),
                    line(-24, -16, -16, -16),
                    line(-24, 16, -16, 16),
                    line(16, 0, 24, 0),
                    Figure::Text(Text::owned(mark.into(), point(-8, -4))),
                ],
            )
        }
        _ => return None,
    };
    let drawing = SymbolDrawing {
        designator: String::new(),
        pins: part.pins.clone(),
        figures,
    };
    let mut symbol = project_part(part.id.number(), Some(class), Some(&drawing), &part.pins);
    name.clone_into(&mut symbol.name);
    Some(symbol)
}

fn output_marker() -> Vec<Figure> {
    vec![
        line(0, 0, 8, 0),
        Figure::Polyline {
            points: vec![
                point(8, -8),
                point(24, -8),
                point(32, 0),
                point(24, 8),
                point(8, 8),
                point(8, -8),
            ],
        },
    ]
}

fn inverter() -> Vec<Figure> {
    vec![
        outline(point(-14, -14), point(12, 14)),
        line(-24, 0, -14, 0),
        Figure::Shape(Shape {
            mode: ShapeMode::Ellipse,
            from: point(12, -4),
            to: point(20, 4),
            stroke: [0; 3],
            fill: None,
            width: 0,
        }),
        line(20, 0, 24, 0),
        Figure::Text(Text::owned("1".into(), point(-5, -4))),
    ]
}

fn pulse_source() -> Vec<Figure> {
    vec![
        outline(point(-40, -10), point(-9, 10)),
        line(-9, 0, 0, 0),
        Figure::Polyline {
            points: vec![
                point(-36, 5),
                point(-30, 5),
                point(-30, -5),
                point(-19, -5),
                point(-19, 5),
                point(-13, 5),
            ],
        },
    ]
}
