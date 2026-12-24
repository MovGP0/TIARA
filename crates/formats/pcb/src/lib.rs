//! `Board layout interchange` export boundary (TIARA-8a4.36.41).
//! gEDA PCB text syntax (legacy mils or high-resolution brackets).
//! The board exporter covers two copper layers and pad geometry. It makes
//! no assumptions about TINA directories or unrelated .pcb dialects.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "pcb",
    name: "Board layout interchange",
    extensions: &["pcb"],
};

use std::io::{self, Write};
use tiara_format_ports::{Export, Import};

mod syntax;
pub use syntax::{Document, Record, Unit};

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub struct Pcb;

impl Import<Document> for Pcb {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<Document> {
        syntax::parse(bytes)
    }
}

impl Export<Document> for Pcb {
    type Error = io::Error;
    fn export(&self, model: &Document, out: &mut dyn Write) -> io::Result<()> {
        out.write_all(model.source().as_bytes())
    }
}
mod board;
mod project;
pub use board::{Board, Contact, Element, Layer, Point, Terminal, Trace};
mod mapping;
pub use mapping::{Copper, Geometry, Placement};
