//! `Hexadecimal word list` import and export boundary (TIARA-8a4.36.2).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "hex-text",
    name: "Hexadecimal word list",
    extensions: &["txt"],
};

mod codec;
mod mapper;

use mapper::{WordMapper, low_u16};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};

/// Adapter for complete word lists. The two legacy file helpers below
/// also support partial updates of caller-owned, fixed-width buffers.
pub struct HexText;

impl Import<Vec<u32>> for HexText {
    type Error = HexadecimalTextFileError;

    fn import(&self, bytes: &[u8]) -> Result<Vec<u32>, Self::Error> {
        let text = std::str::from_utf8(bytes).map_err(|why| {
            HexadecimalTextFileError::Read(io::Error::new(io::ErrorKind::InvalidData, why))
        })?;
        let mut words = Vec::new();
        codec::read(text, |word| {
            let Ok(value) = WordMapper.to_model(word);
            words.push(value);
        })?;
        Ok(words)
    }
}

impl Export<[u32]> for HexText {
    type Error = io::Error;

    fn export(&self, model: &[u32], output: &mut dyn io::Write) -> io::Result<()> {
        for value in model {
            let Ok(record) = WordMapper.to_record(value);
            codec::write(output, &record)?;
        }
        Ok(())
    }
}

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum HexadecimalTextFileError {
    FileNotFound(PathBuf),
    Read(io::Error),
    HexNumberExpected { line_number: usize },
}

impl fmt::Display for HexadecimalTextFileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FileNotFound(path) => write!(formatter, "File not found: {}", path.display()),
            Self::Read(error) => error.fmt(formatter),
            Self::HexNumberExpected { line_number } => {
                write!(formatter, "Hex number expected, lineno: {line_number}")
            }
        }
    }
}

impl std::error::Error for HexadecimalTextFileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read(error) => Some(error),
            Self::FileNotFound(_) | Self::HexNumberExpected { .. } => None,
        }
    }
}

/// Loads the 16-bit output mode of Ghidra function `FUN_013a67f0` at
/// `0x013A67F0`.
///
/// The text file contains hexadecimal tokens. ASCII spaces, tabs, and `|`
/// characters separate tokens. Empty lines are ignored. Tokens after the
/// output is full are still validated. A short file leaves the remaining
/// output values unchanged, and each stored value keeps its low 16 bits.
///
/// # Errors
///
/// Returns [`HexadecimalTextFileError`] when the path does not exist, the file
/// cannot be read as UTF-8 text, or a nonempty line does not contain a required
/// hexadecimal token.
pub fn load_hexadecimal_u16_file(
    path: impl AsRef<Path>,
    output: &mut [u16],
) -> Result<(), HexadecimalTextFileError> {
    load_hexadecimal_file(path.as_ref(), output, low_u16)
}

/// Loads the 32-bit output mode of Ghidra function `FUN_013a67f0` at
/// `0x013A67F0`.
///
/// The text file contains hexadecimal tokens. ASCII spaces, tabs, and `|`
/// characters separate tokens. Empty lines are ignored. Tokens after the
/// output is full are still validated. A short file leaves the remaining
/// output values unchanged. Accumulation wraps at 32 bits, as in the recovered
/// loader.
///
/// # Errors
///
/// Returns [`HexadecimalTextFileError`] when the path does not exist, the file
/// cannot be read as UTF-8 text, or a nonempty line does not contain a required
/// hexadecimal token.
pub fn load_hexadecimal_u32_file(
    path: impl AsRef<Path>,
    output: &mut [u32],
) -> Result<(), HexadecimalTextFileError> {
    load_hexadecimal_file(path.as_ref(), output, |value| value)
}

fn load_hexadecimal_file<T>(
    path: &Path,
    output: &mut [T],
    convert: impl Fn(u32) -> T,
) -> Result<(), HexadecimalTextFileError> {
    if !path.exists() {
        return Err(HexadecimalTextFileError::FileNotFound(path.to_owned()));
    }

    let text = fs::read_to_string(path).map_err(HexadecimalTextFileError::Read)?;
    let mut destinations = output.iter_mut();
    codec::read(&text, |word| {
        if let Some(destination) = destinations.next() {
            let Ok(value) = WordMapper.to_model(word);
            *destination = convert(value);
        }
    })
}

#[cfg(test)]
mod tests;
