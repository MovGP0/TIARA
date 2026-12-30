use super::{Component, Point};

// Roles of pads 1, 2 and 3 in order, and the parts using them.
const PARTS: &[(&str, &[&str])] = &[
    ("SGD", &["2N7000"]),
    ("DGS", &["BS107", "BS108", "BS170", "BS250"]),
    (
        "GDS",
        &[
            "BSP89",
            "BSP129",
            "BUK7880-55A",
            "BUK9832-55A",
            "IRF840A",
            "NDT3055L",
            "ZXMP4A16G",
        ],
    ),
    (
        "GSD",
        &[
            "2N7002",
            "2N7002E",
            "2N7002H",
            "2N7002K",
            "2SK3019",
            "AO3400A",
            "BS170F",
            "BS870",
            "BSN20",
            "BSS123",
            "BSS127S",
            "BSS138",
            "BSS214NW",
            "DMG2302U",
            "DMG3402L",
            "DMG3404L",
            "DMG3406L",
            "DMG3414U",
            "DMG3418L",
            "DMN10H220L",
            "DMN10H700S",
            "DMN13H750S",
            "DMN2040U",
            "DMN2041L",
            "DMN2050L",
            "DMN2056U",
            "DMN2058U",
            "DMN2075U",
            "DMN2230U",
            "DMN24H11DS",
            "DMN24H3D5L",
            "DMN3042L",
            "DMN3051L",
            "DMN30H4D0L",
            "DMN3110S",
            "DMN3150L",
            "DMN3300U",
            "DMN3404L",
            "DMG1012T",
            "DMN60H080DS",
            "VN10LF",
            "ZVN3306F",
            "ZVN3310F",
            "ZVN3320F",
            "ZVN4106F",
            "ZXM61N02F",
            "ZXM61N03F",
            "ZXMN10A07F",
            "ZXMN2A01F",
            "ZXMN2A14F",
            "ZXMN2B01F",
            "ZXMN2B14FH",
            "ZXMN2F30FH",
            "ZXMN2F34FH",
            "ZXMN3A01F",
            "ZXMN3A14F",
            "ZXMN3B01F",
            "ZXMN3B14F",
            "ZXMN3F30FH",
            "ZXMN6A07F",
            "DMN6075S",
            "DMN6140L",
            "DMN67D7L",
            "DMN67D8L",
            "DMP3099L",
            "IRLML0030",
            "IRLML2060",
            "IRLML6244",
            "MMBF170",
            "SP2002KNC",
            "Si1308EDL",
            "T2N7002AK",
            "TSM2302CX",
            "CSD13380F3",
            "CSD25480F3",
        ],
    ),
];

// Heights of the drain and source rails, which are also the pin ends.
const DRAIN: i32 = 2_540_000;
const SOURCE: i32 = -2_540_000;
// Horizontal position of the drain and source pins.
const PIN_X: i32 = 2_540_000;
// A protected gate turns above the source rail to clear the diode return.
const GATE_Y: i32 = -2_032_000;
const IEC_PEN: i32 = 203_200;
const STANDARD_PEN: i32 = 254_000;
const STANDARD_CHANNEL: i32 = 762_000;
// Distance from the tip to the base of a Standard clamp triangle.
const STANDARD_CLAMP: i32 = 635_000;

fn roles(name: &str) -> Option<&'static str> {
    PARTS
        .iter()
        .find(|(_, parts)| parts.contains(&name))
        .map(|(roles, _)| *roles)
}

pub(super) fn contains(name: &str) -> bool {
    roles(name).is_some()
}

// Two opposed diodes between gate and source.
pub(super) fn clamped(name: &str) -> bool {
    matches!(
        name,
        "2N7002K"
            | "2SK3019"
            | "DMG1012T"
            | "DMN60H080DS"
            | "SP2002KNC"
            | "Si1308EDL"
            | "T2N7002AK"
    )
}

