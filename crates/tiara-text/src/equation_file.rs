//! Equation-file input from `OpenMnuClick`, with main's UTF-8 default encoding.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_format_teq::{Encoding, EquationFile};

use crate::equation_text::{self, MAX_SOURCE_BYTES, TextFormat};

/// Covers a maximum-size normalized source stored as UTF-16 CRLF with a BOM.
pub const MAX_FILE_BYTES: usize = 4 * MAX_SOURCE_BYTES + 3;

/// Save the live memo source as main's UTF-8 bytes, without a BOM or object fields.
/// Validate before opening the destination so invalid source cannot truncate it.
/// # Errors
/// Refuses invalid source or file-system errors. A failed write can leave partial output.
pub fn write(path: &Path, source: &str) -> Result<(), String> {
    std::fs::write(path, encode(source)?)
        .map_err(|error| format!("The equation file could not be written: {error}"))
}

/// Validate live memo text and return its UTF-8 bytes without a BOM.
/// # Errors
/// Refuses unsupported controls or source above the equation text limit.
pub fn encode(source: &str) -> Result<&[u8], String> {
    equation_text::interpret(source, TextFormat::Plain).map_err(|error| error.to_string())?;
    Ok(source.as_bytes())
}

/// Read a complete equation source without running a dialog or a font service.
/// # Errors
/// Refuses unreadable files, invalid encodings, controls and adapter limits.
pub fn read(path: &Path) -> Result<String, String> {
    let file = File::open(path)
        .map_err(|error| format!("The equation file could not be opened: {error}"))?;
    let metadata = file
        .metadata()
        .map_err(|error| format!("The equation file metadata could not be read: {error}"))?;
    if !metadata.is_file() {
        return Err("The equation source must be a file.".into());
    }
    let limit = u64::try_from(MAX_FILE_BYTES)
        .map_err(|_| "The equation file limit exceeds this platform.")?;
    if metadata.len() > limit {
        return Err("The equation file exceeds the encoded input limit.".into());
    }
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("The equation file could not be read: {error}"))?;
    decode(&bytes)
}

/// Decode BOM-aware equation text, then normalize the memo line endings.
/// Main uses UTF-8 when there is no BOM; no Windows ANSI code page is assumed.
/// # Errors
/// Refuses lossy decoding, unsupported controls and oversized input or source.
pub fn decode(bytes: &[u8]) -> Result<String, String> {
    Teq.import(bytes).map_err(|e| e.to_string())
}

/// Convert native equation sources to and from the editor's live memo.
#[derive(Debug, Clone, Copy)]
pub struct Teq;

impl ImportMapper<EquationFile, String> for Teq {
    type Error = io::Error;
    fn to_model(&self, file: &EquationFile) -> io::Result<String> {
        let source = file.text.replace("\r\n", "\n").replace('\r', "\n");
        // Preserve malformed markup so the user can correct it in Edit.
        equation_text::interpret(&source, TextFormat::Plain).map_err(io::Error::other)?;
        Ok(source)
    }
}

impl ExportMapper<str, EquationFile> for Teq {
    type Error = io::Error;
    fn to_record(&self, source: &str) -> io::Result<EquationFile> {
        encode(source).map_err(io::Error::other)?;
        let encoding = if source.starts_with('\u{feff}') {
            Encoding::Utf8Bom
        } else {
            Encoding::Utf8
        };
        Ok(EquationFile {
            encoding,
            text: source.to_owned(),
        })
    }
}

impl Import<String> for Teq {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<String> {
        if bytes.len() > MAX_FILE_BYTES {
            return Err(io::Error::other(
                "The equation file exceeds the encoded input limit.",
            ));
        }
        self.to_model(&tiara_format_teq::decode(bytes)?)
    }
}

impl Export<str> for Teq {
    type Error = io::Error;
    fn export(&self, source: &str, output: &mut dyn Write) -> io::Result<()> {
        output.write_all(&tiara_format_teq::encode(&self.to_record(source)?)?)
    }
}

#[cfg(test)]
mod tests;
