//! The TSM envelope. Leave the versioned circuit JSON untouched until mapping.
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub parameters: String,
    pub circuit: Option<Box<RawValue>>,
    #[serde(
        default,
        rename = "packageSelections",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub package_selections: Vec<PackageRecord>,
    #[serde(
        default,
        rename = "digitalModels",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub digital_models: Vec<DigitalRecord>,
}

/// Version 14 stores selection data separately from the opaque circuit.
/// The lookup result belongs to the current user's catalogue.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageRecord {
    /// Macro instance numbers followed by the part number, relative to this file.
    pub path: Vec<u32>,
    pub class: u16,
    pub component: String,
    pub footprint: String,
    pub unit: u32,
    /// Rows of (destination, source) pairs. A list retains duplicate keys
    /// until the mapper can report them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub permutations: Vec<Vec<(String, String)>>,
}

/// Version 15. Exact positions enable direct native pin contacts. Missing
/// positions keep rounded parts ineligible for timing.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DigitalRecord {
    pub path: Vec<u32>,
    pub class: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid: Option<[i32; 2]>,
    pub model: Model,
}

/// Levels use the four native codes for low, high, don't care and high impedance.
/// All times in this record are expressed in seconds.
#[derive(Debug, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "data",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Model {
    /// Version 56 distinguishes the TTL decade counter from other storage.
    Sn74190,
    /// Version 55 preserves a native bus output's all-members mode.
    BusOutput,
    /// Version 25 keeps the switch state and both output voltages.
    HighLowSwitch {
        high: bool,
        high_volts: f64,
        low_volts: f64,
    },
    /// Version 21 keeps a supply separate from a logic high.
    DigitalSupply {
        volts: f64,
    },
    /// One-terminal pulse, clock, high and indicator records require version 19.
    DigitalLow,
    FpgaPin {
        package: u32,
        group: u32,
        pin: u32,
    },
    DigitalHigh,
    LogicIndicator,
    /// Version 37 retains the separate 0661 display property.
    LogicIndicatorDisplay {
        option: bool,
        display: u8,
    },
    /// Version 24 preserves the option on the second indicator symbol.
    LogicIndicator2 {
        option: bool,
    },
    /// Version 18 adds transparent latches.
    Latch {
        number: String,
    },
    /// Version 17 adds negative-edge JK storage.
    JkFlipFlop {
        number: String,
        /// Version 36 preserves per-instance propagation times in seconds.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        delays: Option<[f64; 2]>,
    },
    /// Version 16 preserves the native sequential part independently of the package.
    DFlipFlop {
        number: String,
    },
    /// HC gates, LS04, LS08 and SN7421 require version 20.
    Gate {
        number: String,
    },
    Pulse {
        /// Version 22 preserves an explicit reference on a one-pin source.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reference: Option<String>,
        rows: Vec<(f64, u8)>,
        repeat_from: u32,
    },
    Clock {
        /// Version 22 preserves an explicit reference on a one-pin source.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reference: Option<String>,
        frequency_hz: f64,
        duty: f64,
        odd: u8,
        even: u8,
        start: f64,
        stop: f64,
        before: u8,
        after: u8,
    },
    Unavailable,
    Contact,
}

pub(crate) fn parse(bytes: &[u8]) -> serde_json::Result<Record> {
    serde_json::from_slice(bytes)
}

pub(crate) fn encode(record: &Record, output: &mut dyn std::io::Write) -> serde_json::Result<()> {
    serde_json::to_writer_pretty(output, record)
}
