//! Dual MOSFETs with internal links: half bridges and a high-side load switch.

use super::{Component, Geometry, IEC_STYLE, Point};

/// A position in micrometres, the finest step used by these drawings.
type Spot = (i64, i64);
type Segment = (Spot, Spot);

struct Diode {
    /// The triangle's tip, which touches the cathode bar.
    apex: Spot,
    base: [Spot; 2],
    /// The end of the bent cathode bar of a breakdown diode.
    hook: Option<Spot>,
}

struct Arrow {
    tip: Spot,
    tails: [Spot; 2],
}

struct Switch {
    /// Terminal name, position and the side of the body the pad is on.
    pads: &'static [(&'static str, Spot, char)],
    hidden: &'static str,
    channels: [Segment; 6],
    /// The part of each gate bar that both styles share.
    gates: [Segment; 2],
    /// Points joined by wire once every diode is opened, one list per net.
    nets: [&'static [Spot]; 5],
    diodes: &'static [Diode],
    /// Standard view first, then IEC.
    arrows: [[Arrow; 2]; 2],
    dots: [&'static [Spot]; 2],
}

const fn arrow(tip: Spot, first: Spot, second: Spot) -> Arrow {
    Arrow {
        tip,
        tails: [first, second],
    }
}

const fn diode(apex: Spot, first: Spot, second: Spot, hook: Option<Spot>) -> Diode {
    Diode {
        apex,
        base: [first, second],
        hook,
    }
}

const BRIDGE_DOTS: &[Spot] = &[
    (2540, 6858),
    (2540, 3302),
    (2540, 0),
    (2540, -3302),
    (2540, -6858),
];

static HALF_BRIDGE: Switch = Switch {
    pads: &[
        ("S2", (2540, -10_160), 'B'),
        ("G2", (-5080, -5080), 'L'),
        ("S1/D2", (5080, 0), 'R'),
        ("G1", (-5080, 5080), 'L'),
        ("D1", (2540, 10_160), 'T'),
    ],
    hidden: "",
    channels: [
        ((762, 7366), (762, 6350)),
        ((762, 5588), (762, 4572)),
        ((762, 3810), (762, 2794)),
        ((762, -2794), (762, -3810)),
        ((762, -4572), (762, -5588)),
        ((762, -6350), (762, -7366)),
    ],
    gates: [((254, 6858), (254, 3302)), ((254, -3302), (254, -6858))],
    nets: [
        &[(2540, 7620), (762, 7366), (3810, 6858)],
        &[(-2540, 5080), (254, 6858), (254, 3302)],
        // The upper source and substrate meet the lower drain at pad 3.
        &[
            (2540, 0),
            (762, 5588),
            (762, 2794),
            (3810, 3302),
            (762, -2794),
            (3810, -3302),
        ],
        &[(-2540, -5080), (254, -3302), (254, -6858)],
        &[(2540, -7620), (762, -4572), (762, -7366), (3810, -6858)],
    ],
    diodes: &[
        diode((3810, 5461), (3302, 4572), (4318, 4572), Some((4445, 5207))),
        diode(
            (3810, -4699),
            (3302, -5588),
            (4318, -5588),
            Some((4445, -4953)),
        ),
    ],
    arrows: [
        [
            arrow((1016, 5080), (2032, 5461), (2032, 4699)),
            arrow((1016, -5080), (2032, -4699), (2032, -5461)),
        ],
        [
            arrow((1016, 5080), (1778, 5461), (1778, 4699)),
            arrow((1016, -5080), (1778, -4699), (1778, -5461)),
        ],
    ],
    dots: [BRIDGE_DOTS, BRIDGE_DOTS],
};

static LOAD_SWITCH: Switch = Switch {
    pads: &[
        ("S1", (0, -7620), 'B'),
        ("D2", (7620, 7620), 'R'),
        ("D2", (7620, 7620), 'R'),
        ("S2", (-7620, 7620), 'L'),
        ("G1", (-7620, -2540), 'L'),
        ("D1/G2", (-7620, 2540), 'L'),
    ],
    hidden: "3",
    channels: [
        ((-1778, -635), (-1778, -1397)),
        ((-1778, -2159), (-1778, -2921)),
        ((-1778, -3683), (-1778, -4445)),
        ((-2794, 5842), (-2032, 5842)),
        ((-1270, 5842), (-508, 5842)),
        ((254, 5842), (1016, 5842)),
    ],
    gates: [
        ((-2286, -762), (-2286, -4064)),
        ((-2413, 5334), (889, 5334)),
    ],
    nets: [
        &[
            (0, -5080),
            (-1778, -2159),
            (-1778, -4445),
            (1016, -4064),
            (-4318, -5080),
        ],
        &[
            (-5080, -2540),
            (-2286, -762),
            (-2286, -4064),
            (-4318, -2540),
        ],
        // The N-channel drain drives the P-channel gate.
        &[
            (-5080, 2540),
            (-1778, -635),
            (1016, -1016),
            (-2413, 5334),
            (889, 5334),
        ],
        &[(-5080, 7620), (-2794, 5842), (-1270, 5842), (-2413, 8636)],
        &[(5080, 7620), (1016, 5842), (635, 8636)],
    ],
    diodes: &[
        diode((1016, -2159), (635, -2921), (1397, -2921), None),
        // The clamp's cathode faces the gate, its anode the source.
        diode(
            (-4318, -3429),
            (-4699, -4191),
            (-3937, -4191),
            Some((-3937, -3683)),
        ),
        // The P-channel body diode's cathode faces the source.
        diode((-1270, 8636), (-508, 8255), (-508, 9017), None),
    ],
    arrows: [
        [
            arrow((-1397, -2540), (-508, -2159), (-508, -2921)),
            arrow((-889, 7239), (-1270, 6350), (-508, 6350)),
        ],
        [
            arrow((-1397, -2540), (-889, -2159), (-889, -2921)),
            arrow((-889, 7112), (-1270, 6604), (-508, 6604)),
        ],
    ],
    dots: [
        &[
            (-4318, -2540),
            (0, -1016),
            (0, -4064),
            (0, -5080),
            (-889, 2540),
            (-2413, 7620),
            (635, 7620),
        ],
        &[
            (-4318, -2540),
            (0, -1016),
            (0, -4064),
            (0, -5080),
            (-2413, 2540),
            (-2413, 7620),
            (635, 7620),
        ],
    ],
};

fn find(name: &str) -> Option<&'static Switch> {
    match name {
        "IRFI4019H" | "IRFI4020H" | "IRFI4212H" => Some(&HALF_BRIDGE),
        "FDC6330L" => Some(&LOAD_SWITCH),
        _ => None,
    }
}

