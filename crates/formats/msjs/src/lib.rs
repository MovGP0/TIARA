//! `Multisim Live design` import boundary (TIARA-8a4.36.33).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "msjs",
    name: "Multisim Live design",
    extensions: &["msjs"],
};

use serde::Deserialize;
use serde_json::value::RawValue;
use std::collections::BTreeMap;
use std::io::{self, Write};
use tiara_format_ports::{Export, Import};

mod records;
pub use records::{Circuit, Component, Connector, Endpoint, Matrix, Net, Parameter, Pin};

const MAGIC: &[u8] = b"msjs-2.0";

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[derive(Deserialize)]
struct Envelope<'a> {
    #[serde(borrow)]
    blueprints: &'a RawValue,
    #[serde(borrow)]
    sheettemplates: Vec<&'a RawValue>,
}

/// Complete session. Keep unknown fields, number spellings, embedded SVG and
/// model definitions byte-for-byte, even when changing reference numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    json: String,
    pub trailer: Vec<u8>,
}

impl Session {
    /// # Errors
    /// Requires a JSON session with blueprints and at least one sheet.
    pub fn from_json(json: &str) -> io::Result<Self> {
        let envelope: Envelope<'_> = serde_json::from_str(json)?;
        if !envelope.blueprints.get().starts_with('{')
            || envelope.sheettemplates.is_empty()
            || envelope
                .sheettemplates
                .iter()
                .any(|t| !t.get().starts_with('{'))
        {
            return Err(invalid(
                "Expected Multisim Live blueprints and sheet templates",
            ));
        }
        Ok(Self {
            json: json.to_owned(),
            trailer: vec![],
        })
    }

    #[must_use]
    pub fn json(&self) -> &str {
        &self.json
    }

    /// # Errors
    /// Rejects ambiguous sheet instances and unresolved symbols or endpoints.
    pub fn circuit(&self) -> io::Result<Circuit> {
        records::project(&self.json).map(|(model, _)| model)
    }

    /// Apply label edits by component GUID. Only the numeric suffix of a
    /// reference can change. Preserve numeric vs string field representation.
    ///
    /// # Errors
    /// Unknown GUIDs, prefix changes and nonnumeric replacements are refused.
    pub fn renumber(&self, labels: &BTreeMap<String, String>) -> io::Result<Self> {
        let (model, refs) = records::project(&self.json)?;
        let mut edits = vec![];
        let mut remaining = labels.len();
        for (part, reference) in model.components.iter().zip(refs) {
            let Some(label) = labels.get(&part.guid) else {
                continue;
            };
            remaining -= 1;
            if label == &part.reference {
                continue;
            }
            let number = label
                .strip_prefix(&reference.prefix)
                .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                .ok_or_else(|| invalid("Invalid Multisim Live reference edit"))?;
            let old = reference.number.get();
            let value = if old.starts_with('"') {
                serde_json::to_string(number)?
            } else {
                let v = number
                    .parse::<u64>()
                    .map_err(|_| invalid("Reference number overflow"))?;
                if v.to_string() != number {
                    return Err(invalid("Leading zeros in numeric reference"));
                }
                number.to_owned()
            };
            // RawValue borrows its lexical JSON span from this session.
            let start = old.as_ptr() as usize - self.json.as_ptr() as usize;
            edits.push((start, start + old.len(), value));
        }
        if remaining != 0 {
            return Err(invalid("Unknown Multisim Live component GUID"));
        }
        edits.sort_unstable_by_key(|e| e.0);
        let mut out = self.clone();
        for (start, end, value) in edits.into_iter().rev() {
            out.json.replace_range(start..end, &value);
        }
        out.circuit()?;
        Ok(out)
    }
}

pub struct Msjs;
impl Import<Session> for Msjs {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<Session> {
        let data = bytes
            .strip_prefix(MAGIC)
            .ok_or_else(|| invalid("Expected msjs-2.0"))?;
        let (length, data) = data
            .split_first_chunk::<4>()
            .ok_or_else(|| invalid("Missing MSJS length"))?;
        let (json, trailer) = data
            .split_at_checked(u32::from_le_bytes(*length) as usize)
            .ok_or_else(|| invalid("Truncated MSJS document"))?;
        let mut session = Session::from_json(
            std::str::from_utf8(json).map_err(|_| invalid("Invalid MSJS UTF-8"))?,
        )?;
        trailer.clone_into(&mut session.trailer);
        Ok(session)
    }
}
impl Export<Session> for Msjs {
    type Error = io::Error;
    fn export(&self, session: &Session, out: &mut dyn Write) -> io::Result<()> {
        let size =
            u32::try_from(session.json.len()).map_err(|_| invalid("Oversized MSJS session"))?;
        out.write_all(MAGIC)?;
        out.write_all(&size.to_le_bytes())?;
        out.write_all(session.json.as_bytes())?;
        out.write_all(&session.trailer)
    }
}
