use super::{Component, Geometry, IEC_STYLE, Point};

// Inner ends of the pins, which are also the drain and source rails.
const GATE: Point = [-2_540_000, 0];
const DRAIN: i32 = 2_540_000;
const SOURCE: i32 = -2_540_000;
const PIN_X: i32 = 2_540_000;
const PIN_LENGTH: i32 = 2_540_000;
const CHANNEL: i32 = 1_016_000;
// The gate turns above the source rail.
const GATE_Y: i32 = -2_032_000;
const PEN: i32 = 203_200;

// Number, role, outer end and hidden state of every pad.
const PADS: [(&str, &str, Point, bool); 4] = [
    ("1", "G", [-5_080_000, 0], false),
    ("2", "S", [PIN_X, -5_080_000], false),
    ("3", "D", [PIN_X, 5_080_000], false),
    ("4", "S", [PIN_X, -5_080_000], true),
];

// The original KiCad GaN artwork, apart from its circle.
const STANDARD: &[&[Point]] = &[
    &[[0, 2_286_000], [2_540_000, 2_286_000]],
    &[[0, 0], [-2_540_000, 0]],
    &[
        [1_905_000, -1_270_000],
        [889_000, -889_000],
        [889_000, -1_651_000],
        [1_905_000, -1_270_000],
    ],
    &[[2_540_000, 2_286_000], [2_540_000, 2_540_000]],
    &[[2_540_000, -1_270_000], [0, -1_270_000]],
    &[[2_540_000, -2_540_000], [2_540_000, -1_270_000]],
    &[[0, 889_000], [0, 2_540_000]],
    &[[0, 254_000], [0, -254_000]],
    &[[0, -889_000], [0, -1_524_000]],
];

// The only addition to the Standard artwork of the clamped parts.
const STANDARD_CLAMP: &[&[Point]] = &[
    &[
        [-2_286_000, 0],
        [-2_286_000, -2_540_000],
        [2_540_000, -2_540_000],
    ],
    &[
        [-2_286_000, -889_000],
        [-2_794_000, -1_778_000],
        [-1_778_000, -1_778_000],
        [-2_286_000, -889_000],
    ],
    &[[-2_794_000, -889_000], [-1_778_000, -889_000]],
];

pub(super) fn contains(name: &str) -> bool {
    clamped(name) || matches!(name, "EPC2035" | "EPC2036" | "EPC2037" | "EPC2203")
}

// One diode with its anode at the source and its cathode at the gate.
fn clamped(name: &str) -> bool {
    matches!(name, "EPC2038" | "EPC2219")
}

pub(super) fn check(component: &Component, name: &str) {
    assert!(contains(name), "{name} is not listed");
    assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
    assert!(
        component
            .artwork
            .graphics
            .iter()
            .all(|g| matches!(g.style, 1 | IEC_STYLE)),
        "{name} graphics outside both styles"
    );
    super::check_pads(component, name, "GSDS");
    check_terminals(component, name);
    check_standard(component, name);
    check_iec(component, name);
}

fn check_terminals(component: &Component, name: &str) {
    assert_eq!(component.pins.len(), PADS.len(), "{name} pad count");
    for (number, role, position, hidden) in PADS {
        let pad = component
            .pins
            .iter()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} missing pad {number}"));
        assert_eq!(pad.name, role, "{name} pad {number}");
        assert_eq!((pad.unit, pad.style), (1, 0), "{name} pad {number}");
        assert_eq!(pad.position_nm, position, "{name} pad {number}");
        assert_eq!(pad.length_nm, PIN_LENGTH, "{name} pad {number}");
        let (angle, kind) = match pad.name.as_str() {
            "D" => (270, "passive"),
            "S" => (90, "passive"),
            "G" => (0, "input"),
            _ => panic!("{name} unexpected terminal {}", pad.name),
        };
        assert_eq!(pad.angle, angle, "{name} pad {number} rotation");
        assert_eq!(pad.electrical, kind, "{name} pad {number} type");
        assert_eq!(pad.shape, "line", "{name} pad {number} style");
        assert_eq!(pad.hidden, hidden, "{name} pad {number} visibility");
    }
}

fn other_shapes(component: &Component, style: u16) -> usize {
    component
        .artwork
        .graphics
        .iter()
        .filter(|g| g.style == style && !matches!(g.geometry, Geometry::Polyline { .. }))
        .count()
}

fn check_standard(component: &Component, name: &str) {
    let mut actual = super::standard_lines(component);
    let mut expected = STANDARD.to_vec();
    if clamped(name) {
        expected.extend_from_slice(STANDARD_CLAMP);
    }
    check_clamp(&actual, name, false);
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected, "{name} Standard artwork");
    assert_eq!(other_shapes(component, 1), 1, "{name} Standard circle");
    assert!(
        component.artwork.graphics.iter().any(|g| g.style == 1
            && matches!(
                g.geometry,
                Geometry::Circle {
                    center: [1_270_000, 635_000],
                    radius_nm: 2_794_000
                }
            )),
        "{name} Standard enclosure"
    );
}

