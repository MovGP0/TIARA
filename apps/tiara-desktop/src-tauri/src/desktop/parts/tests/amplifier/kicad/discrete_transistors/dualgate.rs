//! Dual-gate MOSFETs with gate protection, drawn in both views.

use std::path::Path;

use super::super::{Asset, files};
use super::{Component, Geometry, IEC_STYLE, Point};

type Wire = &'static [Point];

struct Gate {
    role: &'static str,
    lead: Wire,
    plate: Wire,
    // From the gate lead through both protection diodes to the source.
    clamp: Wire,
    // Where the two back-to-back diodes meet.
    cathode: Point,
}

struct Part {
    name: &'static str,
    // In pad order, starting at pad 1.
    pads: [(&'static str, Point); 4],
    channel: &'static [Wire],
    drain: Wire,
    source: Wire,
    body: Wire,
    arrow: Point,
    // The upper gate comes first.
    gates: [Gate; 2],
    mode: &'static str,
    ratings: &'static str,
    // The order code named as obsolete, where the symbol gives one.
    obsolete: Option<&'static str>,
    maker: &'static str,
    band: &'static str,
    package: &'static str,
    footprint: &'static str,
    filter: &'static str,
    datasheet: &'static str,
}

// Micrometres to the nanometres used by the reader.
const fn at(x: i32, y: i32) -> Point {
    [x * 1_000, y * 1_000]
}

static PARTS: [Part; 2] = [
    Part {
        name: "3SK263",
        pads: [
            ("D", at(2_540, 5_080)),
            ("S", at(2_540, -5_080)),
            ("G1", at(-5_080, 2_540)),
            ("G2", at(-5_080, -2_540)),
        ],
        channel: &[
            &[at(762, 1_397), at(762, 2_413)],
            &[at(762, -127), at(762, 889)],
            &[at(762, -1_651), at(762, -635)],
        ],
        drain: &[at(762, 1_905), at(2_540, 1_905), at(2_540, 2_540)],
        source: &[at(762, -1_143), at(2_540, -1_143), at(2_540, -2_540)],
        body: &[at(762, 381), at(2_540, 381), at(2_540, -1_143)],
        arrow: at(1_143, 381),
        gates: [
            Gate {
                role: "G1",
                lead: &[at(-2_540, 2_540), at(-2_540, 1_016), at(254, 1_016)],
                plate: &[at(254, 508), at(254, 1_524)],
                clamp: &[
                    at(-1_651, 1_016),
                    at(-1_651, -3_048),
                    at(508, -3_048),
                    at(508, -2_159),
                    at(1_524, -2_159),
                    at(1_524, -1_143),
                ],
                cathode: at(-1_651, -2_032),
            },
            Gate {
                role: "G2",
                lead: &[at(-2_540, -2_540), at(-2_540, -508), at(254, -508)],
                plate: &[at(254, -1_016), at(254, 0)],
                clamp: &[at(-381, -508), at(-381, -3_048)],
                cathode: at(-381, -2_032),
            },
        ],
        mode: "enhancement",
        ratings: "15V VDS, 30mA ID (Ta=25°C)",
        obsolete: Some("3SK263-5-TG-E"),
        maker: "onsemi Sanyo",
        band: "RF",
        package: "CP4",
        footprint: "TIARA:ONSemi_CP4_2.9x1.5mm_P1.9mm",
        filter: "ONSemi*CP4*",
        datasheet: "https://www.onsemi.com/pdf/datasheet/en4423-d.pdf",
    },
    Part {
        name: "BF994S",
        pads: [
            ("S", at(2_540, -8_890)),
            ("D", at(2_540, 8_890)),
            ("G2", at(-5_080, 2_540)),
            ("G1", at(-5_080, 0)),
        ],
        channel: &[&[at(762, 3_556), at(762, -1_016)]],
        drain: &[at(762, 3_048), at(2_540, 3_048), at(2_540, 6_350)],
        source: &[at(762, -508), at(2_540, -508)],
        body: &[at(762, 1_270), at(2_540, 1_270), at(2_540, -6_350)],
        arrow: at(1_016, 1_270),
        gates: [
            Gate {
                role: "G2",
                lead: &[at(-2_540, 2_540), at(254, 2_540)],
                plate: &[at(254, 3_175), at(254, 1_905)],
                clamp: &[at(-1_905, 2_540), at(-1_905, -4_572), at(2_540, -4_572)],
                cathode: at(-1_905, -2_794),
            },
            Gate {
                role: "G1",
                lead: &[at(-2_540, 0), at(254, 0)],
                plate: &[at(254, 635), at(254, -635)],
                clamp: &[at(-508, 0), at(-508, -4_572)],
                cathode: at(-508, -2_794),
            },
        ],
        mode: "depletion",
        ratings: "20V VDS, 30mA ID",
        obsolete: None,
        maker: "TEMIC Telefunken",
        band: "RF VHF",
        package: "SOT-143",
        footprint: "Package_TO_SOT_SMD:SOT-143",
        filter: "SOT?143",
        datasheet: "https://www.farnell.com/datasheets/33611.pdf",
    },
];

fn find_part(name: &str) -> Option<&'static Part> {
    PARTS.iter().find(|part| part.name == name)
}

pub(super) fn contains(name: &str) -> bool {
    find_part(name).is_some()
}

pub(super) fn check(component: &Component, name: &str) {
    let part = find_part(name).unwrap_or_else(|| panic!("{name} is not a dual-gate part"));
    check_pins(component, part);

    let standard = super::standard_lines(component);
    let iec = super::iec_lines(component);
    check_wires(&standard, part, "Standard");
    check_wires(&iec, part, "IEC");

    // An N-channel substrate arrow points left, at the channel. It is filled
    // in the Standard view and open in the IEC view.
    let arrow = (part.arrow, [-1, 0]);
    check_diodes(&standard, part, "Standard", Some(arrow));
    check_diodes(&iec, part, "IEC", None);
    assert!(
        !standard.iter().any(|line| is_open_arrow(line)),
        "{name} Standard has an open arrow"
    );
    assert_eq!(super::open_arrow(&iec, name), arrow, "{name} IEC arrow");

    check_junctions(component, name);
    check_channel(part);
    check_terminals(part);
    check_gates(part);
}

fn check_pins(component: &Component, part: &Part) {
    let name = part.name;
    assert_eq!(component.pins.len(), part.pads.len(), "{name} pad count");
    for (index, (role, position)) in part.pads.iter().enumerate() {
        let number = (index + 1).to_string();
        let pad = component
            .pins
            .iter()
            .find(|pad| pad.number == number)
            .unwrap_or_else(|| panic!("{name} pad {number} is missing"));
        let (angle, kind) = match *role {
            "D" => (270, "passive"),
            "S" => (90, "passive"),
            _ => (0, "input"),
        };
        assert_eq!(pad.name, *role, "{name} pad {number} terminal");
        // Unit 1 and style 0: the same pins serve both drawings.
        assert_eq!((pad.unit, pad.style), (1, 0), "{name} pad {number} view");
        assert_eq!(pad.position_nm, *position, "{name} pad {number} position");
        assert_eq!(pad.length_nm, 2_540_000, "{name} pad {number} length");
        assert_eq!(pad.angle, angle, "{name} pad {number} rotation");
        assert_eq!(pad.electrical, kind, "{name} pad {number} type");
        assert_eq!(pad.shape, "line", "{name} pad {number} style");
        assert!(!pad.hidden, "{name} pad {number} is hidden");
    }
}

// Every line that is not an arrow or part of a diode must be a known wire.
fn check_wires(lines: &[&[Point]], part: &Part, view: &str) {
    let mut actual: Vec<_> = lines
        .iter()
        .copied()
        .filter(|line| line.len() != 4 && !is_open_arrow(line))
        .map(ordered)
        .collect();
    let mut expected: Vec<_> = part
        .channel
        .iter()
        .copied()
        .chain([part.drain, part.source, part.body])
        .chain(
            part.gates
                .iter()
                .flat_map(|gate| [gate.lead, gate.plate, gate.clamp]),
        )
        .map(ordered)
        .collect();
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected, "{} {view} wiring", part.name);
}

