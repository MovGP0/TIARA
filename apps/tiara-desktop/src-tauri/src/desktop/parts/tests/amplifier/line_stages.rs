//! CERN differential comparators, gated sense amplifiers and DSL line drivers.
use super::CernLead;
use tiara_parts::drawing::{Drawing, Geometry};

const TLV3604_1: &[CernLead] = &[
    ("1", "Q", "output"),
    ("2", "VEE", "power_in"),
    ("3", "VP", "input"),
    ("4", "VN", "input"),
    ("5", "VCC", "power_in"),
    ("6", "~{Q}", "output"),
];

const NE521_1: &[CernLead] = &[
    ("1", "IN_1A", "input"),
    ("2", "IN_1B", "input"),
    ("3", "NC", "no_connect"),
    ("4", "OUT_1Y", "output"),
    ("5", "STB_1G", "input"),
    ("6", "STB_S", "input"),
    ("7", "GND", "power_in"),
    ("8", "STB_2G", "input"),
    ("9", "OUT_2Y", "output"),
    ("10", "NC", "no_connect"),
    ("11", "IN_2B", "input"),
    ("12", "IN_2A", "input"),
    ("13", "V-", "power_in"),
    ("14", "V+", "power_in"),
];

const LMH7324SQ_1: &[CernLead] = &[
    ("1", "Vcco", "power_in"),
    ("2", "VOUT-", "output"),
    ("3", "VOUT+", "output"),
    ("4", "Vee", "power_in"),
    ("29", "Vee", "power_in"),
    ("30", "IN+", "input"),
    ("31", "IN-", "input"),
    ("32", "Vcci", "power_in"),
    ("33", "Exposed_Pad", "passive"),
];
const LMH7324SQ_2: &[CernLead] = &[
    ("5", "Vee", "power_in"),
    ("6", "VOUT+", "output"),
    ("7", "VOUT-", "output"),
    ("8", "Vcco", "power_in"),
    ("9", "Vcci", "power_in"),
    ("10", "IN-", "input"),
    ("11", "IN+", "input"),
    ("12", "Vee", "power_in"),
    ("33", "Exposed_Pad", "passive"),
];
const LMH7324SQ_3: &[CernLead] = &[
    ("13", "Vee", "power_in"),
    ("14", "IN+", "input"),
    ("15", "IN-", "input"),
    ("16", "Vcci", "power_in"),
    ("17", "Vcco", "power_in"),
    ("18", "VOUT-", "output"),
    ("19", "VOUT+", "output"),
    ("20", "Vee", "power_in"),
    ("33", "Exposed_Pad", "passive"),
];
const LMH7324SQ_4: &[CernLead] = &[
    ("21", "Vee", "power_in"),
    ("22", "VOUT+", "output"),
    ("23", "VOUT-", "output"),
    ("24", "Vcco", "power_in"),
    ("25", "Vcci", "power_in"),
    ("26", "IN-", "input"),
    ("27", "IN+", "input"),
    ("28", "Vee", "power_in"),
    ("33", "Exposed_Pad", "passive"),
];

const THS6042_1: &[CernLead] = &[
    ("1", "D1_OUT", "output"),
    ("2", "D1_IN-", "input"),
    ("3", "D1_IN+", "input"),
    ("4", "VCC-", "power_in"),
    ("5", "D2_IN+", "input"),
    ("6", "D2_IN-", "input"),
    ("7", "D2_OUT", "output"),
    ("8", "VCC+", "power_in"),
    ("9", "EP", "passive"),
];

