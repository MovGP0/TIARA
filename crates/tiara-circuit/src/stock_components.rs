//! Stock component identity shared by the registry, DDB lookup, and TSC reader.
//!
//! The registry code names the DDB device. Basic native tags add 0x201.
//! These identities were checked against registry classes, DDB labels, and
//! native example records; they are not inferred from numeric proximity.

struct StockComponent {
    code: u16,
    kind: &'static str,
    aliases: &'static [&'static str],
}

pub(crate) const JUMPER: u16 = 3;
pub(crate) const JUMPER_TAG: u16 = 0x201 + JUMPER;
pub(crate) const MACRO_PIN: u16 = 58;
pub(crate) const MACRO_PIN_TAG: u16 = 0x201 + MACRO_PIN;
pub(crate) const FLAGGED_MACRO_PIN_TAG: u16 = 0x0297;
pub(crate) const VOLTAGE_PIN: u16 = 4;
pub(crate) const VOLTMETER: u16 = 5;
pub(crate) const VOLTMETER_TAG: u16 = 0x201 + VOLTMETER;
pub(crate) const AMMETER: u16 = 6;
pub(crate) const POWER_METER: u16 = 7;
pub(crate) const OHMMETER: u16 = 8;
pub(crate) const VOLTAGE_TAP: u16 = 33;
pub(crate) const CURRENT_ARROW: u16 = 34;
pub const VOLTAGE_TAP_TAG: u16 = 0x201 + VOLTAGE_TAP;
pub const CURRENT_ARROW_TAG: u16 = 0x201 + CURRENT_ARROW;
const CHARGED_CAPACITOR: u16 = 37;
const ENERGY_STORING_INDUCTOR: u16 = 38;
const TEST_POINT: u16 = 39;
pub const TEST_POINT_TAG: u16 = 0x201 + TEST_POINT;
pub(crate) const CHARGED_CAPACITOR_TAG: u16 = 0x201 + CHARGED_CAPACITOR;
pub(crate) const ENERGY_STORING_INDUCTOR_TAG: u16 = 0x201 + ENERGY_STORING_INDUCTOR;
const OP_AMP: u16 = 85;
pub const OP_AMP_TAG: u16 = 0x201 + OP_AMP;
const INITIAL_CONDITION_1: u16 = 81;
pub(crate) const INITIAL_CONDITION_1_TAG: u16 = 0x201 + INITIAL_CONDITION_1;
const NODESET_1: u16 = 83;
pub(crate) const NODESET_1_TAG: u16 = 0x201 + NODESET_1;
pub(crate) const SPEAKER: u16 = 60;
pub(crate) const IMPEDANCE_METER: u16 = 98;

const STOCK: [StockComponent; 26] = [
    StockComponent {
        code: 2,
        kind: "GND",
        aliases: &["Ground"],
    },
    StockComponent {
        code: JUMPER,
        kind: "Terminal",
        aliases: &["Jumper"],
    },
    StockComponent {
        code: MACRO_PIN,
        kind: "MacroPin",
        aliases: &["Macro Pin"],
    },
    StockComponent {
        code: VOLTAGE_PIN,
        kind: "Output",
        aliases: &["Voltage pin"],
    },
    StockComponent {
        code: VOLTMETER,
        kind: "Voltmeter",
        aliases: &["Voltage meter"],
    },
    StockComponent {
        code: AMMETER,
        kind: "Ammeter",
        aliases: &["Ampere meter"],
    },
    StockComponent {
        code: POWER_METER,
        kind: "PowerMeter",
        aliases: &["Power meter"],
    },
    StockComponent {
        code: OHMMETER,
        kind: "ImpedanceMeter",
        aliases: &["Ohmmeter"],
    },
    StockComponent {
        code: 9,
        kind: "R",
        aliases: &["Resistor"],
    },
    StockComponent {
        code: 10,
        kind: "C",
        aliases: &["Capacitor"],
    },
    StockComponent {
        code: 11,
        kind: "L",
        aliases: &["Inductor"],
    },
    StockComponent {
        code: 12,
        kind: "CoupledInductors",
        aliases: &["Coupled inductor"],
    },
    StockComponent {
        code: 13,
        kind: "IS",
        aliases: &["I", "Current source"],
    },
    StockComponent {
        code: 14,
        kind: "VS",
        aliases: &["V", "Voltage source"],
    },
    StockComponent {
        code: 15,
        kind: "IG",
        aliases: &["Current generator"],
    },
    StockComponent {
        code: 16,
        kind: "VG",
        aliases: &["Voltage generator"],
    },
    StockComponent {
        code: VOLTAGE_TAP,
        kind: "VoltageTap",
        aliases: &["Open circuit"],
    },
    StockComponent {
        code: CURRENT_ARROW,
        kind: "CurrentArrow",
        aliases: &["Current arrow"],
    },
    StockComponent {
        code: CHARGED_CAPACITOR,
        kind: "ChargedCapacitor",
        aliases: &["Charged capacitor"],
    },
    StockComponent {
        code: ENERGY_STORING_INDUCTOR,
        kind: "EnergyStoringInductor",
        aliases: &["Energy storing inductor"],
    },
    StockComponent {
        code: TEST_POINT,
        kind: "TestPoint",
        aliases: &["Real time measurement point"],
    },
    StockComponent {
        code: SPEAKER,
        kind: "Speaker",
        aliases: &["Loud-speaker"],
    },
    StockComponent {
        code: OP_AMP,
        kind: "OpAmp",
        aliases: &[],
    },
    StockComponent {
        code: INITIAL_CONDITION_1,
        kind: "InitialCondition1",
        aliases: &["Initial condition1", "Initial condition 1"],
    },
    StockComponent {
        code: NODESET_1,
        kind: "Nodeset1",
        aliases: &["Nodeset 1"],
    },
    StockComponent {
        code: IMPEDANCE_METER,
        kind: "ImpedanceMeter",
        aliases: &["Impedance meter"],
    },
];

/// Registered stock identity for a known type or its palette caption.
#[must_use]
pub fn code_for_name(name: &str) -> Option<u16> {
    STOCK.iter().find_map(|entry| {
        (entry.kind.eq_ignore_ascii_case(name)
            || entry
                .aliases
                .iter()
                .any(|alias| alias.eq_ignore_ascii_case(name)))
        .then_some(entry.code)
    })
}

/// Native DC and AC meters share a display name. Bare drafts use
/// the explicit `Ohmmeter` spelling for DC and `ImpedanceMeter` for AC.
pub(crate) fn code_for_draft(name: &str) -> Option<u16> {
    if name.eq_ignore_ascii_case("ImpedanceMeter") || name == "LcrMeter" {
        Some(IMPEDANCE_METER)
    } else {
        code_for_name(name)
    }
}

/// Logical kind for a verified basic native record class.
#[must_use]
pub fn kind_for_native_tag(tag: u16) -> Option<&'static str> {
    let code = tag.checked_sub(0x201)?;
    STOCK
        .iter()
        .find(|entry| entry.code == code)
        .map(|entry| entry.kind)
}

pub(crate) fn code_for_native_tag(tag: u16) -> Option<u16> {
    kind_for_native_tag(tag)?;
    tag.checked_sub(0x201)
}