// Two diodes per gate share a cathode bar. The exact list also shows that no
// body diode is drawn: these symbols have only the substrate arrow.
fn check_diodes(lines: &[&[Point]], part: &Part, view: &str, arrow: Option<(Point, Point)>) {
    let name = part.name;
    let mut actual = triangles(lines);
    let mut expected: Vec<_> = part
        .gates
        .iter()
        .flat_map(|gate| [(gate.cathode, [0, -1]), (gate.cathode, [0, 1])])
        .chain(arrow)
        .collect();
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected, "{name} {view} diodes and filled arrow");

    // Triangles and bars are the only four-point lines.
    let four_points = lines.iter().filter(|line| line.len() == 4).count();
    assert_eq!(
        four_points,
        expected.len() + part.gates.len(),
        "{name} {view} diode line count"
    );
    for gate in &part.gates {
        let bars = lines
            .iter()
            .filter(|line| is_breakdown_bar(line, gate.cathode, arrow.is_none()))
            .count();
        assert_eq!(bars, 1, "{name} {view} {} breakdown bar", gate.role);
    }
}

// Junction dots are the only graphics that are not polylines.
fn check_junctions(component: &Component, name: &str) {
    let mut expected = match name {
        "3SK263" => [
            at(-1651, 1016),
            at(-381, -508),
            at(-381, -3048),
            at(2540, -1143),
            at(1524, -1143),
        ],
        "BF994S" => [
            at(-1905, 2540),
            at(-508, 0),
            at(2540, -508),
            at(-508, -4572),
            at(2540, -4572),
        ],
        _ => panic!("unknown dual-gate device {name}"),
    };
    expected.sort_unstable();
    for style in [1, IEC_STYLE] {
        let mut dots: Vec<_> = component
            .artwork
            .graphics
            .iter()
            .filter(|graphic| graphic.style == style)
            .filter_map(|graphic| match &graphic.geometry {
                Geometry::Polyline { .. } => None,
                Geometry::Circle {
                    center,
                    radius_nm: 177_800,
                } => Some(*center),
                _ => panic!("{name} style {style} unexpected geometry"),
            })
            .collect();
        dots.sort_unstable();
        assert_eq!(dots, expected, "{name} view {style} junctions");
    }
}

