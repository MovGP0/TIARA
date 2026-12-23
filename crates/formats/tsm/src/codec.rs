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

pub(crate) fn parse(bytes: &[u8]) -> serde_json::Result<Record> {
    serde_json::from_slice(bytes)
}

pub(crate) fn encode(record: &Record, output: &mut dyn std::io::Write) -> serde_json::Result<()> {
    serde_json::to_writer_pretty(output, record)
}