pub(super) fn contains(name: &str) -> bool {
    find(name).is_some()
}

pub(super) fn check(component: &Component, name: &str) {
    let Some(switch) = find(name) else {
        panic!("{name} is not an integrated switch");
    };
    check_pads(component, name, switch);
    for (index, view) in ["standard", "IEC"].into_iter().enumerate() {
        let label = format!("{name} {view}");
        let (segments, mut dots) = drawing(component, index == 1);
        for (first, second) in switch.channels {
            assert!(
                has(&segments, first, second),
                "{label} channel at {first:?}"
            );
        }
        for (first, second) in switch.gates {
            assert!(spans(&segments, first, second), "{label} gate at {first:?}");
        }
        for arrow in &switch.arrows[index] {
            check_arrow(&segments, arrow, index == 0, &label);
        }
        for diode in switch.diodes {
            check_diode(&segments, diode, &label);
        }
        check_nets(&segments, &dots, switch, &label);
        let mut expected = switch.dots[index].to_vec();
        expected.sort_unstable();
        dots.sort_unstable();
        assert_eq!(dots, expected, "{label} junctions");
    }
}

fn check_pads(component: &Component, name: &str, switch: &Switch) {
    assert_eq!(component.pins.len(), switch.pads.len(), "{name} pad count");
    for (index, &(role, position, side)) in switch.pads.iter().enumerate() {
        let number = (index + 1).to_string();
        let pad = component
            .pins
            .iter()
            .find(|pad| pad.number == number)
            .unwrap_or_else(|| panic!("{name} pad {number} is missing"));
        let angle = match side {
            'L' => 0,
            'B' => 90,
            'R' => 180,
            _ => 270,
        };
        let kind = if role.starts_with('G') {
            "input"
        } else {
            "passive"
        };
        assert_eq!(pad.name, role, "{name} pad {number} terminal");
        assert_eq!((pad.unit, pad.style), (1, 0), "{name} pad {number} view");
        assert_eq!(
            spot(pad.position_nm),
            position,
            "{name} pad {number} position"
        );
        assert_eq!(pad.length_nm, 2_540_000, "{name} pad {number} length");
        assert_eq!(pad.angle, angle, "{name} pad {number} rotation");
        assert_eq!(pad.electrical, kind, "{name} pad {number} type");
        assert_eq!(pad.shape, "line", "{name} pad {number} shape");
        assert_eq!(
            pad.hidden,
            number == switch.hidden,
            "{name} pad {number} visibility"
        );
    }
}

fn check_arrow(segments: &[Segment], arrow: &Arrow, filled: bool, label: &str) {
    let Arrow {
        tip,
        tails: [first, second],
    } = *arrow;
    let sides = has(segments, tip, first) && has(segments, tip, second);
    assert!(sides, "{label} substrate arrow at {tip:?}");
    assert_eq!(
        has(segments, first, second),
        filled,
        "{label} arrow form at {tip:?}"
    );
    let on_wire = segments
        .iter()
        .any(|line| covers(*line, tip) && line.0 != tip && line.1 != tip);
    assert!(on_wire, "{label} arrow at {tip:?} is off its wire");
}