// Clamps joined at their cathodes. Other parts in this table join the anodes.
pub(super) fn common_cathode(name: &str) -> bool {
    matches!(name, "2SK3019" | "T2N7002AK" | "SP2002KNC")
}

// One gate diode ahead of a series gate resistor.
pub(super) fn single_protection(name: &str) -> bool {
    matches!(name, "CSD13380F3" | "CSD25480F3")
}

// A series gate resistor follows the protection diodes.
pub(super) fn series_gate(name: &str) -> bool {
    single_protection(name) || name == "T2N7002AK"
}

pub(super) fn avalanche(name: &str) -> bool {
    matches!(name, "BUK7880-55A" | "BUK9832-55A" | "BSS214NW" | "IRF840A")
}

pub(super) fn depletion(name: &str) -> bool {
    name == "BSP129"
}

// 1 for N-channel parts, -1 for P-channel parts.
pub(super) fn polarity(name: &str) -> i32 {
    if matches!(name, "BS250" | "ZXMP4A16G" | "CSD25480F3" | "DMP3099L") {
        -1
    } else {
        1
    }
}

pub(super) fn check(component: &Component, name: &str) {
    let Some(roles) = roles(name) else {
        panic!("{name} is not listed")
    };
    assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
    super::check_three_pin_mosfet(component, name, roles, polarity(name));
    check_standard_channel(component, name);
    check_body_diode_bar(&super::iec_lines(component), name);
}

// Bottom and top of each vertical two-point line, with its position.
fn vertical_segments(lines: &[&[Point]]) -> Vec<(i32, i32, i32)> {
    let mut segments: Vec<_> = lines
        .iter()
        .filter_map(|line| match **line {
            [[x, from], [end, to]] if x == end && from != to => {
                Some((x, from.min(to), from.max(to)))
            }
            _ => None,
        })
        .collect();
    segments.sort_unstable();
    segments
}

fn check_standard_channel(component: &Component, name: &str) {
    let mut segments = vertical_segments(&super::standard_lines(component));
    segments.retain(|(x, ..)| *x == STANDARD_CHANNEL);
    let expected = if depletion(name) { 1 } else { 3 };
    assert_eq!(segments.len(), expected, "{name} Standard channel");
    assert!(
        segments
            .windows(2)
            .all(|pair| pair[1].1 - pair[0].2 > STANDARD_PEN),
        "{name} merged Standard channel {segments:?}"
    );
}

// The only line between the gate plate and arrow spans both rails.
pub(super) fn check_depletion_channel(lines: &[&[Point]], arrow_x: i32, name: &str) {
    let mut segments = vertical_segments(lines);
    segments.retain(|(x, ..)| (1..arrow_x).contains(x));
    let [(_, bottom, top)] = segments.as_slice() else {
        panic!("{name} needs one continuous channel: {segments:?}")
    };
    assert!(
        *bottom < SOURCE && *top > DRAIN,
        "{name} channel must cross both rails"
    );
}

// Points following each horizontal bar that passes through a diode apex.
fn bar_ends<'a>(lines: &[&'a [Point]], apex: Point) -> Vec<&'a [Point]> {
    lines
        .iter()
        .filter_map(|line| match *line {
            [from, to, rest @ ..]
                if from[1] == apex[1]
                    && to[1] == apex[1]
                    && from[0].min(to[0]) < apex[0]
                    && apex[0] < from[0].max(to[0]) =>
            {
                Some(rest)
            }
            _ => None,
        })
        .collect()
}

// Apex and base height of every diode triangle.
fn diodes(lines: &[&[Point]]) -> Vec<(Point, i32)> {
    lines
        .iter()
        .filter_map(|line| match **line {
            [base, corner, apex, end] if base == end && base[1] == corner[1] => {
                Some((apex, base[1]))
            }
            _ => None,
        })
        .collect()
}

