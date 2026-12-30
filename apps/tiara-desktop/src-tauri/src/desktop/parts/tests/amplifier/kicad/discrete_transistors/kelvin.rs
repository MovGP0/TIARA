//! Infineon `CoolMOS` G7 parts in PG-HDSOP-10-1 with a Kelvin driver source.

use std::{collections::BTreeSet, path::Path};

use super::super::{Asset, files};
use super::{
    Component, Geometry, IEC_STYLE, Point, check_standard_polarity, iec_lines, open_arrow,
    standard_lines,
};

const FOOTPRINT: &str = "Package_TO_SOT_SMD:Infineon_PG-HDSOP-10-1";
const KEYWORDS: &str = "Infineon CoolMOS G7 superjunction DDPAK PG-HDSOP-10-1 \
    N-Channel enhancement NMOS MOSFET Kelvin avalanche";

// Inner pin ends, where the drawings must meet the pins.
const GATE: Point = [-2_540_000, 0];
const DRIVER_SOURCE: Point = [-2_540_000, -2_540_000];
const POWER_SOURCE: Point = [2_540_000, -2_540_000];
const DRAIN: Point = [2_540_000, 2_540_000];

#[derive(Clone, Copy)]
enum Status {
    Active,
    NotRecommended,
    Discontinued,
}

struct Part {
    name: &'static str,
    drain_amps: &'static str,
    milliohms: &'static str,
    test_amps: &'static str,
    status: Status,
}

const PARTS: [Part; 6] = [
    Part {
        name: "IPDD60R050G7",
        drain_amps: "47",
        milliohms: "50",
        test_amps: "15.9",
        status: Status::Active,
    },
    Part {
        name: "IPDD60R080G7",
        drain_amps: "29",
        milliohms: "80",
        test_amps: "9.7",
        status: Status::Active,
    },
    Part {
        name: "IPDD60R102G7",
        drain_amps: "23",
        milliohms: "102",
        test_amps: "7.8",
        status: Status::Discontinued,
    },
    Part {
        name: "IPDD60R125G7",
        drain_amps: "20",
        milliohms: "125",
        test_amps: "6.4",
        status: Status::Active,
    },
    Part {
        name: "IPDD60R150G7",
        drain_amps: "16",
        milliohms: "150",
        test_amps: "5.3",
        status: Status::Discontinued,
    },
    Part {
        name: "IPDD60R190G7",
        drain_amps: "13",
        milliohms: "190",
        test_amps: "4.2",
        status: Status::NotRecommended,
    },
];

// Both drawings in micrometres. Three separate channel segments mean an
// enhancement-mode channel; the gate never touches them.
const STANDARD_DRAWING: [(&str, &[Point]); 12] = [
    ("driver source wire", &[[-2540, -2540], [2540, -2540]]),
    ("gate bar", &[[254, 1905], [254, -1905]]),
    ("gate lead", &[[254, 0], [-2540, 0]]),
    ("drain channel", &[[762, 2286], [762, 1270]]),
    ("body channel", &[[762, 508], [762, -508]]),
    ("source channel", &[[762, -1270], [762, -2286]]),
    (
        "body diode wire",
        &[[762, -1778], [3302, -1778], [3302, 1778], [762, 1778]],
    ),
    (
        "substrate arrow",
        &[[1016, 0], [2032, 381], [2032, -381], [1016, 0]],
    ),
    ("drain lead", &[[2540, 2540], [2540, 1778]]),
    ("source to body wire", &[[2540, -2540], [2540, 0], [762, 0]]),
    (
        "avalanche cathode",
        &[[2794, 508], [2921, 381], [3683, 381], [3810, 254]],
    ),
    (
        "body diode",
        &[[3302, 381], [2921, -254], [3683, -254], [3302, 381]],
    ),
];

const IEC_DRAWING: [(&str, &[Point]); 14] = [
    (
        "gate lead",
        &[[-2540, 0], [-1270, 0], [-1270, -1905], [0, -1905]],
    ),
    ("gate bar", &[[0, -1905], [0, 2540]]),
    ("drain channel", &[[635, 3048], [635, 2032]]),
    ("body channel", &[[635, 635], [635, -635]]),
    ("source channel", &[[635, -1524], [635, -2286]]),
    ("drain lead", &[[635, 2540], [2540, 2540]]),
    ("source lead", &[[635, -1905], [2540, -1905]]),
    ("source to body wire", &[[635, 0], [1905, 0], [1905, -1905]]),
    ("substrate arrow", &[[1524, 381], [1016, 0], [1524, -381]]),
    (
        "body diode wire",
        &[[2540, 2540], [3302, 2540], [3302, -1905], [2540, -1905]],
    ),
    (
        "body diode",
        &[[2794, -508], [3810, -508], [3302, 508], [2794, -508]],
    ),
    (
        "avalanche cathode",
        &[[2794, 508], [3810, 508], [3810, 254]],
    ),
    (
        "driver source wire",
        &[[-2540, -2540], [1270, -2540], [1270, -1905]],
    ),
    ("power source wire", &[[2540, -1905], [2540, -2540]]),
];

