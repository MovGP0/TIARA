//! Manufacturer package pinouts for analog isolation, charge conversion and references.
use super::CernLead;
use tiara_parts::drawing::{Drawing, Geometry};

// The AD202 has a DC supply on 31. The AD208 uses clock power on 33.
const AD202: &[CernLead] = &[
    ("1", "+IN", "input"),
    ("2", "IN/VISO_COM", "power_in"),
    ("3", "-IN", "input"),
    ("4", "IN_FB", "output"),
    ("5", "-VISO_OUT", "power_out"),
    ("6", "+VISO_OUT", "power_out"),
    ("31", "15V_PW_IN", "power_in"),
    ("32", "CLK/PW_COM", "power_in"),
    ("37", "OUT_LO", "passive"),
    ("38", "OUT_HI", "output"),
];

const AD208: &[CernLead] = &[
    ("1", "+IN", "input"),
    ("2", "IN_COM", "power_in"),
    ("3", "-IN", "input"),
    ("4", "IN_FB", "output"),
    ("5", "-VISO_OUT", "power_out"),
    ("6", "+VISO_OUT", "power_out"),
    ("32", "CLK_COM", "power_in"),
    ("33", "CLK_IN", "input"),
    ("37", "OUT_LO", "passive"),
    ("38", "OUT_HI", "output"),
];

const AD210: &[CernLead] = &[
    ("1", "VO", "output"),
    ("2", "OCOM", "power_in"),
    ("3", "+VOSS", "power_out"),
    ("4", "-VOSS", "power_out"),
    ("14", "+VISS", "power_out"),
    ("15", "-VISS", "power_out"),
    ("16", "FB", "output"),
    ("17", "-IN", "input"),
    ("18", "ICOM", "power_in"),
    ("19", "+IN", "input"),
    ("29", "PWRCOM", "power_in"),
    ("30", "PWR", "power_in"),
];

const AD215: &[CernLead] = &[
    ("1", "IN+", "input"),
    ("2", "IN_COM", "power_in"),
    ("3", "IN-", "input"),
    ("4", "FB", "output"),
    ("5", "-VISO_OUT", "power_out"),
    ("6", "+VISO_OUT", "power_out"),
    ("36", "TRIM", "input"),
    ("37", "OUT_LO", "passive"),
    ("38", "OUT_HI", "output"),
    ("42", "+15VIN", "power_in"),
    ("43", "PWR_RTN", "power_in"),
    ("44", "-15VIN", "power_in"),
];

// Table 9 of each data sheet calls pin 5 NC but requires an external ground.
const ADUM: &[CernLead] = &[
    ("1", "VDD1", "power_in"),
    ("2", "GND1", "power_in"),
    ("3", "VREG1", "passive"),
    ("4", "REFOUT1", "output"),
    ("5", "NC", "passive"),
    ("6", "EAOUT2", "open_collector"),
    ("7", "EAOUT", "output"),
    ("8", "GND1", "power_in"),
    ("9", "GND2", "power_in"),
    ("10", "COMP", "output"),
    ("11", "-IN", "input"),
    ("12", "+IN", "input"),
    ("13", "REFOUT", "output"),
    ("14", "VREG2", "passive"),
    ("15", "GND2", "power_in"),
    ("16", "VDD2", "power_in"),
];

const A225: &[CernLead] = &[
    ("1", "IN", "input"),
    ("2", "CASE", "passive"),
    ("3", "NC", "passive"),
    ("4", "GND_IN", "power_in"),
    ("5", "GND_OUT", "power_in"),
    ("6", "NC", "passive"),
    ("7", "NC", "passive"),
    ("8", "OUT", "output"),
    ("9", "CASE", "passive"),
    ("10", "NC", "passive"),
    ("11", "+VS", "power_in"),
    ("12", "TIMING", "output"),
    ("13", "NC", "passive"),
    ("14", "COMP", "passive"),
];

const AD688: &[CernLead] = &[
    ("1", "+10V_FORCE", "output"),
    ("2", "+VS", "power_in"),
    ("3", "+10V_SENSE", "input"),
    ("4", "A3_IN", "input"),
    ("5", "GAIN_ADJ", "input"),
    ("6", "VHIGH", "output"),
    ("7", "NR", "passive"),
    ("8", "VLOW", "output"),
    ("9", "GND_SENSE", "input"),
    ("10", "NC", "no_connect"),
    ("11", "NC", "no_connect"),
    ("12", "BAL_ADJ", "input"),
    ("13", "A4_IN", "input"),
    ("14", "-10V_SENSE", "input"),
    ("15", "-10V_FORCE", "output"),
    ("16", "-VS", "power_in"),
];

