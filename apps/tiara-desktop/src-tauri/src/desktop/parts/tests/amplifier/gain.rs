//! Package assignments from the manufacturers' pin tables. For a common CERN
//! layout the electrical requirements of the exposed pad can vary by order.
use super::CernLead;
use tiara_parts::drawing::{Drawing, Geometry};

const DISABLE: &str = "Operational Amplifier x2 Type1 + Disable";
const EXPOSED: &str = "Operational Amplifier x2 Type1 EP";

// AD8028 Table 8. The disable/selection input belongs to one channel only.
const AD8028: &[&[CernLead]] = &[
    &[
        ("1", "OUT", "output"),
        ("2", "IN-", "input"),
        ("3", "IN+", "input"),
        ("4", "V-", "power_in"),
        ("5", "~{DIS}/SEL", "input"),
        ("10", "V+", "power_in"),
    ],
    &[
        ("9", "OUT", "output"),
        ("8", "IN-", "input"),
        ("7", "IN+", "input"),
        ("4", "V-", "power_in"),
        ("6", "~{DIS}/SEL", "input"),
        ("10", "V+", "power_in"),
    ],
];

// LM7372 DDA has an internal V- tie. Both OPA2211 packages require an external one.
const fn dual_ep(role: &'static str) -> [[CernLead; 6]; 2] {
    [
        [
            ("1", "OUT", "output"),
            ("2", "IN-", "input"),
            ("3", "IN+", "input"),
            ("4", "V-", "power_in"),
            ("8", "V+", "power_in"),
            ("9", "EP", role),
        ],
        [
            ("7", "OUT", "output"),
            ("6", "IN-", "input"),
            ("5", "IN+", "input"),
            ("4", "V-", "power_in"),
            ("8", "V+", "power_in"),
            ("9", "EP", role),
        ],
    ]
}
const PASSIVE: [[CernLead; 6]; 2] = dual_ep("passive");
const SUPPLY: [[CernLead; 6]; 2] = dual_ep("power_in");

const LT1497CS: &[&[CernLead]] = &[
    &[
        ("3", "OUT_A", "output"),
        ("4", "-IN_A", "input"),
        ("5", "+IN_A", "input"),
    ],
    &[
        ("11", "+IN_B", "input"),
        ("12", "-IN_B", "input"),
        ("13", "OUT_B", "output"),
    ],
    &[
        ("1", "V-", "power_in"),
        ("2", "NC", "no_connect"),
        ("6", "V-", "power_in"),
        ("7", "NC", "no_connect"),
        ("8", "V-", "power_in"),
        ("9", "V-", "power_in"),
        ("10", "NC", "no_connect"),
        ("14", "V+", "power_in"),
        ("15", "NC", "no_connect"),
        ("16", "V-", "power_in"),
    ],
];

const LT1970A: &[&[CernLead]] = &[&[
    ("1", "VEE", "power_in"),
    ("2", "V-", "power_in"),
    ("3", "OUT", "output"),
    ("4", "SENSE+", "input"),
    ("5", "FILTER", "passive"),
    ("6", "SENSE-", "input"),
    ("7", "VCC", "power_in"),
    ("8", "-IN", "input"),
    ("9", "+IN", "input"),
    ("10", "VEE", "power_in"),
    ("11", "VEE", "power_in"),
    ("12", "VCSNK", "input"),
    ("13", "VCSRC", "input"),
    ("14", "COMMON", "power_in"),
    ("15", "ENABLE", "input"),
    ("16", "~{ISRC}", "open_collector"),
    ("17", "~{ISNK}", "open_collector"),
    ("18", "~{TSD}", "open_collector"),
    ("19", "V+", "power_in"),
    ("20", "VEE", "power_in"),
    ("21", "EP_VEE", "power_in"),
]];

const PA05: &[&[CernLead]] = &[&[
    ("1", "-IN", "input"),
    ("2", "+IN", "input"),
    ("3", "RC", "passive"),
    ("4", "CC", "passive"),
    ("5", "-VB", "power_in"),
    ("6", "-VS", "power_in"),
    ("7", "OUT", "output"),
    ("8", "+VS", "power_in"),
    ("9", "+VB", "power_in"),
    ("10", "-CL", "input"),
    ("11", "+CL", "input"),
    ("12", "~{SD}", "input"),
    ("CASE", "CASE", "passive"),
]];