fn check_iec(component: &Component, name: &str) {
    let lines = super::iec_lines(component);
    // Gate, three channel segments, two rails, source tie and arrow.
    // The clamp adds its lead, triangle and cathode bar.
    let expected = if clamped(name) { 11 } else { 8 };
    assert_eq!(lines.len(), expected, "{name} IEC line count");
    assert_eq!(other_shapes(component, IEC_STYLE), 0, "{name} IEC shapes");
    assert!(
        lines.iter().all(|line| line.iter().all(|p| p[0] <= PIN_X)),
        "{name} must not have a body diode"
    );

    let (tip, direction) = super::open_arrow(&lines, name);
    assert_eq!(tip[1], 0, "{name} arrow is centred");
    assert_eq!(direction, [-1, 0], "{name} N-channel arrow");
    super::check_enhancement_channel(&lines, tip[0], name);
    super::avalanche::check_arrow_clearance(&lines, tip, name);
    check_rails_and_gate(&lines, name);
    check_clamp(&lines, name, true);
}

fn check_rails_and_gate(lines: &[&[Point]], name: &str) {
    let mut segments: Vec<_> = lines
        .iter()
        .filter_map(|line| match **line {
            [[CHANNEL, from], [CHANNEL, to]] => Some((from.min(to), from.max(to))),
            _ => None,
        })
        .collect();
    segments.sort_unstable();
    let [low, middle, high] = segments.as_slice() else {
        panic!("{name} needs three channel segments: {segments:?}")
    };
    for (segment, y) in [(low, SOURCE), (middle, 0), (high, DRAIN)] {
        assert!(
            segment.0 < y && y < segment.1,
            "{name} channel segment {segment:?} misses {y}"
        );
    }
    for y in [SOURCE, DRAIN] {
        assert!(
            lines
                .iter()
                .any(|line| **line == [[CHANNEL, y], [PIN_X, y]]),
            "{name} rail at {y}"
        );
    }
    assert!(
        lines.iter().any(|line| matches!(**line,
            [[CHANNEL, 0], [join, 0], end]
                if CHANNEL < join && join < PIN_X && end == [join, SOURCE])),
        "{name} substrate must meet source"
    );
    // The insulated gate plate faces all three channel segments.
    assert!(
        lines.iter().any(|line| matches!(**line,
            [GATE, corner, bend, foot, top]
                if corner == [bend[0], 0]
                    && bend[1] == GATE_Y
                    && foot[1] == GATE_Y
                    && bend[0] < foot[0]
                    && top[0] == foot[0]
                    && CHANNEL - foot[0] > PEN
                    && foot[1] < low.1
                    && top[1] > high.0)),
        "{name} separated gate"
    );
}

// Apex and base height of each triangle with a horizontal base. The
// sideways arrow in the Standard drawing is not a diode.
fn diodes(lines: &[&[Point]]) -> Vec<(Point, i32)> {
    lines
        .iter()
        .filter_map(|line| match **line {
            [a, b, c, end] if a == end => [(a, b, c), (b, a, c), (c, a, b)]
                .into_iter()
                .find(|(apex, left, right)| {
                    left[1] == right[1] && apex[1] != left[1] && left[0] + right[0] == 2 * apex[0]
                })
                .map(|(apex, left, _)| (apex, left[1])),
            _ => None,
        })
        .collect()
}

fn crosses(line: &[Point], apex: Point) -> bool {
    line.windows(2).any(|ends| {
        ends[0][1] == apex[1]
            && ends[1][1] == apex[1]
            && ends[0][0].min(ends[1][0]) < apex[0]
            && apex[0] < ends[0][0].max(ends[1][0])
    })
}

// Applies to both styles. Unprotected parts have no diode at all.
fn check_clamp(lines: &[&[Point]], name: &str, iec: bool) {
    let found = diodes(lines);
    if !clamped(name) {
        assert!(found.is_empty(), "{name} unexpected diode {found:?}");
        return;
    }
    let [(apex, base)] = found.as_slice() else {
        panic!("{name} needs one gate clamp, found {found:?}")
    };
    assert!(
        GATE[0] < apex[0] && apex[0] < 0,
        "{name} clamp must join the gate lead"
    );
    assert!(
        *base < apex[1] && apex[1] < 0,
        "{name} clamp must conduct from source to gate"
    );
    // A third point would be a Zener or avalanche hook.
    let bars: Vec<_> = lines.iter().filter(|line| crosses(line, *apex)).collect();
    assert!(
        matches!(bars.as_slice(), [bar] if bar.len() == 2),
        "{name} needs one plain cathode bar: {bars:?}"
    );
    if iec {
        assert!(
            lines.contains(
                &[
                    [-1_650_000, 0],
                    [-1_650_000, -3_810_000],
                    [254_000, -3_810_000],
                    [254_000, SOURCE],
                    [CHANNEL, SOURCE]
                ]
                .as_slice()
            ),
            "{name} IEC clamp return must clear the gate plate"
        );
    }
    let leads = lines
        .iter()
        .filter(|line| {
            matches!(***line, [start, down, .., end]
                if start == [apex[0], 0]
                    && down[0] == apex[0]
                    && down[1] < *base
                    && end[1] == SOURCE
                    && (CHANNEL..=PIN_X).contains(&end[0]))
        })
        .count();
    assert_eq!(leads, 1, "{name} clamp must join gate and source");
}
