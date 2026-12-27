//! Local SPICE model library import (TIARA-8a4.36.22.1).
//!
//! Lists top-level subcircuit interfaces for the macro wizard. This pass
//! neither resolves includes nor evaluates component models or parameters.
#![forbid(unsafe_code)]

use std::io;
use tiara_format_ports::SubcircuitSignature;
use tiara_format_ports::{Format, Import, ImportMapper};

pub mod body;
pub mod codec;
pub use codec::index;
pub mod mapper;
pub mod models;
pub mod selection;

pub const FORMAT: Format = Format {
    id: "spice-library",
    name: "SPICE model library",
    extensions: &["lib", "mod"],
};

pub const MAX_BYTES: usize = 8 * 1024 * 1024;

/// Selectable interfaces in declaration order from one local library.
pub struct Subcircuits;

impl Import<Vec<SubcircuitSignature>> for Subcircuits {
    type Error = io::Error;

    fn import(&self, bytes: &[u8]) -> io::Result<Vec<SubcircuitSignature>> {
        mapper::Signatures.to_model(&decode(bytes)?)
    }
}

/// Read the original declaration ranges for an interactive source preview.
/// # Errors
/// Rejects oversized files, unsupported encodings and invalid declarations.
pub fn decode(bytes: &[u8]) -> io::Result<Vec<codec::Subcircuit>> {
    codec::parse(&text(bytes)?)
}

fn text(bytes: &[u8]) -> io::Result<std::borrow::Cow<'_, str>> {
    if bytes.len() > MAX_BYTES {
        return Err(io::Error::other("SPICE library exceeds 8 MiB."));
    }
    if bytes.starts_with(b"\xff\xfe") || bytes.starts_with(b"\xfe\xff") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "UTF-16 SPICE libraries are unsupported.",
        ));
    }
    // Some vendor catalogues use local code pages in comments. Never
    // allow a replacement character into the mapped interface.
    let text = String::from_utf8_lossy(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes));
    // Both .lib and .mod are also used by legacy KiCad. Reject the file
    // before indexing any SPICE statements that happen to occur in it.
    let header = text.split_ascii_whitespace().next().unwrap_or_default();
    if matches!(header, "EESchema-LIBRARY" | "EESchema-LIB")
        || header.starts_with("PCBNEW-LibModule-")
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Legacy KiCad library. Open it in the Library manager.",
        ));
    }
    Ok(text)
}

/// Unmodified local library with a source-ordered index.
///
/// Keep the original bytes so opaque body cards, local comment encodings and line endings
/// survive export. The index never triggers include resolution.
#[derive(Debug, Clone)]
pub struct Library {
    bytes: Vec<u8>,
    interfaces: Vec<codec::Subcircuit>,
}

impl Library {
    #[must_use]
    pub fn interfaces(&self) -> &[codec::Subcircuit] {
        &self.interfaces
    }
}

pub struct LibraryFile;

impl Import<Library> for LibraryFile {
    type Error = io::Error;
    fn import(&self, source: &[u8]) -> io::Result<Library> {
        let interfaces = decode(source)?;
        Ok(Library {
            bytes: source.to_vec(),
            interfaces,
        })
    }
}

impl tiara_format_ports::Export<Library> for LibraryFile {
    type Error = io::Error;
    fn export(&self, library: &Library, out: &mut dyn io::Write) -> io::Result<()> {
        out.write_all(&library.bytes)
    }
}

#[cfg(test)]
mod tests;
