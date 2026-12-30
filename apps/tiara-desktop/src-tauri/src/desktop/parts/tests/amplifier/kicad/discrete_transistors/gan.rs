//! Pins and drawings of the gallium nitride transistors.

use super::{Component, Geometry, IEC_STYLE, Point};
use tiara_parts::drawing::Fill;

/// A source coordinate in micrometres.
type Vertex = (i32, i32);
/// A terminal and its pad numbers in ascending order.
type Pads = (&'static str, &'static [u16]);

struct Drawing {
    channel_x: i32,
    /// Start and end heights of each channel segment.
    channel: &'static [Vertex],
    drain_y: i32,
    source_y: i32,
    /// The Kelvin source lead, which ends at its junction.
    kelvin: &'static [Vertex],
    /// The filled arrow, then the open IEC arrow.
    arrows: [&'static [Vertex]; 2],
}

const GS66502: Drawing = Drawing {
    channel_x: 0,
    channel: &[(1_778, 889), (381, -381), (-889, -1_778)],
    drain_y: 1_270,
    source_y: -1_270,
    kelvin: &[],
    arrows: [
        &[(0, 0), (-1_016, 381), (-1_016, -381), (0, 0)],
        &[(-762, 381), (0, 0), (-762, -381)],
    ],
};
const GS66508: Drawing = Drawing {
    kelvin: &[(-2_540, -2_540), (1_270, -2_540), (1_270, -1_270)],
    ..GS66502
};
const PGA26: Drawing = Drawing {
    channel_x: 508,
    channel: &[(1_270, 2_540), (-635, 635)],
    drain_y: 1_905,
    source_y: 0,
    kelvin: &[
        (-2_540, -2_540),
        (-1_270, -2_540),
        (-1_270, -1_270),
        (2_540, -1_270),
    ],
    arrows: [
        &[(508, 0), (-508, 381), (-508, -381), (508, 0)],
        &[(-254, 381), (508, 0), (-254, -381)],
    ],
};
const SGT65: Drawing = Drawing {
    channel_x: 0,
    channel: &[(1_905, 889), (381, -381), (-889, -1_905)],
    drain_y: 1_397,
    source_y: -1_397,
    kelvin: &[(-2_540, -2_540), (1_778, -2_540), (1_778, -1_397)],
    arrows: [
        &[(508, -1_092), (1_270, -1_397), (508, -1_702), (508, -1_092)],
        &[(762, -1_016), (1_270, -1_397), (762, -1_778)],
    ],
};
const COOLGAN: Drawing = Drawing {
    channel_x: 254,
    channel: &[(1_905, 889), (381, -1_905)],
    drain_y: 1_270,
    source_y: -1_270,
    kelvin: &[(-2_540, -2_540), (1_270, -2_540), (1_270, -1_270)],
    arrows: [
        &[(254, 0), (-762, 381), (-762, -381), (254, 0)],
        &[(-762, 381), (254, 0), (-762, -381)],
    ],
};

const GS66502_PADS: &[Pads] = &[("D", &[1]), ("G", &[2]), ("S", &[3])];
const GS66508_PADS: &[Pads] = &[("D", &[1]), ("S", &[2]), ("G", &[3]), ("SS", &[4])];
const DFN_PADS: &[Pads] = &[
    ("D", &[1, 2, 3, 4]),
    ("S", &[5, 6, 9]),
    ("SK", &[7]),
    ("G", &[8]),
];
const SGT65_PADS: &[Pads] = &[
    ("S", &[1, 2]),
    ("KS", &[3]),
    ("G", &[4]),
    ("D", &[5, 6, 7, 8]),
];
const IGO60_PADS: &[Pads] = &[
    ("S", &[1, 2, 3, 4, 5, 6, 7, 21]),
    ("SK", &[8]),
    ("G", &[9, 10]),
    ("D", &[13, 14, 15, 16, 17, 18]),
    ("NC", &[11, 12, 19, 20]),
];
const IGOT60_PADS: &[Pads] = &[
    ("S", &[1, 2, 3, 4, 5, 6, 7]),
    ("SK", &[8]),
    ("G", &[9, 10]),
    ("D", &[13, 14, 15, 16, 17, 18]),
    ("NC", &[11, 12, 19, 20]),
];
const IGT_PADS: &[Pads] = &[("S", &[1]), ("SK", &[2]), ("G", &[3]), ("D", &[4])];

/// Unconnected pads sit apart so that they never join each other.
const NC_POSITIONS: [Vertex; 4] = [(-1_905, 1_270), (-1_270, 1_270), (-635, 1_270), (0, 1_270)];

fn part(name: &str) -> Option<(&'static Drawing, &'static [Pads])> {
    Some(match name {
        "GS66502B" | "GS66504B" => (&GS66502, GS66502_PADS),
        "GS66508B" => (&GS66508, GS66508_PADS),
        "PGA26E07BA" | "PGA26E19BA" => (&PGA26, DFN_PADS),
        "SGT65R65AL" => (&SGT65, SGT65_PADS),
        "IGLD60R070D1" | "IGLD60R190D1" => (&COOLGAN, DFN_PADS),
        "IGO60R070D1" => (&COOLGAN, IGO60_PADS),
        "IGOT60R070D1" => (&COOLGAN, IGOT60_PADS),
        "IGT60R070D1" | "IGT40R070D1_E8220" | "IGT60R190D1S" => (&COOLGAN, IGT_PADS),
        _ => return None,
    })
}

pub(super) fn contains(name: &str) -> bool {
    part(name).is_some()
}

pub(super) fn check(component: &Component, name: &str) {
    let Some((drawing, pads)) = part(name) else {
        panic!("{name} is not a known GaN transistor");
    };
    check_pads(component, name, pads);
    check_drawing(component, name, drawing);
}

/// Converts micrometres to the mapper's nanometres.
const fn at((x, y): Vertex) -> Point {
    [x * 1_000, y * 1_000]
}

fn path(vertices: &[Vertex]) -> Vec<Point> {
    vertices.iter().copied().map(at).collect()
}

fn check_pads(component: &Component, name: &str, pads: &[Pads]) {
    let count: usize = pads.iter().map(|(_, numbers)| numbers.len()).sum();
    assert_eq!(component.pins.len(), count, "{name} pad count");
    for &(role, numbers) in pads {
        for (index, number) in numbers.iter().enumerate() {
            let number = number.to_string();
            let pad = component
                .pins
                .iter()
                .find(|pad| pad.number == number)
                .unwrap_or_else(|| panic!("{name} pad {number} is missing"));
            let (vertex, angle, length, kind) = match role {
                "D" => ((2_540, 5_080), 270, 2_540_000, "passive"),
                "S" => ((2_540, -5_080), 90, 2_540_000, "passive"),
                "G" => ((-5_080, 0), 0, 2_540_000, "input"),
                "NC" => (NC_POSITIONS[index], 0, 0, "no_connect"),
                _ => ((-5_080, -2_540), 0, 2_540_000, "passive"),
            };
            let position: Point = at(vertex);
            assert_eq!(pad.name, role, "{name} pad {number} terminal");
            assert_eq!((pad.unit, pad.style), (1, 0), "{name} pad {number} view");
            assert_eq!(pad.position_nm, position, "{name} pad {number} position");
            assert_eq!(pad.length_nm, length, "{name} pad {number} length");
            assert_eq!(pad.angle, angle, "{name} pad {number} rotation");
            assert_eq!(pad.electrical, kind, "{name} pad {number} type");
            assert_eq!(pad.shape, "line", "{name} pad {number} shape");
            // Only the lowest number of a stack shows. NC pads never do.
            let hidden = role == "NC" || index > 0;
            assert_eq!(pad.hidden, hidden, "{name} pad {number} visibility");
        }
    }
}

fn check_drawing(component: &Component, name: &str, drawing: &Drawing) {
    let x = drawing.channel_x;
    let (drain, source) = (drawing.drain_y, drawing.source_y);
    let mut expected = vec![
        path(&[(-2_540, 0), (x, 0)]),
        path(&[(x, drain), (2_540, drain), (2_540, 2_540)]),
        path(&[(x, source), (2_540, source), (2_540, -2_540)]),
    ];
    expected.extend(
        drawing
            .channel
            .iter()
            .map(|&(from, to)| path(&[(x, from), (x, to)])),
    );
    if !drawing.kelvin.is_empty() {
        expected.push(path(drawing.kelvin));
    }
    let junction: Vec<Point> = drawing.kelvin.last().copied().map(at).into_iter().collect();

    let [filled, open] = drawing.arrows;
    for (style, arrow, fill) in [(1, filled, Fill::Outline), (IEC_STYLE, open, Fill::None)] {
        let graphics: Vec<_> = component
            .artwork
            .graphics
            .iter()
            .filter(|graphic| graphic.style == style && (graphic.unit == 0 || graphic.unit == 1))
            .collect();
        let lines: Vec<_> = graphics
            .iter()
            .filter_map(|graphic| match &graphic.geometry {
                Geometry::Polyline { points } => Some((points.as_slice(), &graphic.fill)),
                _ => None,
            })
            .collect();
        // Every conductor once, plus the arrow and nothing else.
        assert_eq!(
            lines.len(),
            expected.len() + 1,
            "{name} style {style} lines"
        );
        for (index, line) in expected.iter().enumerate() {
            let found = lines
                .iter()
                .any(|(points, shade)| *points == line.as_slice() && **shade == Fill::None);
            assert!(found, "{name} style {style} lacks conductor {index}");
        }
        let arrow = path(arrow);
        let Some((_, arrow_fill)) = lines.iter().find(|(points, _)| *points == arrow.as_slice())
        else {
            panic!("{name} style {style} arrow is missing or misplaced");
        };
        assert_eq!(**arrow_fill, fill, "{name} style {style} arrow fill");
        let circles = graphics
            .iter()
            .filter_map(|graphic| match &graphic.geometry {
                Geometry::Circle {
                    center,
                    radius_nm: 177_800,
                } if graphic.fill == Fill::Outline => Some(center),
                Geometry::Polyline { .. } => None,
                _ => panic!("{name} style {style} unexpected graphic"),
            });
        assert!(circles.eq(junction.iter()), "{name} style {style} junction");
    }
}