// The shared check accepts any matching bar. Here it must be the only one,
// so a plain bar cannot hide an unsupported avalanche hook.
fn check_body_diode_bar(lines: &[&[Point]], name: &str) {
    let mut body = diodes(lines);
    body.retain(|(apex, _)| apex[0] > PIN_X);
    let [(apex, _)] = body.as_slice() else {
        panic!("{name} needs one body diode: {body:?}")
    };
    let bars = bar_ends(lines, *apex);
    let hooks = usize::from(avalanche(name));
    assert!(
        matches!(bars.as_slice(), [rest] if rest.len() == hooks),
        "{name} body diode bar: {bars:?}"
    );
}

pub(super) fn check_protection(component: &Component, name: &str) {
    let lines = super::iec_lines(component);
    check_joined_rails(&lines, name);
    if single_protection(name) {
        check_single_clamp(&lines, name);
    } else {
        super::vishay::check_gate_clamp(component, name);
        if series_gate(name) {
            check_series_clamp(&lines, name, gate_end(component, name));
        }
    }
}

// Both rails and the body diode branch are one line on these templates.
fn check_joined_rails(lines: &[&[Point]], name: &str) {
    let Some((channel, branch)) = lines.iter().find_map(|line| match **line {
        [
            [channel, DRAIN],
            [branch, DRAIN],
            [below, SOURCE],
            [end, SOURCE],
        ] if channel == end
            && branch == below
            && (1..PIN_X).contains(&channel)
            && branch > PIN_X =>
        {
            Some((channel, branch))
        }
        _ => None,
    }) else {
        panic!("{name} missing diode loop")
    };
    let segments = vertical_segments(lines);
    for rail in [DRAIN, SOURCE] {
        assert!(
            segments
                .iter()
                .any(|&(x, bottom, top)| x == channel && bottom < rail && rail < top),
            "{name} channel must cross the rail at {rail}"
        );
    }
    assert!(
        diodes(lines)
            .iter()
            .any(|&(apex, base)| apex[0] == branch && apex[1].abs() < DRAIN && base.abs() < DRAIN),
        "{name} body diode must meet the loop"
    );
    assert!(
        lines.iter().any(
            |line| matches!(**line, [_, _, _, [bend, GATE_Y], [plate, top]]
                if bend == plate && top > 0 && channel - plate > IEC_PEN)
        ),
        "{name} gate must stay clear of the channel"
    );
}

// Left and right edges of the only rectangle, centred on the gate lead.
fn resistor(lines: &[&[Point]]) -> Option<(i32, i32)> {
    let boxes: Vec<_> = lines
        .iter()
        .filter_map(|line| match **line {
            [
                [left, top],
                [right, top_end],
                [right_end, bottom],
                [left_end, bottom_end],
                close,
            ] if close == [left, top]
                && top == top_end
                && bottom == bottom_end
                && left == left_end
                && right == right_end
                && left < right
                && top > 0
                && bottom == -top =>
            {
                Some((left, right))
            }
            _ => None,
        })
        .collect();
    match boxes.as_slice() {
        [edges] => Some(*edges),
        _ => None,
    }
}

// A line along the gate lead through the resistor would short it out.
fn bypassed(lines: &[&[Point]], (left, right): (i32, i32)) -> bool {
    lines.iter().any(|line| {
        line.windows(2).any(|pair| {
            pair[0][1] == 0
                && pair[1][1] == 0
                && pair[0][0].min(pair[1][0]) < right
                && pair[0][0].max(pair[1][0]) > left
        })
    })
}

