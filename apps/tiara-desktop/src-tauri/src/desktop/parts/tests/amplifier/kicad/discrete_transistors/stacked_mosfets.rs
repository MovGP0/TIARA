use super::{Component, Point};

// Pads 1, 2, 5 and 6 are the drain, stacked on one visible pin.
const SIX: &str = "DDGSDD";
// On the eight-lead devices both source and drain have stacked pins.
const EIGHT: &str = "SSSGDDDD";
const PIN_LENGTH: i32 = 2_540_000;

// Half the width of an IEC cathode bar, and the length of its hook.
const BAR: i32 = 508_000;
const HOOK: i32 = 254_000;

// Wires are in micrometres. Either drawing direction is accepted.
const STANDARD_WIRES: &[&[Point]] = &[
    // Gate plate and lead.
    &[[254, 1_905], [254, -1_905]],
    &[[254, 0], [-2_540, 0]],
    // Enhancement channel.
    &[[762, 2_286], [762, 1_270]],
    &[[762, 508], [762, -508]],
    &[[762, -1_270], [762, -2_286]],
    // Body diode loop, drain lead, and source lead with substrate tie.
    &[[762, 1_778], [3_302, 1_778], [3_302, -1_778], [762, -1_778]],
    &[[2_540, 2_540], [2_540, 1_778]],
    &[[2_540, -2_540], [2_540, 0], [762, 0]],
];

// Source to gate, through both protection diodes.
const STANDARD_CLAMP: &[Point] = &[
    [2_540, -2_540],
    [508, -2_540],
    [508, -3_175],
    [-2_286, -3_175],
    [-2_286, 0],
];

const IEC_WIRES: &[&[Point]] = &[
    // Gate lead and plate.
    &[[-2_540, 0], [-1_270, 0], [-1_270, -2_540], [0, -2_540]],
    &[[0, -2_540], [0, 2_540]],
    // Enhancement channel.
    &[[635, 3_048], [635, 2_032]],
    &[[635, 635], [635, -635]],
    &[[635, -2_032], [635, -3_048]],
    // Drain rail, source rail, substrate tie and body diode loop.
    &[[635, 2_540], [2_540, 2_540]],
    &[[635, -2_540], [2_540, -2_540]],
    &[[635, 0], [1_905, 0], [1_905, -2_540]],
    &[
        [2_540, 2_540],
        [3_302, 2_540],
        [3_302, -2_540],
        [2_540, -2_540],
    ],
];

const IEC_CLAMPED_WIRES: &[&[Point]] = &[
    // Gate lead and plate in one stroke.
    &[
        [-2_540, 0],
        [0, 0],
        [0, -2_032],
        [508, -2_032],
        [508, 1_650],
    ],
    // Enhancement channel.
    &[[1_016, 3_048], [1_016, 1_460]],
    &[[1_016, 800], [1_016, -800]],
    &[[1_016, -1_460], [1_016, -3_048]],
    // Both rails with the body diode loop, then the substrate tie.
    &[
        [1_016, 2_540],
        [3_302, 2_540],
        [3_302, -2_540],
        [1_016, -2_540],
    ],
    &[[1_016, 0], [2_159, 0], [2_159, -2_540]],
    // Gate to source, through both protection diodes.
    &[
        [-1_650, 0],
        [-1_650, -3_810],
        [254, -3_810],
        [254, -2_540],
        [1_016, -2_540],
    ],
];

pub(super) fn eight_leads(name: &str) -> bool {
    matches!(
        name,
        "IRF8721PBF-1"
            | "FDS2734"
            | "FDS6630A"
            | "IRF7403"
            | "Si4162DY"
            | "IRF7404"
            | "FDS9435A"
            | "IRF7606PBF"
            | "IRF7607PBF"
    )
}

pub(super) fn six_leads(name: &str) -> bool {
    matches!(
        name,
        "DMN3033LDM"
            | "RQ6E080AJ"
            | "RSQ030N08HZG"
            | "FDC2512"
            | "FDC86244"
            | "IRFTS9342PBF"
            | "PMN48XP"
            | "Si1442DH"
            | "Si3456DDV"
    )
}

// Two gate diodes with a common cathode.
fn clamped(name: &str) -> bool {
    name == "RSQ030N08HZG"
}

// Parts whose IEC body diode has a hooked cathode.
fn avalanche(name: &str) -> bool {
    matches!(
        name,
        "RQ6E080AJ" | "FDC2512" | "FDC86244" | "IRF8721PBF-1" | "FDS2734" | "Si4162DY"
    )
}

