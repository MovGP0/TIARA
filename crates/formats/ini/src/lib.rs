//! `Test bench settings` import boundary (TIARA-8a4.36.49).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "ini",
    name: "Test bench settings",
    extensions: &["ini"],
};

use std::io;
use tiara_formats::windows_1252::{ansi_byte, ansi_char};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Windows1252,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IniFile {
    pub encoding: Encoding,
    pub lines: Vec<Line>,
}

/// Keep indentation, spacing and the original line ending for exact output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub ending: Ending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    CrLf,
    Lf,
    Cr,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item<'a> {
    Blank,
    Comment(&'a str),
    Section(&'a str),
    Entry { key: &'a str, value: &'a str },
}

fn invalid(message: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

impl Line {
    /// # Errors
    /// Rejects empty names, missing separators and embedded line breaks.
    pub fn item(&self) -> io::Result<Item<'_>> {
        if self.text.contains(['\0', '\r', '\n']) {
            return Err(invalid("Invalid character in INI line."));
        }
        let text = self.text.trim();
        if text.is_empty() {
            return Ok(Item::Blank);
        }
        if text.starts_with([';', '#']) {
            return Ok(Item::Comment(text));
        }
        if let Some(section) = text.strip_prefix('[') {
            let name = section
                .strip_suffix(']')
                .map(str::trim)
                .filter(|name| !name.is_empty() && !name.contains(['[', ']']))
                .ok_or_else(|| invalid("Invalid INI section."))?;
            return Ok(Item::Section(name));
        }
        let (key, value) = text
            .split_once('=')
            .ok_or_else(|| invalid("Expected key=value."))?;
        let key = key.trim();
        if key.is_empty() {
            return Err(invalid("Missing INI key."));
        }
        Ok(Item::Entry {
            key,
            value: value.trim(),
        })
    }
}

impl IniFile {
    /// Visit repeated sections and keys separately and in source order.
    /// # Errors
    /// Reports invalid lines, keys outside sections and missing line endings.
    pub fn items(&self) -> io::Result<Vec<Item<'_>>> {
        let mut in_section = false;
        let mut items = Vec::with_capacity(self.lines.len());
        for (index, line) in self.lines.iter().enumerate() {
            let number = index + 1;
            if line.ending == Ending::None && (number < self.lines.len() || line.text.is_empty()) {
                return Err(invalid(format!(
                    "Missing INI line ending on line {number}."
                )));
            }
            let item = line
                .item()
                .map_err(|error| invalid(format!("INI line {number}: {error}")))?;
            match item {
                Item::Section(_) => in_section = true,
                Item::Entry { .. } if !in_section => {
                    return Err(invalid(format!(
                        "INI key outside a section on line {number}."
                    )));
                }
                _ => {}
            }
            items.push(item);
        }
        Ok(items)
    }
}

/// # Errors
/// Returns an error for malformed INI or invalid UTF-8 after a BOM.
pub fn decode(bytes: &[u8]) -> io::Result<IniFile> {
    let legacy: String;
    let (encoding, mut rest) = if let Some(body) = bytes.strip_prefix(b"\xef\xbb\xbf") {
        (
            Encoding::Utf8Bom,
            std::str::from_utf8(body).map_err(invalid)?,
        )
    } else if let Ok(body) = std::str::from_utf8(bytes) {
        (Encoding::Utf8, body)
    } else {
        legacy = bytes.iter().copied().map(ansi_char).collect();
        (Encoding::Windows1252, legacy.as_str())
    };
    let mut lines = Vec::new();
    while !rest.is_empty() {
        let (text, tail) = rest.split_at(rest.find(['\r', '\n']).unwrap_or(rest.len()));
        let ending = if let Some(body) = tail.strip_prefix("\r\n") {
            rest = body;
            Ending::CrLf
        } else if let Some(body) = tail.strip_prefix('\n') {
            rest = body;
            Ending::Lf
        } else if let Some(body) = tail.strip_prefix('\r') {
            rest = body;
            Ending::Cr
        } else {
            rest = tail;
            Ending::None
        };
        lines.push(Line {
            text: text.to_owned(),
            ending,
        });
    }
    let file = IniFile { encoding, lines };
    file.items()?;
    Ok(file)
}

/// # Errors
/// Refuses edits that would silently change a field or line on re-reading.
pub fn encode(file: &IniFile) -> io::Result<Vec<u8>> {
    let mut text = String::new();
    for line in &file.lines {
        text.push_str(&line.text);
        text.push_str(match line.ending {
            Ending::CrLf => "\r\n",
            Ending::Lf => "\n",
            Ending::Cr => "\r",
            Ending::None => "",
        });
    }
    let bytes = match file.encoding {
        Encoding::Utf8 => text.into_bytes(),
        Encoding::Utf8Bom => [b"\xef\xbb\xbf", text.as_bytes()].concat(),
        Encoding::Windows1252 => text
            .chars()
            .map(|c| ansi_byte(c).ok_or_else(|| invalid("INI text is outside Windows-1252.")))
            .collect::<io::Result<Vec<_>>>()?,
    };
    if decode(&bytes)?.lines != file.lines {
        return Err(invalid("INI contents would change on reopen."));
    }
    Ok(bytes)
}
