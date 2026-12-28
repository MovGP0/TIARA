//! Shared IEC 60617 rectifier marker checks for AC-DC converter symbols.

use super::enabled_ldo::{Pin, import};
use super::wiring::verify_wired_styles;
use super::{Asset, Item};
use std::{collections::BTreeSet, path::Path};
use tiara_parts::drawing::{Drawing, Fill, Geometry, Graphic};

const PITCH: i32 = 2_540_000;
const MARK: i32 = 1_440_000;
const STROKE: i32 = 152_400;

/// Widest supported body half width, four pin pitches or 10.16 mm.
const WIDE: i32 = 4 * PITCH;

/// Parts whose wide body carries the marker half a pitch left of centre.
const SHIFTED_PARTS: [&str; 2] = ["TMLM04225", "TMLM04253"];

/// Leftward marker offset for the shifted parts, half a pin pitch.
const SHIFT: i32 = PITCH / 2;

type Nm = [i32; 2];

/// IEC 60617 rectifier marker, a 2.88 mm frame with a diagonal, two AC arcs
/// and DC strokes.
const MARK_BOX: [Nm; 2] = [[-MARK, MARK], [MARK, -MARK]];

static MARK_LINES: [[Nm; 2]; 4] = [
    [[-MARK, -MARK], [MARK, MARK]],
    [[100_000, -450_000], [1_100_000, -450_000]],
    [[100_000, -850_000], [420_000, -850_000]],
    [[780_000, -850_000], [1_100_000, -850_000]],
];

const MARK_ARCS: [[Nm; 3]; 2] = [
    [
        [-1_100_000, 650_000],
        [-850_000, 900_000],
        [-600_000, 650_000],
    ],
    [
        [-600_000, 650_000],
        [-350_000, 400_000],
        [-100_000, 650_000],
    ],
];

#[derive(Default)]
struct Shapes<'a> {
    boxes: Vec<[Nm; 2]>,
    lines: Vec<&'a [Nm]>,
    arcs: Vec<[Nm; 3]>,
}

// Moves every point horizontally by `dx` nanometres.
fn shifted<const N: usize>(points: [Nm; N], dx: i32) -> [Nm; N] {
    points.map(|[x, y]| [x + dx, y])
}

// The horizontal marker offset for a part. Only the listed parts move their
// marker, and only on the wide body, while every body stays centred.
fn marker_offset(name: &str, half_width: i32) -> Result<i32, String> {
    if !SHIFTED_PARTS.contains(&name) {
        return Ok(0);
    }
    if half_width == WIDE {
        Ok(-SHIFT)
    } else {
        Err(format!(
            "{name} needs body half width {WIDE} nm, got {half_width}"
        ))
    }
}

// Every marker primitive is a thin open stroke without fill.
fn shapes<'a>(
    name: &str,
    graphics: &'a [Graphic],
    mark_box: [Nm; 2],
) -> Result<Shapes<'a>, String> {
    let mut found = Shapes::default();
    for graphic in graphics {
        let marked = match &graphic.geometry {
            Geometry::Rectangle { start, end } => {
                found.boxes.push([*start, *end]);
                [*start, *end] == mark_box
            }
            Geometry::Polyline { points } => {
                found.lines.push(points.as_slice());
                true
            }
            Geometry::Arc { start, mid, end } => {
                found.arcs.push([*start, *mid, *end]);
                true
            }
            _ => return Err(format!("{name} unexpected graphic")),
        };
        if marked {
            assert_eq!(graphic.stroke.width_nm, STROKE, "{name} marker stroke");
            assert_eq!(graphic.fill, Fill::None, "{name} marker fill");
        }
    }
    Ok(found)
}

// The body edges sit exactly at the given half width on both sides of the
// origin and the body surrounds the marker vertically.
fn body_fits(rect: [Nm; 2], half_width: i32) -> bool {
    let [[x0, y0], [x1, y1]] = rect;
    let (left, right) = (x0.min(x1), x0.max(x1));
    let (bottom, top) = (y0.min(y1), y0.max(y1));
    left == -half_width && right == half_width && bottom < -MARK && top > MARK
}

