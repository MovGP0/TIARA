// SPDX-License-Identifier: MIT
//! Read Excellon drill layers as external records, then map them to TIARA
//! artwork (TIARA-8a4.36.73).
//!
//! [`parser`] records statements in source order and checks their syntax.
//! [`mapper::ArtworkMapper`] resolves units, digit formats, zero modes, tools
//! and modal axes. Drill hits become dark circular flashes and `G85` slots
//! become dark strokes as wide as the tool. A file whose scaling is not
//! declared, or that uses routing, incremental coordinates, repeats or other
//! unsupported commands, is refused as a whole.
#![forbid(unsafe_code)]

use std::{error::Error, fmt, io};
use tiara_artwork::Artwork;
use tiara_format_ports::{Format, Import, ImportMapper};

pub mod mapper;
pub mod parser;
pub mod record;

pub const FORMAT: Format = Format {
    id: "excellon",
    name: "Excellon drill layer",
    extensions: &["drl", "xln", "xnc"],
};

/// Largest accepted file, `8 MiB`.
pub const MAX_BYTES: usize = 8 * 1024 * 1024;
/// Largest accepted count of non-blank lines.
pub const MAX_STATEMENTS: usize = 400_000;
/// Largest accepted count of drill hits and slots.
pub const MAX_MARKS: usize = 100_000;
/// Largest accepted distance of a coordinate from the origin, in millimetres.
pub const MAX_COORDINATE_MM: f64 = 100_000.0;
/// Largest accepted tool diameter, in millimetres.
pub const MAX_DIAMETER_MM: f64 = 100.0;

/// Decoder for one Excellon drill file.
pub struct Excellon;

impl Import<Artwork> for Excellon {
    type Error = ExcellonError;

    fn import(&self, bytes: &[u8]) -> Result<Artwork, ExcellonError> {
        if bytes.len() > MAX_BYTES {
            return Err(ExcellonError::TooLarge { bytes: bytes.len() });
        }
        let source = std::str::from_utf8(bytes).map_err(|_| ExcellonError::NotText)?;
        let file = parser::parse(source)?;
        mapper::ArtworkMapper.to_model(&file)
    }
}

/// Why a drill file was refused. Line numbers count from 1.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ExcellonError {
    TooLarge {
        bytes: usize,
    },
    NotText,
    TooManyStatements,
    TooManyMarks,
    MissingHeader,
    MissingHeaderEnd,
    MissingEnd,
    /// A malformed number, digit format, units option or tool definition.
    Syntax {
        line: usize,
        detail: String,
    },
    /// A command or mode that the mapper cannot draw faithfully.
    Unsupported {
        line: usize,
        what: String,
    },
    /// Scaling or a tool that the file does not determine uniquely.
    Ambiguous {
        line: usize,
        detail: String,
    },
    UnknownTool {
        line: usize,
        tool: u32,
    },
    NoToolSelected {
        line: usize,
    },
    MissingAxis {
        line: usize,
        axis: char,
    },
    OutOfRange {
        line: usize,
    },
    InvalidDiameter {
        line: usize,
    },
    NoMarks,
}

impl ExcellonError {
    fn syntax(line: usize, detail: impl Into<String>) -> Self {
        Self::Syntax {
            line,
            detail: detail.into(),
        }
    }

    fn unsupported(line: usize, what: impl Into<String>) -> Self {
        Self::Unsupported {
            line,
            what: what.into(),
        }
    }

    fn ambiguous(line: usize, detail: impl Into<String>) -> Self {
        Self::Ambiguous {
            line,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for ExcellonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { bytes } => write!(
                f,
                "Excellon drill file has {bytes} bytes; the limit is {MAX_BYTES}."
            ),
            Self::NotText => f.write_str("Expected Excellon text."),
            Self::TooManyStatements => write!(
                f,
                "Excellon drill file exceeds {MAX_STATEMENTS} statements."
            ),
            Self::TooManyMarks => write!(
                f,
                "Excellon drill file exceeds {MAX_MARKS} drill hits and slots."
            ),
            Self::MissingHeader => f.write_str("Expected an Excellon header starting with M48."),
            Self::MissingHeaderEnd => f.write_str("Excellon header does not end with % or M95."),
            Self::MissingEnd => f.write_str("Excellon drill file does not end with M30 or M00."),
            Self::Syntax { line, detail } => write!(f, "Excellon line {line}: {detail}."),
            Self::Unsupported { line, what } => {
                write!(f, "Excellon line {line}: unsupported {what}.")
            }
            Self::Ambiguous { line, detail } => {
                write!(f, "Excellon line {line}: ambiguous data, {detail}.")
            }
            Self::UnknownTool { line, tool } => {
                write!(f, "Excellon line {line}: tool T{tool} is not defined.")
            }
            Self::NoToolSelected { line } => {
                write!(f, "Excellon line {line}: drilling without a selected tool.")
            }
            Self::MissingAxis { line, axis } => write!(
                f,
                "Excellon line {line}: the first position has no {axis} coordinate."
            ),
            Self::OutOfRange { line } => write!(
                f,
                "Excellon line {line}: coordinate is beyond {MAX_COORDINATE_MM} mm."
            ),
            Self::InvalidDiameter { line } => write!(
                f,
                "Excellon line {line}: tool diameter must be above 0 and at most {MAX_DIAMETER_MM} mm."
            ),
            Self::NoMarks => f.write_str("Excellon drill file contains no drill hits or slots."),
        }
    }
}

impl Error for ExcellonError {}

impl From<ExcellonError> for io::Error {
    fn from(error: ExcellonError) -> Self {
        Self::new(io::ErrorKind::InvalidData, error)
    }
}

#[cfg(test)]
mod tests;