fn check_diode(segments: &[Segment], diode: &Diode, label: &str) {
    let Diode {
        apex,
        base: [first, second],
        hook,
    } = *diode;
    let body = has(segments, apex, first) && has(segments, first, second);
    assert!(
        body && has(segments, second, apex),
        "{label} diode at {apex:?}"
    );
    let middle = base_middle(diode);
    assert!(
        spans(segments, apex, middle),
        "{label} diode wire at {apex:?}"
    );
    // The cathode bar is the base moved along the wire to the tip.
    let shift = |end: Spot| (end.0 + apex.0 - middle.0, end.1 + apex.1 - middle.1);
    let (left, right) = (shift(first), shift(second));
    assert!(spans(segments, left, right), "{label} cathode at {apex:?}");
    if let Some(hook) = hook {
        let bent = segments
            .iter()
            .filter(|bar| covers(**bar, left) && covers(**bar, right))
            .any(|bar| has(segments, bar.0, hook) || has(segments, bar.1, hook));
        assert!(bent, "{label} breakdown bend at {hook:?}");
    }
}

/// Opens every diode, then checks which points the remaining wires join.
fn check_nets(segments: &[Segment], dots: &[Spot], switch: &Switch, label: &str) {
    let mut wires = segments.to_vec();
    for diode in switch.diodes {
        let middle = base_middle(diode);
        wires.retain(|line| !(covers(*line, diode.apex) && covers(*line, middle)));
    }
    for (index, net) in switch.nets.iter().enumerate() {
        let reached = flood(&wires, dots, net[0]);
        for (other, points) in switch.nets.iter().enumerate() {
            for point in *points {
                let joined = reached.iter().any(|line| covers(*line, *point));
                assert_eq!(joined, index == other, "{label} {:?} to {point:?}", net[0]);
            }
        }
    }
}

fn flood(wires: &[Segment], dots: &[Spot], start: Spot) -> Vec<Segment> {
    let (mut reached, mut rest): (Vec<Segment>, Vec<Segment>) =
        wires.iter().copied().partition(|line| covers(*line, start));
    let mut next = 0;
    while let Some(&from) = reached.get(next) {
        let (joined, apart): (Vec<Segment>, Vec<Segment>) =
            rest.into_iter().partition(|line| touch(from, *line, dots));
        reached.extend(joined);
        rest = apart;
        next += 1;
    }
    reached
}

/// Wires join where one ends on the other; a plain crossing needs a dot.
fn touch(one: Segment, two: Segment, dots: &[Spot]) -> bool {
    covers(one, two.0)
        || covers(one, two.1)
        || covers(two, one.0)
        || covers(two, one.1)
        || dots
            .iter()
            .any(|dot| covers(one, *dot) && covers(two, *dot))
}

fn covers((start, end): Segment, point: Spot) -> bool {
    let cross = (end.0 - start.0) * (point.1 - start.1) - (end.1 - start.1) * (point.0 - start.0);
    cross == 0
        && (start.0.min(end.0)..=start.0.max(end.0)).contains(&point.0)
        && (start.1.min(end.1)..=start.1.max(end.1)).contains(&point.1)
}

fn has(segments: &[Segment], first: Spot, second: Spot) -> bool {
    segments.contains(&(first, second)) || segments.contains(&(second, first))
}

fn spans(segments: &[Segment], first: Spot, second: Spot) -> bool {
    segments
        .iter()
        .any(|line| covers(*line, first) && covers(*line, second))
}

const fn base_middle(diode: &Diode) -> Spot {
    let [first, second] = diode.base;
    (
        i64::midpoint(first.0, second.0),
        i64::midpoint(first.1, second.1),
    )
}

/// The straight segments and junction centres that one style shows.
fn drawing(component: &Component, iec: bool) -> (Vec<Segment>, Vec<Spot>) {
    let (mut segments, mut dots) = (Vec::new(), Vec::new());
    for graphic in &component.artwork.graphics {
        let in_style = graphic.style == 0 || (graphic.style == IEC_STYLE) == iec;
        if !in_style || graphic.unit > 1 {
            continue;
        }
        match &graphic.geometry {
            Geometry::Polyline { points } => {
                segments.extend(points.windows(2).map(|pair| (spot(pair[0]), spot(pair[1]))));
            }
            Geometry::Circle { center, .. } => dots.push(spot(*center)),
            _ => {}
        }
    }
    (segments, dots)
}

fn spot(point: Point) -> Spot {
    let [x, y] = point.map(i64::from);
    assert_eq!(
        (x % 1000, y % 1000),
        (0, 0),
        "{x}, {y} is off the micrometre grid"
    );
    (x / 1000, y / 1000)
}