const LT1739CFE_1: &[CernLead] = &[
    ("3", "-IN", "input"),
    ("4", "+IN", "input"),
    ("18", "OUT", "tri_state"),
];
const LT1739CFE_2: &[CernLead] = &[
    ("7", "+IN", "input"),
    ("8", "-IN", "input"),
    ("13", "OUT", "tri_state"),
];
const LT1739CFE_3: &[CernLead] = &[
    ("1", "V-", "power_in"),
    ("5", "SHD", "input"),
    ("6", "SHDREF", "input"),
    ("10", "V-", "power_in"),
    ("11", "V-", "power_in"),
    ("14", "V+", "power_in"),
    ("17", "V+", "power_in"),
    ("20", "V-", "power_in"),
    ("21", "EP", "power_in"),
];
const LT1739CFE_4: &[CernLead] = &[
    ("2", "NC", "no_connect"),
    ("9", "NC", "no_connect"),
    ("12", "NC", "no_connect"),
    ("15", "NC", "no_connect"),
    ("16", "NC", "no_connect"),
    ("19", "NC", "no_connect"),
];
const LT1739CUE_1: &[CernLead] = &[
    ("1", "-IN", "input"),
    ("2", "+IN", "input"),
    ("11", "OUT", "tri_state"),
];
const LT1739CUE_2: &[CernLead] = &[
    ("5", "+IN", "input"),
    ("6", "-IN", "input"),
    ("8", "OUT", "tri_state"),
];
const LT1739CUE_3: &[CernLead] = &[
    ("3", "SHD", "input"),
    ("4", "SHDREF", "input"),
    ("7", "V-", "power_in"),
    ("9", "V+", "power_in"),
    ("10", "V+", "power_in"),
    ("12", "V-", "power_in"),
    ("13", "EP", "power_in"),
];

const LT6300CGN_1: &[CernLead] = &[
    ("2", "-IN", "input"),
    ("3", "+IN", "input"),
    ("15", "OUT", "tri_state"),
];
const LT6300CGN_2: &[CernLead] = &[
    ("6", "+IN", "input"),
    ("7", "-IN", "input"),
    ("10", "OUT", "tri_state"),
];
const LT6300CGN_3: &[CernLead] = &[
    ("1", "V-", "power_in"),
    ("4", "SHD", "input"),
    ("5", "SHDREF", "input"),
    ("8", "V-", "power_in"),
    ("9", "V-", "power_in"),
    ("11", "NC", "no_connect"),
    ("12", "V+", "power_in"),
    ("13", "V+", "power_in"),
    ("14", "NC", "no_connect"),
    ("16", "V-", "power_in"),
];

pub(super) const CHANNELS: &[(&str, &[&[CernLead]])] = &[
    ("TLV3604", &[TLV3604_1]),
    ("NE521", &[NE521_1]),
    (
        "LMH7324SQ",
        &[LMH7324SQ_1, LMH7324SQ_2, LMH7324SQ_3, LMH7324SQ_4],
    ),
    ("THS6042", &[THS6042_1]),
    (
        "LT1739CFE",
        &[LT1739CFE_1, LT1739CFE_2, LT1739CFE_3, LT1739CFE_4],
    ),
    ("LT1739CUE", &[LT1739CUE_1, LT1739CUE_2, LT1739CUE_3]),
    ("LT6300CGN", &[LT6300CGN_1, LT6300CGN_2, LT6300CGN_3]),
];

const COMPARATOR_LABELS: &[(&str, usize)] =
    &[("UCOMP", 1), ("X", 1), ("Y", 1), ("X > Y", 1), ("X < Y", 1)];

const NE521_LABELS: &[(&str, usize)] = &[
    ("UCOMP", 2),
    ("X1", 1),
    ("Y1", 1),
    ("X2", 1),
    ("Y2", 1),
    ("X1 > Y1", 1),
    ("X2 > Y2", 1),
    ("S", 1),
    ("1G", 1),
    ("2G", 1),
    ("S·1G = 0 → 1", 1),
    ("S·2G = 0 → 1", 1),
];

