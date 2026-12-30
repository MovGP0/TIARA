//! Precision amplifier pin assignments from the manufacturers' package diagrams.
use super::CernLead;
use tiara_parts::drawing::{Drawing, Geometry};

// LT6018 Rev A, DE12(10). Positions 2 and 4 have no metal.
const LT: &[CernLead] = &[
    ("1", "EN", "input"),
    ("3", "V+", "power_in"),
    ("5", "OUT", "output"),
    ("6", "NC", "no_connect"),
    ("7", "V-", "power_in"),
    ("8", "NC", "no_connect"),
    ("9", "IN+", "input"),
    ("10", "IN-", "input"),
    ("11", "NC", "no_connect"),
    ("12", "DGND", "power_in"),
    ("13", "EP", "passive"),
];

// DS20002188D and DS20002146D, Table 3-1. The original CERN unit D
// swapped pads 12 and 13. Keep the inverting input above the positive one.
const MCP: &[&[CernLead]] = &[
    &[
        ("1", "IN-", "input"),
        ("2", "IN+", "input"),
        ("16", "OUT", "tri_state"),
    ],
    &[
        ("5", "IN-", "input"),
        ("4", "IN+", "input"),
        ("6", "OUT", "tri_state"),
    ],
    &[
        ("9", "IN-", "input"),
        ("10", "IN+", "input"),
        ("8", "OUT", "tri_state"),
    ],
    &[
        ("13", "IN-", "input"),
        ("12", "IN+", "input"),
        ("14", "OUT", "tri_state"),
    ],
    &[
        ("3", "VDD", "power_in"),
        ("7", "CALBC/~{CSBC}", "input"),
        ("11", "VSS", "power_in"),
        ("15", "CALAD/~{CSAD}", "input"),
        ("17", "VSS", "power_in"),
    ],
];

// The D008 package uses the internal clock and a switched clamp.
const TLC: &[CernLead] = &[
    ("1", "CXA", "passive"),
    ("2", "IN-", "input"),
    ("3", "IN+", "input"),
    ("4", "VDD-", "power_in"),
    ("5", "CLAMP", "passive"),
    ("6", "OUT", "output"),
    ("7", "VDD+", "power_in"),
    ("8", "CXB", "passive"),
];

// ST TSV524, figure 1. The shared exposed pad may be left floating.
const fn tsv(minus: &'static str, plus: &'static str, out: &'static str) -> [CernLead; 8] {
    [
        (minus, "IN-", "input"),
        (plus, "IN+", "input"),
        (out, "OUT", "output"),
        ("2", "V+", "power_in"),
        ("3", "NC", "no_connect"),
        ("10", "NC", "no_connect"),
        ("11", "V-", "power_in"),
        ("17", "EP", "passive"),
    ]
}

pub(super) const CHANNELS: &[(&str, &[&[CernLead]])] = &[
    ("LT6018xDE", &[LT]),
    ("MCP629-E-ML", MCP),
    ("MCP659-E-ML", MCP),
    ("TLC2652C-8D", &[TLC]),
    (
        "TSV524IQ4T",
        &[
            &tsv("16", "1", "15"),
            &tsv("5", "4", "6"),
            &tsv("8", "9", "7"),
            &tsv("13", "12", "14"),
        ],
    ),
];

pub(super) fn check(name: &str, body: &Drawing) -> Result<(), String> {
    let control = body.pins.iter().any(|pin| pin.name == "VDD");
    if !control {
        let y = |label: &str| {
            body.pins
                .iter()
                .find(|pin| pin.name == label)
                .map(|p| p.position_nm[1])
                .ok_or(name)
        };
        let (top, bottom) = if name.ends_with(" [alt]") {
            ("IN+", "IN-")
        } else {
            ("IN-", "IN+")
        };
        assert!(y(top)? > y("OUT")? && y("OUT")? > y(bottom)?, "{name}");
    }
    if body.style == 2 {
        let gain = body
            .artwork
            .graphics
            .iter()
            .any(|g| matches!(&g.geometry, Geometry::Text { label } if label.value == "∞"));
        assert_eq!(gain, !control, "{name}");
    }
    Ok(())
}