pub(super) fn check_series_gate(lines: &[&[Point]], name: &str, pin_end: Point) {
    let Some((left, right)) = resistor(lines) else {
        panic!("{name} needs one series gate resistor")
    };
    assert!(
        pin_end[0] < left && lines.contains(&[pin_end, [left, 0]].as_slice()),
        "{name} gate pin must meet the resistor"
    );
    assert!(
        lines
            .iter()
            .any(|line| matches!(**line, [start, elbow, corner, bend, plate]
            if start == [right, 0]
                && elbow[1] == 0
                && elbow[0] > right
                && corner == [elbow[0], GATE_Y]
                && bend[1] == GATE_Y
                && bend[0] - corner[0] >= 2 * IEC_PEN
                && plate[0] == bend[0]
                && (1_460_000..DRAIN).contains(&plate[1]))),
        "{name} resistor must drive the gate at the source end"
    );
    assert!(
        !bypassed(lines, (left, right)),
        "{name} gate resistor is bypassed"
    );
}

// The cathode faces the gate on N-channel parts and the source on P-channel
// parts. The branch joins the gate lead ahead of the resistor.
fn check_single_clamp(lines: &[&[Point]], name: &str) {
    let mut gate = diodes(lines);
    gate.retain(|(apex, _)| apex[0] < 0);
    let &[(apex, base)] = gate.as_slice() else {
        panic!("{name} needs one gate diode: {gate:?}")
    };
    assert_eq!(
        (apex[1] - base).signum(),
        polarity(name),
        "{name} gate diode direction"
    );
    let bars = bar_ends(lines, apex);
    assert!(
        matches!(bars.as_slice(), [rest] if rest.is_empty()),
        "{name} gate diode needs one plain bar: {bars:?}"
    );
    let Some((left, _)) = resistor(lines) else {
        panic!("{name} needs one series gate resistor")
    };
    assert!(
        (SOURCE + 1..left).contains(&apex[0]),
        "{name} gate diode must join the pin side of the resistor"
    );
    assert!(
        apex[1].max(base) < 0
            && lines
                .iter()
                .any(|line| matches!(**line, [top, down, across, up, end]
                if top == [apex[0], 0]
                    && down[0] == top[0]
                    && down[1] < apex[1].min(base)
                    && across[1] == down[1]
                    && up == [across[0], SOURCE]
                    && end[1] == SOURCE
                    && end[0] > up[0]
                    && lines.iter().any(|rail| matches!(**rail, [_, _, _, last] if last == end)))),
        "{name} gate diode must join gate and source"
    );
}

// The opposed pair adds two triangles to the left of the transistor.
pub(super) fn check_standard_clamp(component: &Component, name: &str) {
    let (mut clamps, transistor): (Vec<_>, Vec<_>) = super::standard_triangles(component)
        .into_iter()
        .partition(|(tip, _)| tip[0] < 0);
    super::check_standard_directions(&transistor, name, polarity(name));
    clamps.sort_unstable_by_key(|(tip, _)| tip[1]);
    let &[(lower, lower_way), (upper, upper_way)] = clamps.as_slice() else {
        panic!("{name} needs two opposed Standard clamps: {clamps:?}")
    };
    let expected = if common_cathode(name) {
        [[0, 1], [0, -1]]
    } else {
        [[0, -1], [0, 1]]
    };
    assert_eq!(
        [lower_way, upper_way],
        expected,
        "{name} needs two opposed Standard clamps: {clamps:?}"
    );
    assert_eq!(lower[0], upper[0], "{name} Standard clamp branch");
    // The return must pass below the whole lower triangle.
    let lowest = if common_cathode(name) {
        lower[1] - STANDARD_CLAMP
    } else {
        lower[1]
    };

    let lines = super::standard_lines(component);
    for apex in [lower, upper] {
        assert!(
            lines
                .iter()
                .any(|line| matches!(**line, [first, from, to, last]
                if from[1] == apex[1]
                    && to[1] == apex[1]
                    && from[0].min(to[0]) < apex[0]
                    && apex[0] < from[0].max(to[0])
                    && (first[1] - from[1]).signum() * (last[1] - to[1]).signum() == -1)),
            "{name} Standard clamp cathode at {apex:?}"
        );
    }
    assert!(
        lines
            .iter()
            .any(|line| matches!(**line, [source, inner, down, across, top]
            if source == [PIN_X, SOURCE]
                && inner[1] == SOURCE
                && down[0] == inner[0]
                && down[1] < lowest
                && across == [lower[0], down[1]]
                && top == [upper[0], 0])),
        "{name} Standard clamp must join gate and source"
    );
    assert!(
        lines
            .iter()
            .any(|line| matches!(**line, [[from, 0], [to, 0]]
            if from.min(to) < upper[0] && upper[0] < from.max(to))),
        "{name} Standard clamp must meet the gate lead"
    );
    if series_gate(name) {
        check_standard_series_gate(&lines, name, gate_end(component, name), upper[0]);
    }
}

