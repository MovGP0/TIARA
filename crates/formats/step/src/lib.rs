//! `STEP model` import and export boundary (TIARA-8a4.36.57).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "step",
    name: "STEP model",
    extensions: &["step", "stp"],
};

pub use golf_step::{Entity, Id, Record, Value};
use std::collections::BTreeSet;
use std::io::{self, Write};
use tiara_format_ports::{Export, Import};

mod geometry;
pub use geometry::MeshMapper;
mod parser;
mod writer;

/// Part 21 exchange file. Original bytes are kept for unchanged records,
/// including legacy character encodings and high precision decimal literals.
#[derive(Clone, Debug, Default)]
pub struct Exchange {
    pub header: Vec<Record>,
    pub sections: Vec<Section>,
    source: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Section {
    pub parameters: Vec<Value>,
    pub entities: Vec<Entity>,
}

impl PartialEq for Exchange {
    fn eq(&self, other: &Self) -> bool {
        self.header == other.header && self.sections == other.sections
    }
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

impl Exchange {
    /// # Errors
    /// Duplicate entities, unresolved references, invalid nesting and missing
    /// mandatory header records are rejected.
    pub fn validate(&self) -> io::Result<()> {
        for (i, key) in ["FILE_DESCRIPTION", "FILE_NAME", "FILE_SCHEMA"]
            .iter()
            .enumerate()
        {
            if self
                .header
                .get(i)
                .is_none_or(|r| r.name != *key || r.params.is_empty())
            {
                return Err(invalid("Invalid STEP header sequence"));
            }
        }
        if self.sections.is_empty() {
            return Err(invalid("Missing STEP data section"));
        }
        let mut ids = BTreeSet::new();
        for entity in self.sections.iter().flat_map(|s| &s.entities) {
            if !ids.insert(entity.id) {
                return Err(invalid("Duplicate STEP instance"));
            }
        }
        for r in &self.header {
            check(&r.params, &ids, 0)?;
        }
        for section in &self.sections {
            check(&section.parameters, &ids, 0)?;
            for e in &section.entities {
                if e.records.is_empty() {
                    return Err(invalid("Empty complex STEP entity"));
                }
                for r in &e.records {
                    check(&r.params, &ids, 0)?;
                }
            }
        }
        Ok(())
    }
}

fn check(values: &[Value], ids: &BTreeSet<Id>, depth: u8) -> io::Result<()> {
    if depth > 64 {
        return Err(invalid("Excessive STEP parameter nesting"));
    }
    for v in values {
        match v {
            Value::List(items) => check(items, ids, depth + 1)?,
            Value::Typed(_, item) => check(std::slice::from_ref(item), ids, depth + 1)?,
            Value::Ref(id) if !ids.contains(id) => {
                return Err(invalid("Unresolved STEP reference"));
            }
            Value::Real(x) if !x.is_finite() => return Err(invalid("Invalid STEP number")),
            _ => {}
        }
    }
    Ok(())
}

pub struct Step;

impl Import<Exchange> for Step {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<Exchange> {
        let file = parser::parse(bytes)?;
        file.validate()?;
        Ok(file)
    }
}

impl Export<Exchange> for Step {
    type Error = io::Error;
    fn export(&self, model: &Exchange, out: &mut dyn Write) -> io::Result<()> {
        model.validate()?;
        // Keep comments, whitespace and original code-page bytes on a no-op save.
        if !model.source.is_empty() && parser::parse(&model.source)? == *model {
            return out.write_all(&model.source);
        }
        let bytes = writer::encode(model)?;
        if self.import(&bytes)? != *model {
            return Err(invalid("STEP record cannot be represented faithfully"));
        }
        out.write_all(&bytes)
    }
}