// 1 for N-channel parts, -1 for P-channel parts.
fn polarity(name: &str) -> i32 {
    if matches!(
        name,
        "IRFTS9342PBF" | "PMN48XP" | "IRF7404" | "FDS9435A" | "IRF7606PBF"
    ) {
        -1
    } else {
        1
    }
}

// 1 with the drain on top, -1 with the source on top.
fn drain_side(name: &str) -> i32 {
    if name == "IRF7607PBF" { -1 } else { 1 }
}

pub(super) fn check(component: &Component, name: &str) {
    assert!(six_leads(name) || eight_leads(name), "{name} is not listed");
    assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
    let mut circles = Vec::new();
    for graphic in &component.artwork.graphics {
        match (&graphic.geometry, graphic.style) {
            (super::Geometry::Circle { center, radius_nm }, 1) => {
                circles.push((*center, *radius_nm));
            }
            (super::Geometry::Polyline { .. }, 1 | 2) => (),
            _ => panic!("{name} unexpected graphic"),
        }
    }
    let mut expected = vec![
        ([1_651_000, 0], 2_794_000),
        ([2_540_000, -1_778_000], 254_000),
        ([2_540_000, 1_778_000], 254_000),
    ];
    if clamped(name) {
        expected.extend([
            ([-2_286_000, 0], 254_000),
            ([2_540_000, -2_540_000], 254_000),
        ]);
    }
    expected.sort_unstable();
    circles.sort_unstable();
    assert_eq!(circles, expected, "{name} enclosure and junctions");
    check_terminals(component, name);
    check_standard(component, name);
    check_iec(component, name);
}

fn check_terminals(component: &Component, name: &str) {
    let eight = eight_leads(name);
    let roles = if eight { EIGHT } else { SIX };
    super::check_pads(component, name, roles);
    assert_eq!(component.pins.len(), roles.len(), "{name} pad count");
    let drain = drain_side(name);
    for pad in &component.pins {
        let number = pad.number.as_str();
        let hidden = if eight {
            matches!(number, "2" | "3" | "6" | "7" | "8")
        } else {
            matches!(number, "2" | "5" | "6")
        };
        let side = match pad.name.as_str() {
            "S" => -drain,
            "D" => drain,
            "G" => 0,
            _ => panic!("{name} unexpected terminal {}", pad.name),
        };
        let (position, angle, kind) = match side {
            0 => ([-5_080_000, 0], 0, "input"),
            1 => ([2_540_000, 5_080_000], 270, "passive"),
            _ => ([2_540_000, -5_080_000], 90, "passive"),
        };
        // Unit 1 and style 0: the same pins serve both drawings.
        assert_eq!((pad.unit, pad.style), (1, 0), "{name} pad {number}");
        assert_eq!(pad.position_nm, position, "{name} pad {number}");
        assert_eq!(pad.length_nm, PIN_LENGTH, "{name} pad {number}");
        assert_eq!(pad.angle, angle, "{name} pad {number} rotation");
        assert_eq!(pad.electrical, kind, "{name} pad {number} type");
        assert_eq!(pad.shape, "line", "{name} pad {number} style");
        assert_eq!(pad.hidden, hidden, "{name} pad {number} visibility");
    }
}

fn check_standard(component: &Component, name: &str) {
    let lines = super::standard_lines(component);
    let polarity = polarity(name);
    let forward = polarity * drain_side(name);
    let clamp = clamped(name);
    check_wires(&lines, STANDARD_WIRES, name);
    if clamp {
        check_wires(&lines, &[STANDARD_CLAMP], name);
    }

    // Tip and direction of the substrate arrow and of every diode.
    let arrow_x = if polarity > 0 { 1_016_000 } else { 2_286_000 };
    let mut expected = vec![
        ([arrow_x, 0], [-polarity, 0]),
        ([3_302_000, forward * 381_000], [0, forward]),
    ];
    if clamp {
        expected.extend([
            ([-2_286_000, -1_270_000], [0, -1]),
            ([-2_286_000, -2_032_000], [0, 1]),
        ]);
    }
    expected.sort_unstable();
    let mut actual = super::standard_triangles(component);
    actual.sort_unstable();
    assert_eq!(actual, expected, "{name} Standard arrow and diodes");

    if name == "Si3456DDV" {
        check_wires(&lines, &[&[[2921, 381], [3683, 381]]], name);
    } else {
        check_wires(
            &lines,
            &[&[
                [2794, polarity * 508],
                [2921, polarity * 381],
                [3683, polarity * 381],
                [3810, polarity * 254],
            ]],
            name,
        );
    }
    if clamp {
        check_wires(
            &lines,
            &[
                &[
                    [-2794, -1397],
                    [-2667, -1270],
                    [-1905, -1270],
                    [-1778, -1143],
                ],
                &[
                    [-1778, -1905],
                    [-1905, -2032],
                    [-2667, -2032],
                    [-2794, -2159],
                ],
            ],
            name,
        );
    }
    // Each diode is a triangle and a bar; the arrow is one triangle.
    assert_eq!(
        lines.len(),
        STANDARD_WIRES.len() + usize::from(clamp) + 2 * expected.len() - 1,
        "{name} unexpected Standard lines"
    );
}