pub(super) fn contains(name: &str) -> bool {
    PARTS.iter().any(|part| part.name == name)
}

pub(super) fn check(component: &Component, name: &str) {
    check_pins(component, name);

    let standard = standard_lines(component);
    let iec = iec_lines(component);
    check_drawing(&standard, &STANDARD_DRAWING, name, "Standard");
    check_drawing(&iec, &IEC_DRAWING, name, "IEC");
    check_wiring(&standard, name, "Standard");
    check_wiring(&iec, name, "IEC");
    check_other_shapes(component, name);

    // N-channel: the substrate arrow points at the channel and the body
    // diode conducts from source to drain.
    check_standard_polarity(component, name, 1);
    assert_eq!(
        open_arrow(&iec, name),
        ([1_016_000, 0], [-1, 0]),
        "{name} IEC substrate arrow"
    );
    check_iec_diode(&iec, name);
}

fn check_pins(component: &Component, name: &str) {
    assert_eq!(component.pins.len(), 10, "{name} pad count");
    for style in [1, IEC_STYLE] {
        let view: Vec<_> = component
            .pins
            .iter()
            .filter(|p| p.unit == 1 && (p.style == 0 || p.style == style))
            .collect();
        assert_eq!(view.len(), 10, "{name} style {style} pad count");
        for number in 1..=10 {
            let (role, position, angle, kind) = match number {
                1 => ("G", [-5_080_000, 0], 0, "input"),
                2 => ("DS", [-5_080_000, -2_540_000], 0, "passive"),
                3..=5 => ("PS", [2_540_000, -5_080_000], 90, "passive"),
                _ => ("D", [2_540_000, 5_080_000], 270, "passive"),
            };
            // Only the lowest-numbered pad of each terminal is visible.
            let hidden = !matches!(number, 1 | 2 | 3 | 6);
            let label = number.to_string();
            let pad = view
                .iter()
                .find(|p| p.number == label)
                .unwrap_or_else(|| panic!("{name} style {style} has no pad {label}"));
            // Unit 1 and style 0: the same pins serve both drawings.
            assert_eq!((pad.unit, pad.style), (1, 0), "{name} pad {label} unit");
            assert_eq!(pad.name, role, "{name} pad {label} name");
            assert_eq!(pad.position_nm, position, "{name} pad {label} position");
            assert_eq!(pad.angle, angle, "{name} pad {label} rotation");
            assert_eq!(pad.length_nm, 2_540_000, "{name} pad {label} length");
            assert_eq!(pad.electrical, kind, "{name} pad {label} type");
            assert_eq!(pad.shape, "line", "{name} pad {label} shape");
            assert_eq!(pad.hidden, hidden, "{name} pad {label} visibility");
        }
    }
}

fn check_drawing(lines: &[&[Point]], expected: &[(&str, &[Point])], name: &str, view: &str) {
    assert_eq!(lines.len(), expected.len(), "{name} {view} line count");
    for (meaning, points) in expected {
        let points: Vec<Point> = points
            .iter()
            .map(|point| point.map(|micrometres| micrometres * 1_000))
            .collect();
        assert!(
            lines.contains(&points.as_slice()),
            "{name} {view} {meaning}"
        );
    }
}

// Standard has its outline and three junction dots. IEC has only the dot
// where the driver source joins the source.
fn check_other_shapes(component: &Component, name: &str) {
    let standard = [
        ([1_651_000, 0], 2_794_000),
        ([2_540_000, 1_778_000], 254_000),
        ([2_540_000, -1_778_000], 254_000),
        ([2_540_000, -2_540_000], 279_400),
    ];
    let iec = [([1_270_000, -1_905_000], 177_800)];
    for (style, expected) in [(1, standard.as_slice()), (IEC_STYLE, iec.as_slice())] {
        let circles: Vec<_> = component
            .artwork
            .graphics
            .iter()
            .filter(|graphic| graphic.style == style)
            .filter_map(|graphic| match &graphic.geometry {
                Geometry::Polyline { .. } => None,
                Geometry::Circle { center, radius_nm } => Some((*center, *radius_nm)),
                _ => panic!("{name} style {style} unexpected geometry"),
            })
            .collect();
        assert_eq!(
            circles.len(),
            expected.len(),
            "{name} style {style} circle count"
        );
        for circle in expected {
            assert!(
                circles.contains(circle),
                "{name} style {style} missing {circle:?}"
            );
        }
    }
}

