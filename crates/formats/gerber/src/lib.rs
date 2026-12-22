//! Read RS-274X layers as external records, then map them to TIARA artwork.
//! TIARA-8a4.36.71 covers the reader. TIARA-8a4.36.55 tracks export.
#![forbid(unsafe_code)]

use std::io::{self, BufReader};
use tiara_artwork::Artwork;
use tiara_format_ports::{Format, Import, ImportMapper};

mod mapper;

pub const FORMAT: Format = Format {
    id: "gerber",
    name: "Gerber PCB artwork",
    extensions: &[
        "gbr", "ger", "pho", "gtl", "gbl", "gto", "gbo", "gts", "gbs", "gtp", "gbp", "gko", "gm1",
    ],
};

pub const MAX_BYTES: usize = 8 * 1024 * 1024;

/// Decoder for a single artwork file. Jobs and drill files have separate grammars.
pub struct Gerber;

fn invalid(why: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.into())
}

impl Import<Artwork> for Gerber {
    type Error = io::Error;

    fn import(&self, bytes: &[u8]) -> io::Result<Artwork> {
        if bytes.len() > MAX_BYTES {
            return Err(invalid("Gerber layer exceeds 8 MiB."));
        }
        let source = std::str::from_utf8(bytes)
            .map_err(|_| invalid("Expected Gerber text."))?
            .trim();
        if !source.ends_with("M02*") || !source.contains("%FS") {
            return Err(invalid(
                "Expected an RS-274X coordinate format and M02 end marker.",
            ));
        }
        let record = gerber_parser::parse(BufReader::new(source.as_bytes()))
            .map_err(|(_, why)| invalid(format!("Invalid Gerber layer. {why}")))?;
        mapper::ArtworkMapper.to_model(&record)
    }
}

#[cfg(test)]
mod tests;
