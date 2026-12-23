//! `EDIF netlist` import and export boundary (TIARA-8a4.36.69).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "edif",
    name: "EDIF netlist",
    extensions: &["edf", "edif"],
};

use std::io::{self, Write};
use tiara_format_ports::{Export, Import};

mod netlist;
mod syntax;
mod writer;
pub use netlist::{Instance, Net, Netlist, PinRef};
pub use syntax::{Field, Form};

/// Ordered EDIF 2 0 0 forms, including status, technology, page graphics,
/// units, properties and opaque extensions. The netlist is a separate projection.
#[derive(Clone, Debug)]
pub struct Document {
    pub root: Form,
    original: Vec<u8>,
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

impl Document {
    /// # Errors
    /// Requires a level-zero EDIF 2 0 0 envelope and a flat scalar netlist.
    pub fn netlist(&self) -> io::Result<Netlist> {
        netlist::read(&self.root)
    }
}

pub struct Edif;

impl Import<Document> for Edif {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<Document> {
        let root = syntax::parse(bytes)?;
        Ok(Document {
            root,
            original: bytes.to_vec(),
        })
    }
}
impl Export<Document> for Edif {
    type Error = io::Error;
    fn export(&self, doc: &Document, out: &mut dyn Write) -> io::Result<()> {
        if syntax::parse(&doc.original)? == doc.root {
            return out.write_all(&doc.original);
        }
        let mut bytes = Vec::new();
        syntax::write(&doc.root, &mut bytes, 0)?;
        if syntax::parse(&bytes)? != doc.root {
            return Err(invalid("Cannot represent EDIF forms faithfully"));
        }
        out.write_all(&bytes)
    }
}
impl Export<Netlist> for Edif {
    type Error = io::Error;
    fn export(&self, netlist: &Netlist, out: &mut dyn Write) -> io::Result<()> {
        out.write_all(&netlist.document()?.original)
    }
}