// The SOIC-24 numbering in SBFS003 differs from the DIP version.
const ACF_A: &[CernLead] = &[
    ("12", "V-", "power_in"),
    ("13", "V+", "power_in"),
    ("14", "HOLD_A", "input"),
    ("15", "~{RESET_A}", "input"),
    ("16", "~{SELECT_A}", "input"),
    ("17", "SW_COM_A", "passive"),
    ("18", "SW_OUT_A", "tri_state"),
    ("19", "OUT_A", "output"),
    ("20", "GND_A", "power_in"),
    ("21", "COM_A", "input"),
    ("22", "CAP_A", "passive"),
    ("23", "IN_A", "input"),
    ("24", "SW_IN_A", "input"),
];

const ACF_B: &[CernLead] = &[
    ("1", "SW_IN_B", "input"),
    ("2", "IN_B", "input"),
    ("3", "CAP_B", "passive"),
    ("4", "COM_B", "input"),
    ("5", "GND_B", "power_in"),
    ("6", "OUT_B", "output"),
    ("7", "SW_OUT_B", "tri_state"),
    ("8", "SW_COM_B", "passive"),
    ("9", "~{SELECT_B}", "input"),
    ("10", "~{RESET_B}", "input"),
    ("11", "HOLD_B", "input"),
    ("12", "V-", "power_in"),
    ("13", "V+", "power_in"),
];

const IVC: &[CernLead] = &[
    ("1", "AGND", "power_in"),
    ("2", "IIN", "input"),
    ("3", "-IN", "input"),
    ("4", "C1", "passive"),
    ("5", "C2", "passive"),
    ("6", "C3", "passive"),
    ("7", "NC", "passive"),
    ("8", "NC", "passive"),
    ("9", "V-", "power_in"),
    ("10", "VO", "output"),
    ("11", "~{S1}", "input"),
    ("12", "~{S2}", "input"),
    ("13", "DGND", "power_in"),
    ("14", "V+", "power_in"),
];

// In the CERN hand-wired variant leads 2 through 6 are lifted off the PCB.
const FOLDED: &[CernLead] = &[
    ("1", "AGND", "power_in"),
    ("7", "NC", "passive"),
    ("8", "NC", "passive"),
    ("9", "V-", "power_in"),
    ("10", "VO", "output"),
    ("11", "~{S1}", "input"),
    ("12", "~{S2}", "input"),
    ("13", "DGND", "power_in"),
    ("14", "V+", "power_in"),
];

pub(super) const CHANNELS: &[(&str, &[&[CernLead]])] = &[
    ("AD202KY", &[AD202]),
    ("AD208", &[AD208]),
    ("AD210", &[AD210]),
    ("AD215", &[AD215]),
    ("ADUM3190", &[ADUM]),
    ("ADuM4190", &[ADUM]),
    ("A225", &[A225]),
    ("AD688", &[AD688]),
    ("ACF2101BU", &[ACF_A, ACF_B]),
    ("IVC102U", &[IVC]),
    ("IVC102U_a", &[FOLDED]),
];

pub(super) fn check(name: &str, body: &Drawing) {
    for pin in &body.pins {
        let shape = match (name, pin.number.as_str()) {
            ("AD208", "33") => "clock",
            ("ACF2101BU", "9" | "10" | "15" | "16") | ("IVC102U" | "IVC102U_a", "11" | "12") => {
                "inverted"
            }
            _ => "line",
        };
        assert_eq!(pin.shape, shape, "{name} pin {}", pin.number);
    }
    let mut labels = Vec::new();
    let mut gains = 0;
    let mut slashes = 0;
    let mut frames = 0;
    for graphic in &body.artwork.graphics {
        match &graphic.geometry {
            Geometry::Text { label } => labels.push(label.value.as_str()),
            Geometry::Polyline { points } => match points.as_slice() {
                [a, b, c, d, end]
                    if a == end && a[1] == b[1] && b[0] == c[0] && c[1] == d[1] && d[0] == a[0] =>
                {
                    frames += 1;
                }
                [a, b, c, end]
                    if a == end
                        && a[0] == c[0]
                        && b[0] > a[0]
                        && b[1] == i32::midpoint(a[1], c[1]) =>
                {
                    gains += 1;
                }
                [a, b] if a[0] < b[0] && a[1] < b[1] => slashes += 1,
                _ => {}
            },
            _ => {}
        }
    }
    assert_eq!(frames, 1, "{name}");
    match name {
        "A225" => assert!(labels.contains(&"TIMING OUT")),
        "IVC102U_a" => assert!(labels.contains(&"2–6 LIFTED")),
        "ADUM3190" | "ADuM4190" => {
            assert!(labels.contains(&"NC → GND1") && labels.contains(&"EAOUT2 (OD)"));
        }
        _ => {}
    }
    if body.style == 2 {
        match name {
            "IVC102U" | "IVC102U_a" | "ACF2101BU" => assert!(labels.contains(&"∫") && gains == 1),
            "A225" => assert!(labels.contains(&"Q/U") && gains == 1),
            "AD688" => assert!(labels.contains(&"±10 V") && gains == 2),
            _ => assert_eq!((gains, slashes), (2, 2), "{name} isolation"),
        }
    }
}