fn check_iec(component: &Component, name: &str) {
    let lines = super::iec_lines(component);
    let polarity = polarity(name);
    let forward = polarity * drain_side(name);
    let clamp = clamped(name);
    let wires = if clamp { IEC_CLAMPED_WIRES } else { IEC_WIRES };
    check_wires(&lines, wires, name);

    let (tip, direction) = super::open_arrow(&lines, name);
    assert_eq!(tip[1], 0, "{name} arrow is centred");
    assert_eq!(direction, [-polarity, 0], "{name} substrate arrow");
    super::check_enhancement_channel(&lines, tip[0], name);
    super::avalanche::check_arrow_clearance(&lines, tip, name);

    let mut expected = vec![([3_302_000, forward * 508_000], forward)];
    if clamp {
        // The apexes face each other, so both cathodes point inward.
        expected.extend([
            ([-1_650_000, -1_524_000], -1),
            ([-1_650_000, -2_286_000], 1),
        ]);
    }
    expected.sort_unstable();
    let mut actual = iec_diodes(&lines);
    actual.sort_unstable();
    assert_eq!(actual, expected, "{name} IEC diodes");

    for (apex, forward) in &expected {
        let hooked = apex[0] < 0 || avalanche(name);
        check_iec_cathode(&lines, *apex, *forward, hooked, name);
    }
    // Each diode is a triangle and a bar; the arrow is one line.
    assert_eq!(
        lines.len(),
        wires.len() + 1 + 2 * expected.len(),
        "{name} unexpected IEC lines"
    );
}

fn check_wires(lines: &[&[Point]], wires: &[&[Point]], name: &str) {
    for wire in wires {
        let scaled: Vec<Point> = wire
            .iter()
            .map(|&[x, y]| [x * 1_000, y * drain_side(name) * 1_000])
            .collect();
        let found = lines
            .iter()
            .filter(|line| line.iter().eq(scaled.iter()) || line.iter().eq(scaled.iter().rev()))
            .count();
        assert_eq!(found, 1, "{name} wire {wire:?}");
    }
}

// Apex and vertical conducting direction of every symmetric triangle.
fn iec_diodes(lines: &[&[Point]]) -> Vec<(Point, i32)> {
    lines
        .iter()
        .filter_map(|line| match **line {
            [base, corner, apex, end]
                if base == end
                    && base[1] == corner[1]
                    && base[0] + corner[0] == 2 * apex[0]
                    && base[0].abs_diff(apex[0]) == 508_000
                    && base[1].abs_diff(apex[1])
                        == if apex[0] < 0 { 889_000 } else { 1_016_000 } =>
            {
                Some((apex, (apex[1] - base[1]).signum()))
            }
            _ => None,
        })
        .collect()
}

// A hook turns back towards the anode at the right end of the bar.
fn check_iec_cathode(lines: &[&[Point]], apex: Point, forward: i32, hooked: bool, name: &str) {
    let [x, y] = apex;
    let mut expected = vec![[x - BAR, y], [x + BAR, y]];
    if hooked {
        expected.push([x + BAR, y - forward * HOOK]);
    }
    let bars: Vec<&[Point]> = lines
        .iter()
        .copied()
        .filter(|line| crosses(line, apex))
        .collect();
    assert!(
        matches!(bars.as_slice(), [bar] if *bar == expected.as_slice() || bar.iter().eq(expected.iter().rev())),
        "{name} cathode at {apex:?}"
    );
}

// Whether a horizontal segment of the line passes through the point.
fn crosses(line: &[Point], point: Point) -> bool {
    line.windows(2).any(|segment| {
        matches!(*segment, [from, to]
            if from[1] == point[1]
                && to[1] == point[1]
                && from[0].min(to[0]) < point[0]
                && point[0] < from[0].max(to[0]))
    })
}