/// Checks the rectifier marker and a body whose vertical edges lie exactly at
/// `-half_width` and `half_width` nanometres, for example `7_620_000` for a
/// 15.24 mm wide body or `10_160_000` for a 20.32 mm wide body. The half
/// width must clear the marker and stay within four pin pitches. The body is
/// always centred. For TMLM04225 and TMLM04253 on the wide body the marker
/// frame and all marker strokes sit 1.27 mm left of centre.
pub(super) fn check_marker(name: &str, drawing: &Drawing, half_width: i32) -> Result<(), String> {
    if half_width <= MARK || half_width > WIDE {
        return Err(format!("{name} body half width {half_width} nm"));
    }
    let dx = marker_offset(name, half_width)?;
    let mark_box = shifted(MARK_BOX, dx);
    let graphics = &drawing.artwork.graphics;
    assert_eq!(graphics.len(), 8, "{name} graphics");
    let mut found = shapes(name, graphics, mark_box)?;
    assert_eq!(found.boxes.len(), 2, "{name} rectangles");
    assert!(found.boxes.contains(&mark_box), "{name} marker frame");
    let body = found
        .boxes
        .iter()
        .find(|rect| **rect != mark_box)
        .ok_or_else(|| format!("{name} has no body"))?;
    assert!(
        body_fits(*body, half_width),
        "{name} body {body:?} half width {half_width}"
    );
    found.lines.sort_unstable();
    let mut expected_lines = MARK_LINES.map(|line| shifted(line, dx));
    expected_lines.sort_unstable();
    let lines: Vec<&[Nm]> = expected_lines.iter().map(<[Nm; 2]>::as_slice).collect();
    assert_eq!(found.lines, lines, "{name} marker strokes");
    found.arcs.sort_unstable();
    let mut arcs = MARK_ARCS.map(|arc| shifted(arc, dx));
    arcs.sort_unstable();
    assert_eq!(found.arcs, arcs, "{name} marker arcs");
    Ok(())
}

pub(super) const UP: i32 = 1;
pub(super) const MID: i32 = 0;
pub(super) const DOWN: i32 = -1;
/// Side and row of a visible endpoint in pitches.
type Grid = [i32; 2];

/// A raw pin record with its visible endpoint, absent for hidden pads.
pub(super) struct Lead {
    pin: Pin,
    at: Option<Grid>,
}

impl Lead {
    const fn number(&self) -> &'static str {
        let (number, ..) = self.pin;
        number
    }
}

pub(super) const fn ac(number: &'static str, name: &'static str, row: i32) -> Lead {
    Lead {
        pin: (number, name, "power_in", false),
        at: Some([-1, row]),
    }
}

pub(super) const fn cap(number: &'static str, name: &'static str, row: i32) -> Lead {
    Lead {
        pin: (number, name, "passive", false),
        at: Some([-1, row]),
    }
}

pub(super) const fn dc(number: &'static str, name: &'static str, row: i32) -> Lead {
    Lead {
        pin: (number, name, "power_out", false),
        at: Some([1, row]),
    }
}

pub(super) const fn trim(number: &'static str) -> Lead {
    Lead {
        pin: (number, "Trim", "passive", false),
        at: Some([1, MID]),
    }
}

pub(super) const fn nc(number: &'static str) -> Lead {
    Lead {
        pin: (number, "NC", "no_connect", true),
        at: None,
    }
}

fn find<'a>(items: &'a [Item], name: &str) -> Result<&'a Item, String> {
    let mut matches = items.iter().filter(|item| item.name == name);
    let item = matches.next().ok_or_else(|| format!("{name} is missing"))?;
    if matches.next().is_some() {
        return Err(format!("{name} appears twice"));
    }
    Ok(item)
}

pub(super) fn check_module<const N: usize>(
    items: &[Item],
    name: &str,
    saved: &Path,
    leads: &[Lead],
    reach: i32,
    expected: [(&str, String); N],
) -> Result<(), String> {
    let item = find(items, name)?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    assert_eq!(symbol.field("Reference"), "U", "{name} Reference");
    for (field, value) in expected {
        assert_eq!(symbol.field(field), value.as_str(), "{name} {field}");
    }
    let pins: Vec<Pin> = leads.iter().map(|lead| lead.pin).collect();
    import(item, &pins)?;
    let drawing = verify_wired_styles(item, 1, saved)?;
    check_leads(name, leads, reach, &drawing)?;
    check_marker(name, &drawing, (reach - 1) * PITCH)
}

// Visible leads keep their original endpoints, angles and a single pitch length.
fn check_leads(name: &str, leads: &[Lead], reach: i32, drawing: &Drawing) -> Result<(), String> {
    let visible: BTreeSet<&str> = leads
        .iter()
        .filter(|lead| lead.at.is_some())
        .map(Lead::number)
        .collect();
    let drawn: BTreeSet<&str> = drawing.pins.iter().map(|pin| pin.number.as_str()).collect();
    assert_eq!(drawing.pins.len(), visible.len(), "{name} visible pins");
    assert_eq!(drawn, visible, "{name} visible pads");
    for terminal in &drawing.pins {
        let number = terminal.number.as_str();
        let [side, row] = leads
            .iter()
            .find(|lead| lead.number() == number)
            .and_then(|lead| lead.at)
            .ok_or_else(|| format!("{name} unexpected pad {number}"))?;
        let angle = if side < 0 { 0 } else { 180 };
        assert_eq!(
            terminal.position_nm,
            [side * reach * PITCH, row * PITCH],
            "{name} pad {number} endpoint"
        );
        assert_eq!(terminal.angle, angle, "{name} pad {number} angle");
        assert_eq!(terminal.length_nm, PITCH, "{name} pad {number} length");
    }
    Ok(())
}