// PA15 has two real NC pins, unlike the unpopulated positions on PA94.
const PA15: &[&[CernLead]] = &[&[
    ("1", "-IN", "input"),
    ("2", "+IN", "input"),
    ("3", "NC", "no_connect"),
    ("4", "NC", "no_connect"),
    ("5", "-VS", "power_in"),
    ("6", "+VS", "power_in"),
    ("7", "CL", "passive"),
    ("8", "RC", "passive"),
    ("9", "CC", "passive"),
    ("10", "OUT", "output"),
]];

const PA75: &[&[CernLead]] = &[
    &[
        ("1", "OUT_A", "output"),
        ("2", "-IN_A", "input"),
        ("3", "+IN_A", "input"),
        ("4", "-VS", "power_in"),
        ("6", "+VS", "power_in"),
    ],
    &[("5", "+IN_B", "input"), ("7", "OUT_B", "output")],
];

const PA93: &[&[CernLead]] = &[&[
    ("1", "-IN", "input"),
    ("2", "+IN", "input"),
    ("3", "IQ", "passive"),
    ("4", "CC1", "passive"),
    ("5", "CC2", "passive"),
    ("6", "OUT", "output"),
    ("7", "-VS", "power_in"),
    ("8", "-VS", "power_in"),
    ("9", "CL", "passive"),
    ("10", "CL", "passive"),
    ("11", "+VS", "power_in"),
    ("12", "+VS", "power_in"),
]];

const PA94: &[&[CernLead]] = &[&[
    ("1", "-IN", "input"),
    ("2", "+IN", "input"),
    ("4", "CC1", "passive"),
    ("6", "CC2", "passive"),
    ("7", "OUT", "output"),
    ("8", "CL", "passive"),
    ("10", "-VS", "power_in"),
    ("12", "+VS", "power_in"),
]];

// SBOS999A Table 6-1 includes NC 8 and exposed pad 17.
const INA851RGT: &[&[CernLead]] = &[&[
    ("1", "IN-", "input"),
    ("2", "RG", "passive"),
    ("3", "RG", "passive"),
    ("4", "IN+", "input"),
    ("5", "VCLAMP-", "input"),
    ("6", "FDA_IN+", "input"),
    ("7", "VS-", "power_in"),
    ("8", "NC", "no_connect"),
    ("9", "G02-", "input"),
    ("10", "OUT-", "output"),
    ("11", "OUT+", "output"),
    ("12", "G02+", "input"),
    ("13", "VOCM", "input"),
    ("14", "VS+", "power_in"),
    ("15", "FDA_IN-", "input"),
    ("16", "VCLAMP+", "input"),
    ("17", "EP", "passive"),
]];

const LMP8645: &[&[CernLead]] = &[&[
    ("1", "VOUT", "output"),
    ("2", "V-", "power_in"),
    ("3", "+IN", "input"),
    ("4", "-IN", "input"),
    ("5", "RG", "bidirectional"),
    ("6", "V+", "power_in"),
]];

const LTC6373: &[&[CernLead]] = &[&[
    ("1", "-IN", "input"),
    ("2", "A0", "input"),
    ("3", "A1", "input"),
    ("4", "V+", "power_in"),
    ("5", "V+OUT", "power_in"),
    ("6", "+OUT", "output"),
    ("7", "-OUT", "output"),
    ("8", "VOCM", "input"),
    ("9", "CAP", "passive"),
    ("10", "DGND", "input"),
    ("11", "A2", "input"),
    ("12", "+IN", "input"),
    ("13", "V-", "power_in"),
]];

const MAX4172: &[&[CernLead]] = &[&[
    ("1", "RS+", "input"),
    ("2", "RS-", "input"),
    ("3", "NC", "passive"),
    ("4", "NC", "passive"),
    ("5", "GND", "power_in"),
    ("6", "OUT", "output"),
    ("7", "~{PG}", "open_collector"),
    ("8", "V+", "power_in"),
]];

