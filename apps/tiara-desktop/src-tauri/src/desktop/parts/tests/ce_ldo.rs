//! Microchip MIC5365 and MIC5366 and `MicrOne` ME6211 fixed LDOs with enable.

use super::enabled_ldo::{Candidates, Case, Layout, SOT, SOT23, check_cases};

/// MIC5365 and MIC5366 SC-70-5 with hidden NC pin 4.
static MIC_PINS: Layout = Layout {
    pins: &[
        ("1", "VIN", "power_in", false),
        ("2", "GND", "power_in", false),
        ("3", "EN", "input", false),
        ("4", "NC", "no_connect", true),
        ("5", "VOUT", "power_out", false),
    ],
    ground: &["2"],
    input: "1",
    enable: "3",
    gnd: "2",
    output: "5",
    auxiliary: None,
};

/// ME6211 SOT-23-5 with hidden NC pin 4.
static ME_PINS: Layout = Layout {
    pins: &[
        ("1", "V_{IN}", "power_in", false),
        ("2", "V_{SS}", "power_in", false),
        ("3", "CE", "input", false),
        ("4", "NC", "no_connect", true),
        ("5", "V_{OUT}", "power_out", false),
    ],
    ground: &["2"],
    input: "1",
    enable: "3",
    gnd: "2",
    output: "5",
    auxiliary: None,
};

const MIC_URL: &str = "https://ww1.microchip.com/downloads/aemDocuments/documents/APID/ProductDocuments/DataSheets/MIC5365-6-High-Performance-Single-150mA-LDO-DS20006605A.pdf";
const ME_URL: &str = "https://pdf.voron.ua/files/pdf/MicrOne/ME6211C33M5G.pdf";
const MIC_KEYS: &str = "Microchip Micrel LDO regulator fixed positive enable";
const MIC6_KEYS: &str = "Microchip Micrel LDO regulator fixed positive enable auto-discharge";
const ME_KEYS: &str = "MicrOne LDO regulator fixed positive enable";

// SC-70-5 only, wrong lead counts and wrong pitches are refused
const SC70: Candidates = &[
    (SOT, "SOT-353_SC-70-5", true),
    (SOT, "SOT-363_SC-70-6", false),
    (SOT, "SOT-323_SC-70", false),
    (SOT, "SOT-553", false),
    (SOT, "SOT-23-5", false),
    (SOT, "TSOT-23-5", false),
];
// (alias code, volts)
const MIC5365: [(&str, &str); 14] = [
    ("1.0", "1"),
    ("1.2", "1.2"),
    ("1.3", "1.3"),
    ("1.5", "1.5"),
    ("1.8", "1.8"),
    ("2.0", "2"),
    ("2.5", "2.5"),
    ("2.6", "2.6"),
    ("2.7", "2.7"),
    ("2.8", "2.8"),
    ("2.85", "2.85"),
    ("2.9", "2.9"),
    ("3.0", "3"),
    ("3.3", "3.3"),
];
// (alias code, volts, documented mA at Vin of Vout plus 1V)
const ME6211: [(&str, &str, Option<u16>); 12] = [
    ("10", "1", None),
    ("12", "1.2", Some(300)),
    ("15", "1.5", None),
    ("18", "1.8", Some(300)),
    ("21", "2.1", None),
    ("25", "2.5", Some(400)),
    ("27", "2.7", None),
    ("28", "2.8", Some(450)),
    ("29", "2.9", None),
    ("30", "3", Some(500)),
    ("33", "3.3", Some(500)),
    ("50", "5", Some(500)),
];

fn mic(part: &str, code: &str, volts: &str, discharge: bool) -> Case {
    let extra = if discharge { ", auto-discharge" } else { "" };
    Case {
        name: format!("{part}-{code}YC5"),
        sheet: MIC_URL,
        footprint: "Package_TO_SOT_SMD:SOT-353_SC-70-5",
        description: format!(
            "150mA LDO, {volts}V fixed output, 2.5V to 5.5V input, active-high enable{extra}, SC-70-5"
        ),
        keywords: if discharge { MIC6_KEYS } else { MIC_KEYS },
        filter: "SOT-353_SC-70-5",
        candidates: SC70,
        layout: &MIC_PINS,
    }
}

fn me(code: &str, volts: &str, current: Option<u16>) -> Case {
    let rating = current.map_or_else(String::new, |ma| format!("{ma}mA "));
    Case {
        name: format!("ME6211C{code}M5"),
        sheet: ME_URL,
        footprint: "Package_TO_SOT_SMD:SOT-23-5",
        description: format!("{rating}LDO, {volts}V fixed output, active-high enable, SOT-23-5"),
        keywords: ME_KEYS,
        filter: "SOT?23?5*",
        candidates: SOT23,
        layout: &ME_PINS,
    }
}

fn cases() -> Vec<Case> {
    let mut out: Vec<Case> = MIC5365
        .iter()
        .map(|&(code, volts)| mic("MIC5365", code, volts, false))
        .collect();
    out.push(mic("MIC5366", "3.3", "3.3", true));
    out.extend(
        ME6211
            .iter()
            .map(|&(code, volts, current)| me(code, volts, current)),
    );
    out
}

#[test]
fn microchip_and_microne_enable_ldos_keep_volts_ratings_and_package_filters() -> Result<(), String>
{
    check_cases(&cases(), 27)
}
