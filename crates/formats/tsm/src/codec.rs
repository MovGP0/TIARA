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
}

pub(crate) fn parse(bytes: &[u8]) -> serde_json::Result<Record> {
    serde_json::from_slice(bytes)
}

pub(crate) fn encode(record: &Record, output: &mut dyn std::io::Write) -> serde_json::Result<()> {
    serde_json::to_writer_pretty(output, record)
}
