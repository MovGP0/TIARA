//! `PCB milling G-code` export boundary (TIARA-8a4.36.56).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "gcode",
    name: "PCB milling G-code",
    extensions: &["gcode", "nc"],
};

pub use gcode::{Block, Code, Program};
use std::io::{self, Write};
use tiara_format_ports::{Export, Import};

mod mapper;
mod milling;
pub use mapper::ArtworkMapper;
pub use milling::{Cut, Job, Setup, Units};

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Parsed blocks with their original bytes. The general parser uses f32
/// literals, so retain source precision, modal words and comment positions.
#[derive(Clone, Debug)]
pub struct Document {
    source: String,
    program: Program,
}

impl Document {
    #[must_use]
    pub const fn program(&self) -> &Program {
        &self.program
    }
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }
}

pub struct Gcode;
impl Import<Document> for Gcode {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<Document> {
        if bytes.is_empty() || bytes.len() > 16 * 1024 * 1024 || bytes.contains(&0) {
            return Err(invalid("Expected a bounded text G-code program"));
        }
        let source = std::str::from_utf8(bytes).map_err(io::Error::other)?;
        let program = gcode::parse(source)
            .map_err(|d| io::Error::new(io::ErrorKind::InvalidData, format!("{d:?}")))?;
        if !program
            .blocks
            .iter()
            .any(|b| !b.codes.is_empty() || !b.word_addresses.is_empty())
        {
            return Err(invalid("Empty G-code program"));
        }
        Ok(Document {
            source: source.to_owned(),
            program,
        })
    }
}
impl Export<Document> for Gcode {
    type Error = io::Error;
    fn export(&self, doc: &Document, out: &mut dyn Write) -> io::Result<()> {
        out.write_all(doc.source.as_bytes())
    }
}

impl Export<Job> for Gcode {
    type Error = io::Error;
    fn export(&self, job: &Job, out: &mut dyn Write) -> io::Result<()> {
        let text = job.encode()?;
        let doc = self.import(text.as_bytes())?;
        if doc.job()? != *job {
            return Err(invalid("Lossy G-code conversion"));
        }
        self.export(&doc, out)
    }
}