// Enhancement channels have a separate bar for each contact. A depletion
// channel is one continuous bar.
fn check_channel(part: &Part) {
    let contacts = [part.drain, part.body, part.source].map(|wire| {
        wire.first()
            .and_then(|contact| part.channel.iter().position(|bar| on(*contact, bar)))
    });
    let (bars, expected) = if part.mode == "enhancement" {
        (3, [Some(0), Some(1), Some(2)])
    } else {
        (1, [Some(0); 3])
    };
    assert_eq!(part.channel.len(), bars, "{} channel bars", part.name);
    assert_eq!(contacts, expected, "{} channel contacts", part.name);
}

fn check_terminals(part: &Part) {
    let name = part.name;
    for (role, position) in &part.pads {
        let end = inner_end(role, *position);
        let connected = match *role {
            "D" => part.drain.last() == Some(&end),
            "S" => on_source(end, part),
            _ => part
                .gates
                .iter()
                .any(|gate| gate.role == *role && gate.lead.first() == Some(&end)),
        };
        assert!(connected, "{name} {role} does not reach its wire");
    }
    assert!(
        ends_on(part.source, part.body) || ends_on(part.body, part.source),
        "{name} substrate is not joined to the source"
    );
    assert!(on(part.arrow, part.body), "{name} arrow is off its wire");
}

fn check_gates(part: &Part) {
    let name = part.name;
    let [upper, lower] = &part.gates;
    for gate in [upper, lower] {
        let role = gate.role;
        assert!(ends_on(gate.lead, gate.plate), "{name} {role} plate");
        assert!(
            gate.clamp
                .first()
                .is_some_and(|start| on(*start, gate.lead)),
            "{name} {role} protection is not on its gate"
        );
        assert!(on(gate.cathode, gate.clamp), "{name} {role} diodes");
    }
    let upper_bottom = upper.plate.iter().map(|point| point[1]).min();
    let lower_top = lower.plate.iter().map(|point| point[1]).max();
    assert!(upper_bottom > lower_top, "{name} gate order");
    assert!(
        upper.clamp.last().is_some_and(|end| on_source(*end, part)),
        "{name} {} protection does not reach the source",
        upper.role
    );
    // The lower gate joins the common return below the upper gate's diodes.
    assert!(
        lower
            .clamp
            .last()
            .is_some_and(|end| on(*end, upper.clamp) && end[1] < upper.cathode[1]),
        "{name} {} protection does not reach the common return",
        lower.role
    );
}

