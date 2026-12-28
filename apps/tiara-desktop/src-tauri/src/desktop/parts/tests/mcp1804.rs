//! Microchip MCP1804 five-lead fixed LDOs with active-low shutdown and TI TLV700 SC-70-5 fixed LDOs with enable.

use super::enabled_ldo::{Candidates, Case, Layout, SOT, SOT23, check_cases};

/// MCP1804 SOT-89-5 with hidden NC pin 4 kept as an unconnected default.
static MT_PINS: Layout = Layout {
    pins: &[
        ("1", "VOUT", "power_out", false),
        ("2", "GND", "power_in", false),
        ("3", "~{SHDN}", "input", false),
        ("4", "NC", "no_connect", true),
        ("5", "VIN", "power_in", false),
    ],
    ground: &["2"],
    input: "5",
    enable: "3",
    gnd: "2",
    output: "1",
    auxiliary: None,
};

/// MCP1804 SOT-23-5 with hidden NC pin 3 kept as an unconnected default.
static OT_PINS: Layout = Layout {
    pins: &[
        ("1", "VIN", "power_in", false),
        ("2", "GND", "power_in", false),
        ("3", "NC", "no_connect", true),
        ("4", "~{SHDN}", "input", false),
        ("5", "VOUT", "power_out", false),
    ],
    ground: &["2"],
    input: "1",
    enable: "4",
    gnd: "2",
    output: "5",
    auxiliary: None,
};

/// TLV700 SC-70-5 with hidden NC pin 4 kept unconnected although grounding it is permitted.
static TLV_PINS: Layout = Layout {
    pins: &[
        ("1", "IN", "power_in", false),
        ("2", "GND", "power_in", false),
        ("3", "EN", "input", false),
        ("4", "NC", "no_connect", true),
        ("5", "OUT", "power_out", false),
    ],
    ground: &["2"],
    input: "1",
    enable: "3",
    gnd: "2",
    output: "5",
    auxiliary: None,
};

pub(super) const MCP_URL: &str = "https://ww1.microchip.com/downloads/en/DeviceDoc/20002200D.pdf";
const TLV_URL: &str = "https://www.ti.com/lit/ds/symlink/tlv700.pdf";
const KEYS_100: &str = "100mA linear regulator ldo fixed positive shutdown";
const KEYS_150: &str = "150mA linear regulator ldo fixed positive shutdown";
const TLV_KEYS: &str = "200mA LDO Regulator Fixed Positive Enable";

// SOT-89-5 only, three-lead SOT-89 and other five-lead outlines are refused
const SOT89: Candidates = &[
    (SOT, "SOT-89-5", true),
    (SOT, "SOT-89-5_Handsoldering", true),
    (SOT, "SOT-89-3_Handsoldering", false),
    (SOT, "SOT-89-3", false),
    (SOT, "SOT-23-5", false),
    (SOT, "SOT-223-3_TabPin2", false),
    (SOT, "SOT-353_SC-70-5", false),
];
// exact SC-70-5 only, wrong lead counts and wrong pitches are refused
const SC70: Candidates = &[
    (SOT, "SOT-353_SC-70-5", true),
    (SOT, "SOT-363_SC-70-6", false),
    (SOT, "SOT-323_SC-70", false),
    (SOT, "SOT-553", false),
    (SOT, "SOT-23-5", false),
    (SOT, "TSOT-23-5", false),
    (SOT, "SOT-89-3", false),
];

/// One MCP1804 five-lead package variant.
struct Package {
    suffix: &'static str,
    name: &'static str,
    footprint: &'static str,
    filter: &'static str,
    candidates: Candidates,
    layout: &'static Layout,
}

static MT: Package = Package {
    suffix: "MT",
    name: "SOT-89-5",
    footprint: "Package_TO_SOT_SMD:SOT-89-5",
    filter: "SOT?89?5*",
    candidates: SOT89,
    layout: &MT_PINS,
};

static OT: Package = Package {
    suffix: "OT",
    name: "SOT-23-5",
    footprint: "Package_TO_SOT_SMD:SOT-23-5",
    filter: "SOT?23?5*",
    candidates: SOT23,
    layout: &OT_PINS,
};

// Order code, volts and guaranteed mA at VIN = VR + 3 V, across all four packages.
pub(super) const RATINGS: [(&str, &str, u32); 7] = [
    ("18", "1.8", 100_u32),
    ("25", "2.5", 100),
    ("30", "3.0", 150),
    ("33", "3.3", 150),
    ("50", "5.0", 150),
    ("A0", "10.0", 150),
    ("C0", "12.0", 150),
];
// (alias code, volts)
const TLV700: [(&str, &str); 7] = [
    ("12", "1.2"),
    ("15", "1.5"),
    ("18", "1.8"),
    ("25", "2.5"),
    ("28", "2.8"),
    ("30", "3.0"),
    ("33", "3.3"),
];

fn mcp(package: &Package, code: &str, volts: &str, current: u32) -> Case {
    let keywords = if current == 100 { KEYS_100 } else { KEYS_150 };
    let suffix = package.suffix;
    let name = package.name;
    Case {
        name: format!("MCP1804x-{code}02x{suffix}"),
        sheet: MCP_URL,
        footprint: package.footprint,
        description: format!(
            "{current}mA, 28V LDO Regulator With Active-Low Shutdown, {volts}V Fixed Output, {name}"
        ),
        keywords,
        filter: package.filter,
        candidates: package.candidates,
        layout: package.layout,
    }
}

fn tlv(code: &str, volts: &str) -> Case {
    Case {
        name: format!("TLV700{code}_SOT353"),
        sheet: TLV_URL,
        footprint: "Package_TO_SOT_SMD:SOT-353_SC-70-5",
        description: format!(
            "200mA Low Dropout Voltage Regulator, Fixed Output {volts}V, SC-70-5/SOT-353"
        ),
        keywords: TLV_KEYS,
        filter: "SOT-353_SC-70-5",
        candidates: SC70,
        layout: &TLV_PINS,
    }
}

fn cases() -> Vec<Case> {
    let mut out = Vec::with_capacity(21);
    for package in [&MT, &OT] {
        out.extend(
            RATINGS
                .iter()
                .map(|&(code, volts, current)| mcp(package, code, volts, current)),
        );
    }
    out.extend(TLV700.iter().map(|&(code, volts)| tlv(code, volts)));
    out
}

#[test]
fn five_lead_mcp1804_and_tlv700_keep_ratings_and_packages() -> Result<(), String> {
    check_cases(&cases(), 21)
}