const PGA103: &[&[CernLead]] = &[&[
    ("1", "A0", "input"),
    ("2", "A1", "input"),
    ("3", "GND", "input"),
    ("4", "VIN", "input"),
    ("5", "NC", "no_connect"),
    ("6", "V-", "power_in"),
    ("7", "VO", "output"),
    ("8", "V+", "power_in"),
]];

const PGA112: &[&[CernLead]] = &[&[
    ("1", "AVDD", "power_in"),
    ("2", "CH1", "input"),
    ("3", "VCAL/CH0", "input"),
    ("4", "VREF", "input"),
    ("5", "VOUT", "output"),
    ("6", "GND", "power_in"),
    ("7", "SCLK", "input"),
    ("8", "DIO", "bidirectional"),
    ("9", "~{CS}", "input"),
    ("10", "DVDD", "power_in"),
]];

const PGA204: &[&[CernLead]] = &[&[
    ("1", "VO1", "output"),
    ("2", "NC", "no_connect"),
    ("3", "NC", "no_connect"),
    ("4", "VIN-", "input"),
    ("5", "VIN+", "input"),
    ("6", "VOS_ADJ", "passive"),
    ("7", "VOS_ADJ", "passive"),
    ("8", "V-", "power_in"),
    ("9", "VO2", "output"),
    ("10", "REF", "input"),
    ("11", "VO", "output"),
    ("12", "FB", "input"),
    ("13", "V+", "power_in"),
    ("14", "DGND", "power_in"),
    ("15", "A0", "input"),
    ("16", "A1", "input"),
]];

// SBOS487B Table on p. 3 and the GPIO register map in Figure 54.
const PGA280: &[&[CernLead]] = &[&[
    ("1", "VON", "output"),
    ("2", "VOP", "output"),
    ("3", "VOCM", "input"),
    ("4", "VSOP", "power_in"),
    ("5", "VSON", "power_in"),
    ("6", "VSP", "power_in"),
    ("7", "INP2", "input"),
    ("8", "INN2", "input"),
    ("9", "INP1", "input"),
    ("10", "INN1", "input"),
    ("11", "VSN", "power_in"),
    ("12", "DGND", "power_in"),
    ("13", "DVDD", "power_in"),
    ("14", "SDO", "tri_state"),
    ("15", "SDI", "input"),
    ("16", "SCLK", "input"),
    ("17", "~{CS}", "input"),
    ("18", "GPIO6", "bidirectional"),
    ("19", "GPIO5", "bidirectional"),
    ("20", "GPIO4", "bidirectional"),
    ("21", "GPIO3", "bidirectional"),
    ("22", "GPIO2", "bidirectional"),
    ("23", "GPIO1", "bidirectional"),
    ("24", "GPIO0", "bidirectional"),
]];

const PGA281: &[&[CernLead]] = &[&[
    ("1", "DVDD", "power_in"),
    ("2", "EF", "output"),
    ("3", "G4", "input"),
    ("4", "G3", "input"),
    ("5", "G2", "input"),
    ("6", "G1", "input"),
    ("7", "G0", "input"),
    ("8", "VON", "output"),
    ("9", "VOP", "output"),
    ("10", "VOCM", "input"),
    ("11", "VSOP", "power_in"),
    ("12", "VSON", "power_in"),
    ("13", "VSP", "power_in"),
    ("14", "INP", "input"),
    ("15", "INN", "input"),
    ("16", "VSN", "power_in"),
]];

pub(super) const CHANNELS: &[(&str, &[&[CernLead]])] = &[
    (DISABLE, AD8028),
    (EXPOSED, &[&PASSIVE[0], &PASSIVE[1]]),
    ("LM7372MR", &[&PASSIVE[0], &PASSIVE[1]]),
    ("OPA2211A", &[&SUPPLY[0], &SUPPLY[1]]),
    ("LT1497CS", LT1497CS),
    ("LT1970A", LT1970A),
    ("PA05", PA05),
    ("PA15", PA15),
    ("PA75", PA75),
    ("PA93", PA93),
    ("PA94", PA94),
    ("INA851RGT", INA851RGT),
    ("LMP8645", LMP8645),
    ("LTC6373", LTC6373),
    ("MAX4172", MAX4172),
    ("PGA103", PGA103),
    ("PGA112", PGA112),
    ("PGA204", PGA204),
    ("PGA280", PGA280),
    ("PGA281", PGA281),
];