fn inner_end(role: &str, [x, y]: Point) -> Point {
    match role {
        "D" => [x, y - 2_540_000],
        "S" => [x, y + 2_540_000],
        _ => [x + 2_540_000, y],
    }
}

// Wires have only horizontal and vertical segments, so the bounds of a
// segment are the segment itself.
fn on(point: Point, wire: &[Point]) -> bool {
    wire.windows(2).any(|segment| match segment {
        [start, end] => [0, 1].into_iter().all(|axis| {
            let low = start[axis].min(end[axis]);
            let high = start[axis].max(end[axis]);
            (low..=high).contains(&point[axis])
        }),
        _ => false,
    })
}

fn ends_on(wire: &[Point], target: &[Point]) -> bool {
    wire.last().is_some_and(|end| on(*end, target))
}

fn on_source(point: Point, part: &Part) -> bool {
    on(point, part.source) || on(point, part.body)
}

// The drawing direction of a line does not matter.
fn ordered(line: &[Point]) -> Vec<Point> {
    let forward = line.to_vec();
    let backward: Vec<_> = line.iter().rev().copied().collect();
    forward.min(backward)
}

fn equal_legs(tip: Point, left: Point, right: Point) -> bool {
    let leg = |end: Point| tip[0].abs_diff(end[0]) + tip[1].abs_diff(end[1]);
    leg(left) == leg(right)
}

fn is_open_arrow(line: &[Point]) -> bool {
    matches!(line, [left, tip, right] if equal_legs(*tip, *left, *right))
}

// The tip and direction of each closed triangle, whichever corner is first.
fn triangles(lines: &[&[Point]]) -> Vec<(Point, Point)> {
    lines
        .iter()
        .filter_map(|line| match *line {
            [first, second, third, end] if first == end => [
                (*first, *second, *third),
                (*second, *third, *first),
                (*third, *first, *second),
            ]
            .into_iter()
            .find(|(tip, left, right)| equal_legs(*tip, *left, *right))
            .map(|(tip, left, right)| {
                let direction =
                    [0, 1].map(|axis| (2 * tip[axis] - left[axis] - right[axis]).signum());
                (tip, direction)
            }),
            _ => None,
        })
        .collect()
}

// A level bar centred on the cathode, with ends bent in opposite directions.
fn is_breakdown_bar(line: &[Point], cathode: Point, iec: bool) -> bool {
    let [start, left, right, end] = line else {
        return false;
    };
    let start_bend = (start[1] - left[1]).signum();
    let end_bend = (end[1] - right[1]).signum();
    left[1] == cathode[1]
        && right[1] == cathode[1]
        && left[0] != right[0]
        && left[0] + right[0] == 2 * cathode[0]
        && start_bend == (right[0] - left[0]).signum() * if iec { 1 } else { -1 }
        && start_bend == -end_bend
}

fn check_fields(component: &Component, part: &Part) {
    let name = part.name;
    let lifecycle = part
        .obsolete
        .map_or_else(String::new, |code| format!(", {code} obsolete"));
    let status = if part.obsolete.is_some() {
        " obsolete"
    } else {
        ""
    };
    let description = format!(
        "N-Channel {}-mode dual-gate MOSFET, {}, gate-source protection{lifecycle}, {}",
        part.mode, part.ratings, part.package
    );
    let keywords = format!(
        "{} N-Channel {} dual gate MOSFET {} protection {}{status}",
        part.maker, part.mode, part.band, part.package
    );
    for (field, expected) in [
        ("Reference", "Q"),
        ("Value", name),
        ("Footprint", part.footprint),
        ("ki_fp_filters", part.filter),
        ("Datasheet", part.datasheet),
        ("Description", description.as_str()),
        ("ki_keywords", keywords.as_str()),
    ] {
        assert_eq!(component.field(field), expected, "{name} {field}");
    }
    assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
}

#[test]
fn dual_gate_fets_keep_ratings_status_and_packages() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_FET.kicad_sym");
    let items = files::load(&path, None)?;
    for part in &PARTS {
        let name = part.name;
        let mut symbols = items.iter().filter_map(|item| match &item.asset {
            Asset::Symbol(symbol) if item.name == name => Some(symbol),
            _ => None,
        });
        let component = symbols.next().ok_or_else(|| format!("{name} is missing"))?;
        assert!(symbols.next().is_none(), "{name} appears twice");
        check_fields(component, part);
    }
    Ok(())
}
