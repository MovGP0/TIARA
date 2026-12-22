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
    let mut output_index = 0;

    for (line_index, line) in text.lines().enumerate() {
        parse_line(line, line_index + 1, output, &mut output_index, &convert)?;
    }

    Ok(())
}

fn parse_line<T>(
    line: &str,
    line_number: usize,
    output: &mut [T],
    output_index: &mut usize,
    convert: &impl Fn(u32) -> T,
) -> Result<(), HexadecimalTextFileError> {
    if line.is_empty() {
        return Ok(());
    }

    let bytes = line.as_bytes();
    let mut position = 0;
    while position < bytes.len() {
        let token_start = position;
        let mut value = 0_u32;
        while let Some(digit) = bytes
            .get(position)
            .and_then(|byte| hexadecimal_digit(*byte))
        {
            value = value.wrapping_mul(16).wrapping_add(digit);
            position += 1;
        }

        if position == token_start {
            return Err(HexadecimalTextFileError::HexNumberExpected { line_number });
        }

        if let Some(destination) = output.get_mut(*output_index) {
            *destination = convert(value);
            *output_index += 1;
        }

        while bytes
            .get(position)
            .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'|'))
        {
            position += 1;
        }
    }

    Ok(())
}

fn hexadecimal_digit(byte: u8) -> Option<u32> {
    match byte {
        b'0'..=b'9' => Some(u32::from(byte - b'0')),
        b'A'..=b'F' => Some(u32::from(byte - b'A') + 10),
        b'a'..=b'f' => Some(u32::from(byte - b'a') + 10),
        _ => None,
    }
}

const fn low_u16(value: u32) -> u16 {
    let [first, second, ..] = value.to_le_bytes();
    u16::from_le_bytes([first, second])
}

#[cfg(test)]
#[path = "hexadecimal_text_file_tests.rs"]
mod hexadecimal_text_file_tests;
