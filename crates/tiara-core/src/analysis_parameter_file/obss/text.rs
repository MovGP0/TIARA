use std::io;

use super::invalid;

/// Delphi ANSI fields use the host code page. Supply that policy explicitly.
pub trait AnsiTextCodec {
    /// # Errors
    /// Refuses text that cannot be represented without loss.
    fn encode(&self, text: &str) -> io::Result<Vec<u8>>;
    /// # Errors
    /// Refuses byte sequences that cannot be decoded without loss.
    fn decode(&self, bytes: &[u8]) -> io::Result<String>;
}

/// Exact ASCII subset. Other ANSI text needs an explicit code-page codec.
#[derive(Debug, Clone, Copy, Default)]
pub struct AsciiText;

impl AnsiTextCodec for AsciiText {
    fn encode(&self, text: &str) -> io::Result<Vec<u8>> {
        if !text.is_ascii() {
            return Err(invalid(
                "PRM ANSI text outside ASCII requires an explicit code-page codec.",
            ));
        }
        Ok(text.as_bytes().to_vec())
    }

    fn decode(&self, bytes: &[u8]) -> io::Result<String> {
        if !bytes.is_ascii() {
            return Err(invalid(
                "PRM ANSI text outside ASCII requires an explicit code-page codec.",
            ));
        }
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(invalid)
    }
}

pub(super) fn short_write(
    output: &mut Vec<u8>,
    text: &str,
    codec: &impl AnsiTextCodec,
) -> io::Result<()> {
    let bytes = codec.encode(text)?;
    let count = bytes
        .len()
        .checked_add(1)
        .and_then(|count| u8::try_from(count).ok())
        .ok_or_else(|| invalid("PRM header fields are limited to 254 encoded bytes."))?;
    if bytes.contains(&0) {
        return Err(invalid("PRM header fields cannot contain a NUL."));
    }
    output.push(count);
    output.extend_from_slice(&bytes);
    output.push(0);
    Ok(())
}

pub(super) fn short_read(input: &mut &[u8], codec: &impl AnsiTextCodec) -> io::Result<String> {
    let (&count, rest) = input
        .split_first()
        .ok_or_else(|| invalid("Truncated PRM header string."))?;
    let count = usize::from(count);
    if rest.len() < count {
        return Err(invalid("Truncated PRM header string."));
    }
    let (bytes, rest) = rest.split_at(count);
    *input = rest;
    if count == 0 {
        return Ok(String::new());
    }
    let (terminator, text) = bytes
        .split_last()
        .ok_or_else(|| invalid("Missing PRM header terminator."))?;
    if *terminator != 0 || text.contains(&0) {
        return Err(invalid("Invalid PRM header terminator."));
    }
    codec.decode(text)
}