fn order_chains(name: &str, unit: usize) -> Result<&'static [&'static [&'static str]], String> {
    let chains: &[&[&str]] = match (name, unit) {
        ("TLV3604", 1) => &[&["3", "4"], &["6", "1"]],
        ("TLV3604 [alt]", 1) => &[&["4", "3"], &["1", "6"]],
        ("NE521", 1) => &[&["1", "2", "5", "6", "8", "12", "11"], &["4", "9"]],
        ("LMH7324SQ", 1) => &[&["30", "31"], &["2", "3"]],
        ("LMH7324SQ", 2) => &[&["11", "10"], &["7", "6"]],
        ("LMH7324SQ", 3) => &[&["14", "15"], &["18", "19"]],
        ("LMH7324SQ", 4) => &[&["27", "26"], &["23", "22"]],
        ("THS6042", 1) => &[&["2", "3", "5", "6"], &["1", "7"]],
        ("LT1739CFE", 1) => &[&["3", "4"]],
        ("LT1739CFE", 2) => &[&["8", "7"]],
        ("LT1739CUE", 1) => &[&["1", "2"]],
        ("LT1739CUE", 2) => &[&["6", "5"]],
        ("LT6300CGN", 1) => &[&["2", "3"]],
        ("LT6300CGN", 2) => &[&["7", "6"]],
        // Supply and unconnected units have no signal pairs.
        ("LT1739CFE", 3 | 4) | ("LT1739CUE" | "LT6300CGN", 3) => &[],
        _ => return Err(format!("{name} unit {unit} has no order table")),
    };
    Ok(chains)
}

fn check_order(name: &str, unit: usize, body: &Drawing) -> Result<(), String> {
    for chain in order_chains(name, unit)? {
        for pair in chain.windows(2) {
            let &[upper, lower] = pair else {
                continue;
            };
            let above = body
                .terminal(upper)
                .ok_or_else(|| format!("{name} unit {unit} missing {upper}"))?;
            let below = body
                .terminal(lower)
                .ok_or_else(|| format!("{name} unit {unit} missing {lower}"))?;
            if above.position_nm[1] <= below.position_nm[1] {
                return Err(format!(
                    "{name} unit {unit} pad {upper} must be above pad {lower}"
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn check(name: &str, unit: usize, body: &Drawing) -> Result<(), String> {
    check_order(name, unit, body)?;
    if body.style != 2 {
        return Ok(());
    }
    let mut boxes = 0;
    let mut directions = 0;
    let mut high_z = 0;
    let mut labels = Vec::new();
    for graphic in &body.artwork.graphics {
        match &graphic.geometry {
            Geometry::Rectangle { .. } => boxes += 1,
            Geometry::Text { label } => labels.push(label.value.as_str()),
            Geometry::Polyline { points } => {
                if let [a, b, c, end] = points.as_slice()
                    && a == end
                {
                    if a[0] == c[0] && b[0] > a[0] && b[1] == i32::midpoint(a[1], c[1]) {
                        assert!(
                            b[0].abs_diff(a[0]) <= 5_080_000 && a[1].abs_diff(c[1]) <= 5_080_000
                        );
                        directions += 1;
                    } else {
                        assert!(
                            a[1] == b[1]
                                && a[0] < b[0]
                                && c[1] < a[1]
                                && c[0] == i32::midpoint(a[0], b[0]),
                            "{name} unit {unit} unexpected triangle"
                        );
                        high_z += 1;
                    }
                }
            }
            _ => {}
        }
    }
    assert_eq!(boxes, 1, "{name} unit {unit} rectangles");
    let (expected, markers, words): (usize, usize, &[(&str, usize)]) = match name {
        "NE521" => (0, 0, NE521_LABELS),
        "TLV3604" | "TLV3604 [alt]" | "LMH7324SQ" => (0, 0, COMPARATOR_LABELS),
        "THS6042" => (2, 0, &[]),
        _ if unit <= 2 => (1, 1, &[]),
        _ => (0, 0, &[]),
    };
    assert_eq!(
        (directions, high_z),
        (expected, markers),
        "{name} unit {unit} driver marks"
    );
    for &(label, count) in words {
        assert_eq!(
            labels.iter().filter(|&&s| s == label).count(),
            count,
            "{name} unit {unit} label {label}"
        );
    }
    Ok(())
}