pub(super) fn single_layout(model: &str) -> bool {
    super::has_layout(CHANNELS, model)
        && !matches!(
            model,
            DISABLE | EXPOSED | "LM7372MR" | "OPA2211A" | "PA15" | "PA75" | "PA93" | "PA94"
        )
}

fn check_gpio(body: &Drawing) -> Result<(), String> {
    for i in 0..=6 {
        let number = (24 - i).to_string();
        let pin = body.terminal(&number).ok_or("missing PGA280 GPIO")?;
        let mut expected = vec![(format!("~{{ECS{i}}}"), "output", "inverted")];
        match i {
            0..=2 => expected.push((format!("MUX{i}"), "output", "line")),
            3 => expected.push(("EF".into(), "output", "line")),
            4 => expected.push(("BUFT".into(), "input", "clock")),
            5 => expected.extend([
                ("BUFA".into(), "output", "line"),
                ("~{BUFA}".into(), "output", "inverted"),
            ]),
            _ => expected.extend([
                ("SYNC".into(), "input", "line"),
                ("OSC".into(), "output", "line"),
            ]),
        }
        assert_eq!(pin.functions.len(), expected.len() + 1);
        for (label, role, shape) in expected {
            assert!(
                pin.functions
                    .iter()
                    .any(|f| f.name == label && f.electrical == role && f.shape == shape),
                "{number} {label}"
            );
        }
    }
    Ok(())
}

pub(super) fn check(name: &str, unit: usize, body: &Drawing) -> Result<(), String> {
    let mirrored = name.ends_with(" [alt]");
    let model = name.trim_end_matches(" [alt]");
    if model == "PGA280" {
        check_gpio(body)?;
    }
    for pin in &body.pins {
        let shape = match pin.name.as_str() {
            "SCLK" => "clock",
            "~{CS}" | "~{SD}" | "~{PG}" | "~{ISRC}" | "~{ISNK}" | "~{TSD}" => "inverted",
            _ => "line",
        };
        assert_eq!(pin.shape, shape, "{name} pin {}", pin.number);
    }
    let pair = match (model, unit) {
        (DISABLE | EXPOSED | "LM7372MR" | "OPA2211A" | "PA75", 1) => Some(("2", "3")),
        (DISABLE, 2) => Some(("8", "7")),
        (EXPOSED | "LM7372MR" | "OPA2211A", 2) => Some(("6", "5")),
        ("PA05" | "PA15" | "PA93" | "PA94", _) => Some(("1", "2")),
        ("LT1497CS", 1) => Some(("4", "5")),
        ("LT1497CS", 2) => Some(("12", "11")),
        ("LT1970A", _) => Some(("8", "9")),
        _ => None,
    };
    if let Some((minus, plus)) = pair {
        let y = |pad| body.terminal(pad).map(|p| p.position_nm[1]).ok_or(name);
        assert_ne!(y(minus)?, y(plus)?);
        assert_eq!(y(minus)? < y(plus)?, mirrored, "{name} unit {unit}");
    }
    if body.style == 2 && !(model == "LT1497CS" && unit == 3) {
        let factor = match (model, unit) {
            ("PA75", 2) => "1",
            ("MAX4172", _) => "U/I",
            (
                "INA851RGT" | "LMP8645" | "LTC6373" | "PGA103" | "PGA112" | "PGA204" | "PGA280"
                | "PGA281",
                _,
            ) => "m",
            _ => "∞",
        };
        assert!(
            body.artwork
                .graphics
                .iter()
                .any(|g| matches!(&g.geometry,Geometry::Text{label} if label.value==factor)),
            "{name} unit {unit} gain"
        );
    }
    Ok(())
}
