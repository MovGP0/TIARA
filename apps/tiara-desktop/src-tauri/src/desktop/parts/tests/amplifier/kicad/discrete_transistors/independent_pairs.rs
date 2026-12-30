//! Pins and key geometry of the dual MOSFETs drawn as two separate units.

use super::{Component, Geometry, IEC_STYLE, Point};

/// Where a pin sits: gate on the left, channel ends above and below.
#[derive(Clone, Copy)]
enum End {
    Gate,
    Top,
    Bottom,
}

/// The back-to-back diodes between gate and source.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Clamp {
    Absent,
    CommonCathode,
    CommonAnode,
}

/// Name, unit and place of pads 1 to 6, in order.
type Pads = [(&'static str, u16, End); 6];

struct Part {
    name: &'static str,
    pads: Pads,
    /// Unit 2 is a P-channel device with its source at the top.
    complementary: bool,
    /// The body diode has a breakdown cathode.
    avalanche: bool,
    clamp: Clamp,
}

const DUAL_N: Pads = [
    ("S", 1, End::Bottom),
    ("G", 1, End::Gate),
    ("D", 2, End::Top),
    ("S", 2, End::Bottom),
    ("G", 2, End::Gate),
    ("D", 1, End::Top),
];

const PARTS: &[Part] = &[
    Part {
        name: "BSD235C",
        pads: [
            ("SN", 1, End::Bottom),
            ("GN", 1, End::Gate),
            ("DP", 2, End::Bottom),
            ("SP", 2, End::Top),
            ("GP", 2, End::Gate),
            ("DN", 1, End::Top),
        ],
        complementary: true,
        avalanche: true,
        clamp: Clamp::Absent,
    },
    Part {
        name: "PMDT290UCE",
        pads: [
            ("S1", 1, End::Bottom),
            ("G1", 1, End::Gate),
            ("D2", 2, End::Bottom),
            ("S2", 2, End::Top),
            ("G2", 2, End::Gate),
            ("D1", 1, End::Top),
        ],
        complementary: true,
        avalanche: false,
        clamp: Clamp::CommonCathode,
    },
    Part {
        name: "FDG1024NZ",
        pads: DUAL_N,
        complementary: false,
        avalanche: false,
        clamp: Clamp::CommonAnode,
    },
    Part {
        name: "BSD840N",
        pads: DUAL_N,
        complementary: false,
        avalanche: true,
        clamp: Clamp::Absent,
    },
    Part {
        name: "FDG6335N",
        pads: DUAL_N,
        complementary: false,
        avalanche: false,
        clamp: Clamp::Absent,
    },
    Part {
        name: "FDMC8032L",
        pads: [
            ("G1", 1, End::Gate),
            ("S1", 1, End::Bottom),
            ("S2", 2, End::Bottom),
            ("G2", 2, End::Gate),
            ("D1", 1, End::Top),
            ("D2", 2, End::Top),
        ],
        complementary: false,
        avalanche: true,
        clamp: Clamp::Absent,
    },
];

pub(super) fn contains(name: &str) -> bool {
    PARTS.iter().any(|part| part.name == name)
}

pub(super) fn check(component: &Component, name: &str) {
    let Some(part) = PARTS.iter().find(|part| part.name == name) else {
        panic!("{name} is not an independent pair");
    };
    check_pins(component, part);
    for unit in [1, 2] {
        for iec in [false, true] {
            check_unit(component, part, unit, iec);
        }
    }
}

/// A point given in micrometres, so source millimetres stay whole numbers.
const fn at(x: i32, y: i32) -> Point {
    [x * 1_000, y * 1_000]
}

fn check_pins(component: &Component, part: &Part) {
    let name = part.name;
    assert_eq!(component.pins.len(), part.pads.len(), "{name} pad count");
    for (index, (role, unit, end)) in part.pads.iter().enumerate() {
        let number = (index + 1).to_string();
        let pad = component
            .pins
            .iter()
            .find(|pad| pad.number == number)
            .unwrap_or_else(|| panic!("{name} pad {number} is missing"));
        let (position, angle, kind) = match end {
            End::Gate => (at(-5_080, 0), 0, "input"),
            End::Top => (at(2_540, 5_080), 270, "passive"),
            End::Bottom => (at(2_540, -5_080), 90, "passive"),
        };
        assert_eq!(pad.name, *role, "{name} pad {number} name");
        assert_eq!(
            (pad.unit, pad.style),
            (*unit, 0),
            "{name} pad {number} view"
        );
        assert_eq!(pad.position_nm, position, "{name} pad {number} position");
        assert_eq!(pad.length_nm, 2_540_000, "{name} pad {number} length");
        assert_eq!(pad.angle, angle, "{name} pad {number} rotation");
        assert_eq!(pad.electrical, kind, "{name} pad {number} type");
        assert_eq!(pad.shape, "line", "{name} pad {number} shape");
        assert!(!pad.hidden, "{name} pad {number} is hidden");
    }
}

fn check_unit(component: &Component, part: &Part, unit: u16, iec: bool) {
    let view = if iec { "IEC" } else { "standard" };
    let label = format!("{} unit {unit} {view}", part.name);
    let style = if iec { IEC_STYLE } else { 1 };
    let mut lines: Vec<&[Point]> = Vec::new();
    let mut junctions = Vec::new();
    for graphic in &component.artwork.graphics {
        if graphic.style != style || (graphic.unit != 0 && graphic.unit != unit) {
            continue;
        }
        match &graphic.geometry {
            Geometry::Polyline { points } => lines.push(points.as_slice()),
            Geometry::Circle { center, .. } => junctions.push(*center),
            _ => {}
        }
    }
    let p_channel = part.complementary && unit == 2;
    // The side of the source: above for P-channel, below for N-channel.
    let source = if p_channel { 1 } else { -1 };
    let clamped = part.clamp != Clamp::Absent;

    let mut expected = vec![at(2_540, 1_524), at(2_540, -1_524)];
    if clamped {
        expected.extend([at(-1_524, 0), at(2_540, source * 2_540)]);
    }
    assert_eq!(junctions.len(), expected.len(), "{label}: junction count");
    for point in &expected {
        assert!(junctions.contains(point), "{label}: junction {point:?}");
    }
    // Body diode, filled substrate arrow (standard only) and clamp diodes.
    let closed = lines
        .iter()
        .filter(|line| line.len() == 4 && line.first() == line.last())
        .count();
    let triangles = 1 + usize::from(!iec) + 2 * usize::from(clamped);
    assert_eq!(closed, triangles, "{label}: triangle count");

    check_channel(&lines, &label, p_channel, iec);
    check_insulation(&lines, &label, source, clamped);
    check_body_diode(&lines, &label, p_channel, iec, part.avalanche);
    check_clamp(&lines, &label, source, iec, part.clamp);
}

/// Gate, three channel segments, terminal leads and the substrate arrow.
fn check_channel(lines: &[&[Point]], label: &str, p_channel: bool, iec: bool) {
    let wire = |what: &str, path: &[(i32, i32)]| {
        assert!(has_wire(lines, path), "{label}: {what}");
    };
    let source = if p_channel { 1 } else { -1 };
    wire("gate bar", &[(254, -1_905), (254, 1_905)]);
    wire("upper channel", &[(762, 1_143), (762, 1_905)]);
    wire("middle channel", &[(762, -381), (762, 381)]);
    wire("lower channel", &[(762, -1_905), (762, -1_143)]);
    wire(
        "drain lead",
        &[(2_540, -source * 1_524), (2_540, -source * 2_540)],
    );
    wire(
        "substrate to source",
        &[(762, 0), (2_540, 0), (2_540, source * 2_540)],
    );
    // The arrow points at an N channel and away from a P channel.
    let tip = if p_channel { 2_032 } else { 1_016 };
    if iec {
        let bend = if p_channel { -508 } else { -381 };
        let end = source * 1_905;
        wire(
            "gate lead",
            &[(-2_540, 0), (bend, 0), (bend, end), (254, end)],
        );
        let arrow = [(1_524, 381), (tip, 0), (1_524, -381)];
        assert!(has_line(lines, &arrow), "{label}: substrate arrow");
    } else {
        wire("gate lead", &[(-2_540, 0), (254, 0)]);
        let tail = if p_channel { 1_270 } else { 2_032 };
        let arrow = [(tip, 0), (tail, 381), (tail, -381)];
        assert!(has_triangle(lines, arrow), "{label}: substrate arrow");
    }
}

/// Only a clamp's source wire, clear of the channel, may cross the gate gap.
fn check_insulation(lines: &[&[Point]], label: &str, source: i32, clamped: bool) {
    for segment in lines.iter().flat_map(|line| line.windows(2)) {
        let left = segment[0][0].min(segment[1][0]);
        let right = segment[0][0].max(segment[1][0]);
        if right > 254_000 && left < 762_000 {
            let on_source = segment.iter().all(|point| point[1] == source * 2_540_000);
            assert!(
                clamped && on_source,
                "{label}: gate gap crossed by {segment:?}"
            );
        }
    }
}

/// The cathode is at the top: the N-channel drain or the P-channel source.
fn check_body_diode(lines: &[&[Point]], label: &str, p_channel: bool, iec: bool, avalanche: bool) {
    let (x, bar, half, base) = match (p_channel, iec) {
        (true, _) => (3_810, 508, 432, -381),
        (false, true) => (3_556, 381, 381, -254),
        (false, false) => (3_302, 381, 381, -254),
    };
    let wired = if p_channel && !iec {
        // This wire stops at the cathode and anode instead of passing through.
        has_wire(lines, &[(762, 1_524), (x, 1_524), (x, 381)])
            && has_wire(lines, &[(762, -1_524), (x, -1_524), (x, base)])
    } else {
        has_wire(
            lines,
            &[(762, 1_524), (x, 1_524), (x, -1_524), (762, -1_524)],
        )
    };
    assert!(wired, "{label}: body diode wire");
    let body = [(x, 381), (x - half, base), (x + half, base)];
    assert!(has_triangle(lines, body), "{label}: body diode direction");
    let bar = if iec && avalanche { 635 } else { bar };
    let (left, right) = (x - bar, x + bar);
    let mut cathode = vec![(left, 381), (right, 381)];
    if avalanche && iec {
        cathode.push((right, 127));
    } else if avalanche {
        cathode.insert(0, (left - 127, 508));
        cathode.push((right + 127, 254));
    }
    assert!(has_line(lines, &cathode), "{label}: body diode cathode");
}

fn check_clamp(lines: &[&[Point]], label: &str, source: i32, iec: bool, clamp: Clamp) {
    // Each diode as the distance of its cathode and anode from the gate wire.
    let diodes = match clamp {
        Clamp::Absent => return,
        Clamp::CommonCathode => [(1_270, 635), (1_270, 1_905)],
        Clamp::CommonAnode => [(508, 1_143), (2_032, 1_397)],
    };
    let rail = source * 2_540;
    let wire = [(-1_524, 0), (-1_524, rail), (2_540, rail)];
    assert!(has_wire(lines, &wire), "{label}: clamp wire");
    for (tip, base) in diodes {
        let (y, foot) = (source * tip, source * base);
        let body = [(-1_524, y), (-1_905, foot), (-1_143, foot)];
        assert!(has_triangle(lines, body), "{label}: clamp diode at {y}");
        let cathode = if clamp == Clamp::CommonCathode {
            vec![
                (-2_032, y + 254),
                (-2_032, y),
                (-1_016, y),
                (-1_016, y - 254),
            ]
        } else if iec {
            // The hook turns towards the diode's own anode.
            let hook = y + 254 * (foot - y).signum();
            vec![(-2_032, y), (-1_016, y), (-1_016, hook)]
        } else {
            vec![
                (-2_032, y + 127),
                (-1_905, y),
                (-1_143, y),
                (-1_016, y - 127),
            ]
        };
        assert!(has_line(lines, &cathode), "{label}: clamp cathode at {y}");
    }
}

/// Whether one polyline is exactly this path, drawn in either direction.
fn has_line(lines: &[&[Point]], path: &[(i32, i32)]) -> bool {
    let path: Vec<Point> = path.iter().map(|&(x, y)| at(x, y)).collect();
    lines
        .iter()
        .any(|line| line.iter().eq(path.iter()) || line.iter().eq(path.iter().rev()))
}

/// Whether every step of the path is drawn, by any polyline.
fn has_wire(lines: &[&[Point]], path: &[(i32, i32)]) -> bool {
    path.windows(2).all(|step| {
        let (from, to) = (at(step[0].0, step[0].1), at(step[1].0, step[1].1));
        lines.iter().flat_map(|line| line.windows(2)).any(|drawn| {
            (drawn[0] == from && drawn[1] == to) || (drawn[0] == to && drawn[1] == from)
        })
    })
}

fn has_triangle(lines: &[&[Point]], corners: [(i32, i32); 3]) -> bool {
    lines.iter().any(|line| {
        line.len() == 4
            && line.first() == line.last()
            && corners.iter().all(|&(x, y)| line.contains(&at(x, y)))
    })
}
