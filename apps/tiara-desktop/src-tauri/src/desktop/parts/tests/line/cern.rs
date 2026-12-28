//! Additional Standard Logic packages with visible supply pins.
use super::{Case, Drawing, Geometry, check_library};
pub(super) fn check_banks(body: &Drawing, model: &str) {
    let (groups, resistance) = match model {
        "74162244" => (4, "25 Ω"),
        "742244ABQ" => (2, "30 Ω"),
        _ => return,
    };
    let labels: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } => Some(label.value.as_str()),
            _ => None,
        })
        .collect();
    let count = |name: &str| labels.iter().filter(|s| **s == name).count();
    assert_eq!(count(resistance), 4 * groups);
    for n in 1..=groups {
        assert_eq!(count(&format!("EN{n}")), 1);
        assert_eq!(count(&n.to_string()), 4);
    }
}

pub(super) fn check_polarity(body: &Drawing) {
    let mut bubbles: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Circle { center, .. } => Some(center[1]),
            _ => None,
        })
        .collect();
    let mut negative: Vec<_> = body
        .pins
        .iter()
        .filter(|p| matches!(p.number.as_str(), "6" | "7"))
        .map(|p| p.position_nm[1])
        .collect();
    bubbles.sort_unstable();
    negative.sort_unstable();
    assert_eq!(negative.len(), 2);
    assert_eq!(bubbles, negative, "Inversion belongs to Z and B");
}
const CASES: &[Case] = &[
    Case {
        model: "100EL17",
        pins: &[
            "1:VCC:w 2:D0:i 3:~{D0}:i 4:D1:i 5:~{D1}:i 6:D2:i 7:~{D2}:i 8:D3:i 9:~{D3}:i 10:VBB:v 11:VEE:w 12:~{Q3}:o 13:Q3:o 14:~{Q2}:o 15:Q2:o 16:~{Q1}:o 17:Q1:o 18:~{Q0}:o 19:Q0:o 20:VCC:w",
        ],
        inverted: "3 5 7 9 12 14 16 18",
        tri_state: "",
        nc: "",
        units: &[],
    },
    Case {
        model: "100EP16",
        pins: &["2:D:i 3:~{D}:i 4:VBB:v 5:VEE:w 6:~{Q}:o 7:Q:o 8:VCC:w"],
        inverted: "3 6",
        tri_state: "",
        nc: "1",
        units: &[],
    },
    Case {
        model: "10EP16",
        pins: &["2:D:i 3:~{D}:i 4:VBB:v 5:VEE:w 6:~{Q}:o 7:Q:o 8:VCC:w"],
        inverted: "3 6",
        tri_state: "",
        nc: "1",
        units: &[],
    },
    Case {
        model: "100EP16VA",
        pins: &["2:D:i 3:~{D}:i 4:VBB:v 5:VEE:w 6:~{QHG}:o 7:QHG:o 8:VCC:w"],
        inverted: "3 6",
        tri_state: "",
        nc: "1",
        units: &[],
    },
    Case {
        model: "74162244",
        pins: &[
            "1:1~{OE}:i 2:O0:o 3:O1:o 4:GND:w 5:O2:o 6:O3:o 7:VCC:w 8:O4:o 9:O5:o 10:GND:w 11:O6:o 12:O7:o 13:O8:o 14:O9:o 15:GND:w 16:O10:o 17:O11:o 18:VCC:w 19:O12:o 20:O13:o 21:GND:w 22:O14:o 23:O15:o 24:4~{OE}:i 25:3~{OE}:i 26:I15:i 27:I14:i 28:GND:w 29:I13:i 30:I12:i 31:VCC:w 32:I11:i 33:I10:i 34:GND:w 35:I9:i 36:I8:i 37:I7:i 38:I6:i 39:GND:w 40:I5:i 41:I4:i 42:VCC:w 43:I3:i 44:I2:i 45:GND:w 46:I1:i 47:I0:i 48:2~{OE}:i",
        ],
        inverted: "1 24 25 48",
        tri_state: "2 3 5 6 8 9 11 12 13 14 16 17 19 20 22 23",
        nc: "",
        units: &[],
    },
    Case {
        model: "742244ABQ",
        pins: &[
            "1:1~{OE}:i 19:2~{OE}:i 2:1A0:i 4:1A1:i 6:1A2:i 8:1A3:i 17:2A0:i 15:2A1:i 13:2A2:i 11:2A3:i 20:VCC:w 18:1Y0:o 16:1Y1:o 14:1Y2:o 12:1Y3:o 3:2Y0:o 5:2Y1:o 7:2Y2:o 9:2Y3:o 10:GND:w 21:EP:p",
        ],
        inverted: "1 19",
        tri_state: "18 16 14 12 3 5 7 9",
        nc: "",
        units: &[],
    },
    Case {
        model: "74365",
        pins: &[
            "1:~{OE1}:i 15:~{OE2}:i 2:A1:i 4:A2:i 6:A3:i 10:A4:i 12:A5:i 14:A6:i 16:VCC:w 3:Y1:o 5:Y2:o 7:Y3:o 9:Y4:o 11:Y5:o 13:Y6:o 8:GND:w",
        ],
        inverted: "1 15",
        tri_state: "3 5 7 9 11 13",
        nc: "",
        units: &[],
    },
    Case {
        model: "74540",
        pins: &[
            "1:~{OE}1:i 19:~{OE}2:i 2:A1:i 3:A2:i 4:A3:i 5:A4:i 6:A5:i 7:A6:i 8:A7:i 9:A8:i 20:VCC:w 18:~{Y}1:o 17:~{Y}2:o 16:~{Y}3:o 15:~{Y}4:o 14:~{Y}5:o 13:~{Y}6:o 12:~{Y}7:o 11:~{Y}8:o 10:GND:w",
        ],
        inverted: "1 19 18 17 16 15 14 13 12 11",
        tri_state: "18 17 16 15 14 13 12 11",
        nc: "",
        units: &[],
    },
    Case {
        model: "74541",
        pins: &[
            "1:~{OE}1:i 19:~{OE}2:i 2:A1:i 3:A2:i 4:A3:i 5:A4:i 6:A5:i 7:A6:i 8:A7:i 9:A8:i 20:VCC:w 18:Y1:o 17:Y2:o 16:Y3:o 15:Y4:o 14:Y5:o 13:Y6:o 12:Y7:o 11:Y8:o 10:GND:w",
        ],
        inverted: "1 19",
        tri_state: "18 17 16 15 14 13 12 11",
        nc: "",
        units: &[],
    },
    Case {
        model: "74540_EP",
        pins: &[
            "1:~{OE}1:i 19:~{OE}2:i 2:A1:i 3:A2:i 4:A3:i 5:A4:i 6:A5:i 7:A6:i 8:A7:i 9:A8:i 20:VCC:w 18:~{Y}1:o 17:~{Y}2:o 16:~{Y}3:o 15:~{Y}4:o 14:~{Y}5:o 13:~{Y}6:o 12:~{Y}7:o 11:~{Y}8:o 10:GND:w 21:EP:p",
        ],
        inverted: "1 19 18 17 16 15 14 13 12 11",
        tri_state: "18 17 16 15 14 13 12 11",
        nc: "",
        units: &[],
    },
    Case {
        model: "74541_EP",
        pins: &[
            "1:~{OE}1:i 19:~{OE}2:i 2:A1:i 3:A2:i 4:A3:i 5:A4:i 6:A5:i 7:A6:i 8:A7:i 9:A8:i 20:VCC:w 18:Y1:o 17:Y2:o 16:Y3:o 15:Y4:o 14:Y5:o 13:Y6:o 12:Y7:o 11:Y8:o 10:GND:w 21:EP:p",
        ],
        inverted: "1 19",
        tri_state: "18 17 16 15 14 13 12 11",
        nc: "",
        units: &[],
    },
    Case {
        model: "74541_a",
        pins: &[
            "1:~{OE}1:i 19:~{OE}2:i 2:A0:i 3:A1:i 4:A2:i 5:A3:i 6:A4:i 7:A5:i 8:A6:i 9:A7:i 20:VCC:w 18:Y0:o 17:Y1:o 16:Y2:o 15:Y3:o 14:Y4:o 13:Y5:o 12:Y6:o 11:Y7:o 10:GND:w",
        ],
        inverted: "1 19",
        tri_state: "18 17 16 15 14 13 12 11",
        nc: "",
        units: &[],
    },
    Case {
        model: "74HC7541D",
        pins: &[
            "1:~{OE}1:i 19:~{OE}2:i 2:A0:i 3:A1:i 4:A2:i 5:A3:i 6:A4:i 7:A5:i 8:A6:i 9:A7:i 20:VCC:w 18:Y0:o 17:Y1:o 16:Y2:o 15:Y3:o 14:Y4:o 13:Y5:o 12:Y6:o 11:Y7:o 10:GND:w",
        ],
        inverted: "1 19",
        tri_state: "18 17 16 15 14 13 12 11",
        nc: "",
        units: &[],
    },
    Case {
        model: "75LBC179",
        pins: &["2:R:o 3:D:i 1:VCC:w 8:A:i 7:B:i 5:Y:o 6:Z:o 4:GND:w"],
        inverted: "7 6",
        tri_state: "",
        nc: "",
        units: &[],
    },
];
#[test]
fn cern_ecl_and_bus_drivers() -> Result<(), String> {
    check_library("cern/SchLib", "Standard Logic", CASES, false)
}