// Inner end of the gate pin.
fn gate_end(component: &Component, name: &str) -> Point {
    let gate = super::pin(component, name, "G");
    [gate.position_nm[0] + gate.length_nm, gate.position_nm[1]]
}

// The clamp leaves the gate lead between the pin and the resistor. Any line
// around the resistor must cross its middle, where only the resistor and the
// clamp return may pass.
fn check_resistor_after_clamp(
    lines: &[&[Point]],
    name: &str,
    pin_end: Point,
    clamp_x: i32,
    (left, right): (i32, i32),
) {
    assert!(
        (pin_end[0] + 1..left).contains(&clamp_x),
        "{name} clamp must join the pin side of the resistor"
    );
    assert!(
        lines.contains(&[pin_end, [left, 0]].as_slice()),
        "{name} gate pin must meet the resistor"
    );
    let middle = i32::midpoint(left, right);
    let crossing: Vec<_> = lines
        .iter()
        .filter(|line| {
            line.iter().any(|point| point[0] <= middle)
                && line.iter().any(|point| point[0] >= middle)
        })
        .collect();
    let returns = crossing
        .iter()
        .filter(|line| line.contains(&[clamp_x, 0]))
        .count();
    assert!(
        !bypassed(lines, (left, right)) && crossing.len() == 2 && returns == 1,
        "{name} series resistor is bypassed: {crossing:?}"
    );
}

// Both IEC clamp diodes share one branch ahead of the series resistor.
fn check_series_clamp(lines: &[&[Point]], name: &str, pin_end: Point) {
    let mut gate = diodes(lines);
    gate.retain(|(apex, _)| apex[0] < 0);
    let &[(first, _), (second, _)] = gate.as_slice() else {
        panic!("{name} needs two gate diodes: {gate:?}")
    };
    assert_eq!(first[0], second[0], "{name} clamp branch");
    let Some(edges) = resistor(lines) else {
        panic!("{name} needs one series gate resistor")
    };
    check_resistor_after_clamp(lines, name, pin_end, first[0], edges);
}

// The Standard resistor must also drive the gate plate directly.
fn check_standard_series_gate(lines: &[&[Point]], name: &str, pin_end: Point, clamp_x: i32) {
    let Some(edges) = resistor(lines) else {
        panic!("{name} needs one Standard series gate resistor")
    };
    check_resistor_after_clamp(lines, name, pin_end, clamp_x, edges);
    let segments = vertical_segments(lines);
    assert!(
        lines.iter().any(|line| matches!(**line, [start, plate]
            if start == [edges.1, 0]
                && plate[1] == 0
                && (edges.1 + 1..STANDARD_CHANNEL - STANDARD_PEN).contains(&plate[0])
                && segments
                    .iter()
                    .any(|&(x, bottom, top)| x == plate[0] && bottom < 0 && top > 0))),
        "{name} Standard resistor must drive the gate plate"
    );
}

const DIODE_UP: [Point; 4] = [
    [-2_413_000, -2_286_000],
    [-1_397_000, -2_286_000],
    [-1_905_000, -1_270_000],
    [-2_413_000, -2_286_000],
];

const CLAMP_BRANCH: [Point; 5] = [
    [-1_905_000, 0],
    [-1_905_000, -3_810_000],
    [254_000, -3_810_000],
    [254_000, SOURCE],
    [1_016_000, SOURCE],
];

