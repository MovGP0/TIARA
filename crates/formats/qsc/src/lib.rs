//! `QSPICE schematic` import boundary (TIARA-8a4.36.31).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "qsc",
    name: "QSPICE schematic",
    extensions: &["qsch", "qsc"],
};

use std::io::{self, Write};
use tiara_format_ports::{Export, Import};

mod records;
mod syntax;
pub use records::{Component, Drawing, Label, Pin, Text, Wire};
pub use syntax::{Field, Tag};

pub type Point = [i32; 2];

fn invalid(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

/// Ordered tags including embedded symbol artwork and unknown fields. External
/// library names, embedded subcircuits and simulator instructions are data only.
#[derive(Clone, Debug)]
pub struct Schematic {
    pub root: Tag,
    original: Vec<u8>,
}

impl Schematic {
    /// # Errors
    /// Requires a schematic root and consistent electrical fields.
    pub fn new(root: Tag) -> io::Result<Self> {
        let file = Self {
            root,
            original: vec![],
        };
        file.drawing()?;
        Ok(file)
    }

    /// # Errors
    /// Reports malformed components, pins, wires and labels.
    pub fn drawing(&self) -> io::Result<Drawing> {
        records::drawing(&self.root)
    }
}

pub struct Qsch;
impl Import<Schematic> for Qsch {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<Schematic> {
        let mut file = Schematic::new(syntax::parse(bytes)?)?;
        bytes.clone_into(&mut file.original);
        Ok(file)
    }
}
impl Export<Schematic> for Qsch {
    type Error = io::Error;
    fn export(&self, file: &Schematic, out: &mut dyn Write) -> io::Result<()> {
        if !file.original.is_empty() && syntax::parse(&file.original)? == file.root {
            return out.write_all(&file.original);
        }
        let bytes = syntax::encode(&file.root)?;
        if self.import(&bytes)?.root != file.root {
            return Err(invalid("Cannot faithfully encode QSCH tags"));
        }
        out.write_all(&bytes)
    }
}