fn check_iec_diode(lines: &[&[Point]], name: &str) {
    let directions: Vec<_> = lines
        .iter()
        .filter_map(|line| match *line {
            [first, second, apex, last] if first == last && first[1] == second[1] => {
                Some((apex[1] - first[1]).signum())
            }
            _ => None,
        })
        .collect();
    assert_eq!(directions, [1], "{name} IEC body diode points to the drain");
}

fn check_wiring(lines: &[&[Point]], name: &str, view: &str) {
    assert!(
        connected(lines, DRIVER_SOURCE, POWER_SOURCE),
        "{name} {view} driver source joins the source"
    );
    for (from, to, meaning) in [
        (GATE, DRIVER_SOURCE, "gate and driver source"),
        (GATE, POWER_SOURCE, "gate and power source"),
        (GATE, DRAIN, "gate and drain"),
        (DRAIN, POWER_SOURCE, "drain and source"),
    ] {
        assert!(
            !connected(lines, from, to),
            "{name} {view} {meaning} must stay separate"
        );
    }
}

/// Follows touching horizontal and vertical wires between two points.
///
/// The body diode lies to the right of the source and drain pins. Its lines
/// are left out because its wire is drawn through the diode.
fn connected(lines: &[&[Point]], from: Point, to: Point) -> bool {
    let mut remaining: Vec<[Point; 2]> = lines
        .iter()
        .filter(|line| line.iter().all(|point| point[0] <= DRAIN[0]))
        .flat_map(|line| line.windows(2))
        .filter_map(|segment| match segment {
            [a, b] if a[0] == b[0] || a[1] == b[1] => Some([*a, *b]),
            _ => None,
        })
        .collect();
    let mut reached = vec![[from, from]];
    let mut index = 0;
    while let Some(&current) = reached.get(index) {
        let (near, rest): (Vec<_>, Vec<_>) = remaining
            .into_iter()
            .partition(|segment| touches(*segment, current));
        reached.extend(near);
        remaining = rest;
        index += 1;
    }
    // The starting point alone does not count as a wire.
    reached
        .iter()
        .skip(1)
        .any(|segment| touches(*segment, [to, to]))
}

fn touches(first: [Point; 2], second: [Point; 2]) -> bool {
    [0, 1].into_iter().all(|axis| {
        let [a, b] = first.map(|point| point[axis]);
        let [c, d] = second.map(|point| point[axis]);
        a.min(b) <= c.max(d) && c.min(d) <= a.max(b)
    })
}

fn check_metadata(component: &Component, part: &Part) {
    let Part {
        name,
        drain_amps,
        milliohms,
        test_amps,
        status,
    } = part;
    let (lifecycle, status_keywords) = match status {
        Status::Active => (String::new(), ""),
        Status::NotRecommended => (
            format!("{name}XTMA1 not recommended for new designs (NRND), "),
            " NRND",
        ),
        Status::Discontinued => (
            format!("{name}XTMA1 discontinued (EOL), "),
            " discontinued obsolete EOL",
        ),
    };
    let description = format!(
        "N-Channel enhancement-mode MOSFET, 600V VDS, {drain_amps}A ID (Tc=25°C), \
         {milliohms}mOhm max RDS(on) at VGS=10V and ID={test_amps}A, \
         Kelvin driver source, top drain tab, {lifecycle}PG-HDSOP-10-1 (DDPAK)"
    );
    let keywords = format!("{KEYWORDS}{status_keywords}");
    let datasheet = format!(
        "https://www.infineon.com/assets/row/public/documents/24/49/infineon-{}-datasheet-en.pdf",
        name.to_lowercase()
    );
    for (field, expected) in [
        ("Reference", "Q"),
        ("Value", *name),
        ("Footprint", FOOTPRINT),
        ("ki_fp_filters", "Infineon*PG*HDSOP*"),
        ("Datasheet", datasheet.as_str()),
        ("Description", description.as_str()),
        ("ki_keywords", keywords.as_str()),
    ] {
        assert_eq!(component.field(field), expected, "{name} {field}");
    }
    assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
}

#[test]
fn kelvin_fets_keep_ratings_status_and_packages() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_FET.kicad_sym");
    let items = files::load(&path, None)?;
    let mut names = BTreeSet::new();
    for item in &items {
        let Asset::Symbol(component) = &item.asset else {
            continue;
        };
        let Some(part) = PARTS.iter().find(|part| item.name == part.name) else {
            continue;
        };
        assert!(names.insert(part.name), "{} appears twice", part.name);
        check_metadata(component, part);
    }
    for part in &PARTS {
        assert!(names.contains(part.name), "{} is missing", part.name);
    }
    Ok(())
}