const RAILS: [Point; 4] = [
    [1_016_000, DRAIN],
    [3_302_000, DRAIN],
    [3_302_000, SOURCE],
    [1_016_000, SOURCE],
];

const RESISTOR: [Point; 5] = [
    [-1_397_000, 381_000],
    [-381_000, 381_000],
    [-381_000, -381_000],
    [-1_397_000, -381_000],
    [-1_397_000, 381_000],
];

#[test]
fn n_channel_gate_diode_accepts_an_upward_cathode() {
    let bar = [[-2_413_000, DIODE_UP[2][1]], [-1_397_000, DIODE_UP[2][1]]];
    check_single_clamp(
        &[&DIODE_UP, &bar, &CLAMP_BRANCH, &RAILS, &RESISTOR],
        "CSD13380F3",
    );
}

#[test]
#[should_panic(expected = "gate diode direction")]
fn p_channel_gate_diode_rejects_an_upward_cathode() {
    let bar = [[-2_413_000, DIODE_UP[2][1]], [-1_397_000, DIODE_UP[2][1]]];
    check_single_clamp(
        &[&DIODE_UP, &bar, &CLAMP_BRANCH, &RAILS, &RESISTOR],
        "CSD25480F3",
    );
}

#[test]
fn a_line_through_the_gate_resistor_is_a_bypass() {
    let lead = [[-2_540_000, 0], [-1_397_000, 0]];
    let gate = [[-381_000, 0], [0, 0]];
    let short = [[-2_540_000, 0], [0, 0]];
    let edges = (-1_397_000, -381_000);
    assert_eq!(resistor(&[&RESISTOR]), Some(edges));
    assert!(!bypassed(&[&lead, &RESISTOR, &gate], edges));
    assert!(bypassed(&[&short, &RESISTOR], edges));
}

#[test]
#[should_panic(expected = "needs one continuous channel")]
fn depletion_channel_rejects_enhancement_segments() {
    let upper = [[635_000, 3_048_000], [635_000, 2_032_000]];
    let centre = [[635_000, 635_000], [635_000, -635_000]];
    let lower = [[635_000, -2_032_000], [635_000, -3_048_000]];
    check_depletion_channel(&[&upper, &centre, &lower], 1_016_000, "BSP129");
}

const GATE_LEAD: [Point; 2] = [[-2_540_000, 0], [-1_397_000, 0]];
const RESISTOR_EDGES: (i32, i32) = (-1_397_000, -381_000);

#[test]
fn series_resistor_after_the_clamp_is_accepted() {
    check_resistor_after_clamp(
        &[&GATE_LEAD, &RESISTOR, &CLAMP_BRANCH],
        "T2N7002AK",
        GATE_LEAD[0],
        CLAMP_BRANCH[0][0],
        RESISTOR_EDGES,
    );
}

#[test]
#[should_panic(expected = "clamp must join the pin side of the resistor")]
fn clamp_after_the_series_resistor_is_rejected() {
    let mut branch = CLAMP_BRANCH;
    branch[0][0] = 0;
    branch[1][0] = 0;
    check_resistor_after_clamp(
        &[&GATE_LEAD, &RESISTOR, &branch],
        "T2N7002AK",
        GATE_LEAD[0],
        branch[0][0],
        RESISTOR_EDGES,
    );
}

#[test]
#[should_panic(expected = "series resistor is bypassed")]
fn detour_around_the_series_resistor_is_rejected() {
    let detour = [
        GATE_LEAD[0],
        [-2_540_000, 1_000_000],
        [0, 1_000_000],
        [0, 0],
    ];
    check_resistor_after_clamp(
        &[&GATE_LEAD, &RESISTOR, &CLAMP_BRANCH, &detour],
        "T2N7002AK",
        GATE_LEAD[0],
        CLAMP_BRANCH[0][0],
        RESISTOR_EDGES,
    );
}
