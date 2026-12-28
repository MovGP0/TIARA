//! `Footprint library` import boundary (TIARA-8a4.36.19).
//!
//! Physical import keeps one numbered pad per native stack. When TOP,
//! BOTTOM and optional IN1 differ, their contours are stored individually
//! relative to the common bore. Both drill layers and each copper face
//! must agree on that bore. Rectangle style 1 is a custom envelope with
//! no assumed corner radius. Other unknown styles are refused. Negative
//! planes and fabrication drawings stay in the original library records.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "fpl",
    name: "Footprint library",
    extensions: &["fpl"],
};

use std::io::{self, Write};
use tiara_format_ports::{Export, Import};

pub mod author;
mod catalogue;
mod geometry;
#[cfg(test)]
mod pad_tests;
mod pads;
pub use pads::{FootprintRecord, LayerShape, PadLayer, PadRecord, PadStack, TPad, TSmdPad};
mod wire;
pub use catalogue::{Entry, Mapper};

/// OBSS named record. The tag is a Pascal byte string, independent of
/// the encoding used by fields in the payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    pub tag: Vec<u8>,
    pub subtype: u16,
    pub data: Vec<u8>,
}

/// The leading version and library records have a known prefix.
/// Keep their original tags, subtypes and unparsed suffixes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Library {
    pub preamble: u32,
    pub version: Record,
    pub fields: [String; 6],
    pub flags: u32,
    pub library: Record,
    pub name: String,
    pub records: Vec<Record>,
}

pub struct Fpl;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

impl Library {
    fn validate(&self) -> io::Result<()> {
        // FUN_00eba190 compares the first two fields independently.
        if self.fields[0] != "TINA FootPrint Library" || self.fields[1] != "V1.0" {
            return Err(invalid("Expected TINA FootPrint Library V1.0"));
        }
        Ok(())
    }
}

impl Import<Library> for Fpl {
    type Error = io::Error;

    fn import(&self, bytes: &[u8]) -> io::Result<Library> {
        let mut input = bytes
            .strip_prefix(&tiara_obss::MAGIC)
            .ok_or_else(|| invalid("Invalid OBSS signature"))?;
        let preamble = wire::word(&mut input)?;
        let mut version = wire::record(&mut input)?;
        // FUN_01d32bd0 and FUN_00eb9e20 use *different* subtype tests.
        let mut data = version.data.as_slice();
        let mut fields = std::array::from_fn(|_| String::new());
        for field in &mut fields {
            *field = wire::text(&mut data, version.subtype != 0)?;
        }
        let flags = wire::word(&mut data)?;
        version.data = data.to_vec();
        let mut library = wire::record(&mut input)?;
        let mut data = library.data.as_slice();
        let name = wire::text(&mut data, library.subtype != 1)?;
        library.data = data.to_vec();
        let mut result = Library {
            preamble,
            version,
            fields,
            flags,
            library,
            name,
            records: vec![],
        };
        result.validate()?;
        while !input.is_empty() {
            if result.records.len() >= 1_000_000 {
                return Err(invalid("Too many FPL records"));
            }
            result.records.push(wire::record(&mut input)?);
        }
        Ok(result)
    }
}

impl Export<Library> for Fpl {
    type Error = io::Error;

    fn export(&self, lib: &Library, out: &mut dyn Write) -> io::Result<()> {
        lib.validate()?;
        let mut bytes = tiara_obss::MAGIC.to_vec();
        bytes.extend(lib.preamble.to_le_bytes());
        let mut prefix = vec![];
        for field in &lib.fields {
            wire::put_text(&mut prefix, field, lib.version.subtype != 0)?;
        }
        prefix.extend(lib.flags.to_le_bytes());
        wire::put_record(&mut bytes, &lib.version, &prefix)?;
        prefix.clear();
        wire::put_text(&mut prefix, &lib.name, lib.library.subtype != 1)?;
        wire::put_record(&mut bytes, &lib.library, &prefix)?;
        for record in &lib.records {
            wire::put_record(&mut bytes, record, &[])?;
        }
        out.write_all(&bytes)
    }
}
