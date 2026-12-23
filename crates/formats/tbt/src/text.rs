//! Bounded line decoding for title block templates.
//!
//! Accepts plain ASCII, UTF-8 with a byte order mark and UTF-16LE with a byte
//! order mark. Lines end with CRLF or LF; a bare carriage return is refused.
use std::io;

use crate::invalid;

/// Largest template accepted, in bytes.
pub const MAX_BYTES: usize = 256 * 1024;
/// Largest number of lines accepted.
pub const MAX_LINES: usize = 4096;

const UTF8_BOM: &[u8; 3] = b"\xEF\xBB\xBF";
const UTF16LE_BOM: &[u8; 2] = b"\xFF\xFE";

/// Decode a template file into its lines without line terminators.
///
/// # Errors
/// Refuses oversized input, unsupported encodings, invalid code units,
/// control characters, bare carriage returns and too many lines.
pub fn decode_lines(bytes: &[u8]) -> io::Result<Vec<String>> {
    if bytes.len() > MAX_BYTES {
        return Err(invalid(
            "The title block template exceeds the supported size.",
        ));
    }
    let text = if let Some(rest) = bytes.strip_prefix(UTF8_BOM) {
        std::str::from_utf8(rest)
            .map_err(|_| invalid("The title block template is not valid UTF-8."))?
            .to_owned()
    } else if let Some(rest) = bytes.strip_prefix(UTF16LE_BOM) {
        let (units, tail) = rest.as_chunks::<2>();
        if !tail.is_empty() {
            return Err(invalid(
                "The UTF-16 title block template ends in half a code unit.",
            ));
        }
        char::decode_utf16(units.iter().map(|&pair| u16::from_le_bytes(pair)))
            .collect::<Result<String, _>>()
            .map_err(|_| invalid("The title block template is not valid UTF-16LE."))?
    } else if bytes.is_ascii() {
        bytes.iter().copied().map(char::from).collect()
    } else {
        return Err(invalid(
            "The title block template must be ASCII, UTF-8 with a byte order mark \
             or UTF-16LE with a byte order mark.",
        ));
    };
    split_lines(&text)
}

fn split_lines(text: &str) -> io::Result<Vec<String>> {
    let body = text.strip_suffix('\n').unwrap_or(text);
    if body.is_empty() {
        return Ok(Vec::new());
    }
    let mut lines = Vec::new();
    for raw in body.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if line.chars().any(|c| c.is_control() && c != '\t') {
            return Err(invalid(
                "The title block template contains a control character or a bare carriage return.",
            ));
        }
        if lines.len() == MAX_LINES {
            return Err(invalid("The title block template has too many lines."));
        }
        lines.push(line.to_owned());
    }
    Ok(lines)
}
