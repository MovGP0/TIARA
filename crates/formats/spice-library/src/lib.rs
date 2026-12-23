//! Local SPICE model library import (TIARA-8a4.36.22.1).
//!
//! Lists top-level subcircuit interfaces for the macro wizard. This pass
//! neither resolves includes nor evaluates component models or parameters.
#![forbid(unsafe_code)]

use std::io;
use tiara_circuit::model_library::SubcircuitSignature;
use tiara_format_ports::{Format, Import, ImportMapper};

pub mod codec;
pub mod mapper;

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
    let source = String::from_utf8_lossy(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes));
    codec::parse(&source)
}

#[cfg(test)]
mod tests;
