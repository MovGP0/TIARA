//! Reader for native package database files.
//!
//! A database is an ordered INI document with `[Section]` headers followed by
//! `key=value` entries. Lines end in LF or CRLF. Blank lines and lines whose
//! first non-blank byte is `;` or `#` are comments. Each slice borrows the
//! source unchanged, so legacy single-byte encodings pass through untouched.
//! Sections and duplicate keys keep their order and their 1-based source line.
//!
//! An entry value lists package alternatives separated by `;`, with an
//! optional final `;`. Each alternative holds one or more whitespace-delimited
//! footprint aliases and an optional parenthesised pin list:
//!
//! ```text
//! Demo=CaseA CaseB (2@A 1@B 0@NC); CaseC (1/1@OUT/1 2@Y(3));
//! ```
//!
//! Pin tokens stay opaque bytes and nested parentheses remain inside a token.
//! A value that does not parse completely is kept raw and yields an error, so
//! only fully parsed alternatives can be mapped.

use std::{fmt, io};

const BOM: &[u8] = b"\xEF\xBB\xBF";

// The installed database contains about 17k records and lines up to 3.5 KiB.
// Bound both the outer document and the lazily decoded values.
pub const MAX_BYTES: usize = 16 << 20;
const MAX_LINE: usize = 64 << 10;
const MAX_ROWS: usize = 250_000;
const MAX_ALTERNATIVES: usize = 256;
const MAX_TOKENS: usize = 4096;
const MAX_DEPTH: usize = 16;

/// Why a package entry cannot be used for mapping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueError {
    /// An entry exceeds the line limit.
    TooLong,
    /// Parentheses do not balance.
    UnbalancedParenthesis,
    /// Parentheses exceed the nesting limit.
    TooDeep,
    /// An alternative between two `;` is empty.
    EmptyAlternative,
    /// An alternative has no footprint alias before its pin list.
    MissingAlias,
    /// Text follows the closing parenthesis of a pin list.
    TrailingAfterPins,
    /// The value exceeds the alternative limit.
    TooManyAlternatives,
    /// The value exceeds the token limit.
    TooManyTokens,
}

impl fmt::Display for ValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLong => "package entry is too long",
            Self::UnbalancedParenthesis => "unbalanced parenthesis",
            Self::TooDeep => "parentheses nested too deeply",
            Self::EmptyAlternative => "empty alternative",
            Self::MissingAlias => "alternative without a footprint alias",
            Self::TrailingAfterPins => "text after the pin list",
            Self::TooManyAlternatives => "too many alternatives",
            Self::TooManyTokens => "too many tokens",
        })
    }
}

impl std::error::Error for ValueError {}

/// A parsed document, borrowing its source bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Document<'a> {
    /// Sections in source order; repeated names are kept.
    pub sections: Vec<Section<'a>>,
}

/// One `[name]` section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section<'a> {
    /// Name between the brackets, trimmed.
    pub name: &'a [u8],
    /// 1-based source line of the header.
    pub line: usize,
    /// Entries in source order; duplicate keys are kept.
    pub entries: Vec<Entry<'a>>,
}

/// One `key=value` line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    /// Key before the first `=`, trimmed.
    pub key: &'a [u8],
    /// Raw value after the first `=`, trimmed.
    pub value: &'a [u8],
    /// 1-based source line.
    pub line: usize,
}

/// One fully parsed package alternative.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alternative<'a> {
    /// Footprint aliases, at least one.
    pub aliases: Vec<&'a [u8]>,
    /// Pin tokens, or `None` when the alternative has no pin list.
    pub pins: Option<Vec<&'a [u8]>>,
}

impl<'a> Document<'a> {
    /// Parse ordered sections and leave the variable pin lists for lookup.
    ///
    /// # Errors
    /// Rejects invalid framing, missing entries and oversized inputs.
    pub fn parse(source: &'a [u8]) -> io::Result<Self> {
        if source.len() > MAX_BYTES {
            return Err(invalid("Package database exceeds 16 MiB."));
        }
        let body = source.strip_prefix(BOM).unwrap_or(source);
        let body = body.strip_suffix(b"\n").unwrap_or(body);
        let mut document = Self::default();
        let mut has_entry = false;
        for (index, raw) in body.split(|&byte| byte == b'\n').enumerate() {
            let line = index + 1;
            let fail = |why: &str| invalid(format!("Package database line {line}: {why}"));
            if line > MAX_ROWS {
                return Err(fail("too many lines"));
            }
            let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
            if raw.len() > MAX_LINE || raw.iter().any(|&b| (b < 32 && b != b'\t') || b == 127) {
                return Err(fail("oversized line or invalid control byte"));
            }
            let text = raw.trim_ascii();
            match text.first() {
                None | Some(b';' | b'#') => {}
                Some(b'[') => {
                    let name = text[1..]
                        .strip_suffix(b"]")
                        .map(<[u8]>::trim_ascii)
                        .filter(|s| !s.is_empty() && !s.contains(&b'[') && !s.contains(&b']'))
                        .ok_or_else(|| fail("invalid section header"))?;
                    document.sections.push(Section {
                        name,
                        line,
                        entries: Vec::new(),
                    });
                }
                Some(_) => {
                    let section = document
                        .sections
                        .last_mut()
                        .ok_or_else(|| fail("entry outside a section"))?;
                    let split = text
                        .iter()
                        .position(|&b| b == b'=')
                        .ok_or_else(|| fail("missing '='"))?;
                    let key = text[..split].trim_ascii();
                    if key.is_empty() {
                        return Err(fail("missing entry name"));
                    }
                    section.entries.push(Entry {
                        key,
                        value: text[split + 1..].trim_ascii(),
                        line,
                    });
                    has_entry = true;
                }
            }
        }
        if !has_entry {
            return Err(invalid("No package entries."));
        }
        Ok(document)
    }

    /// Sections whose name matches `name`, ignoring ASCII case, in order.
    pub fn sections_named(&self, name: &[u8]) -> impl Iterator<Item = &Section<'a>> {
        self.sections
            .iter()
            .filter(move |section| section.name.eq_ignore_ascii_case(name))
    }
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

impl<'a> Section<'a> {
    /// Entries whose key matches `key`, ignoring ASCII case, in order.
    pub fn entries_named(&self, key: &[u8]) -> impl Iterator<Item = &Entry<'a>> {
        self.entries
            .iter()
            .filter(move |entry| entry.key.eq_ignore_ascii_case(key))
    }
}

impl<'a> Entry<'a> {
    /// Parses the value into alternatives in source order.
    ///
    /// # Errors
    ///
    /// Returns why the value is not completely parseable; [`Entry::value`]
    /// still holds the raw bytes.
    pub fn alternatives(&self) -> Result<Vec<Alternative<'a>>, ValueError> {
        parse_value(self.value)
    }
}

fn parse_value(value: &[u8]) -> Result<Vec<Alternative<'_>>, ValueError> {
    if value.len() > MAX_LINE {
        return Err(ValueError::TooLong);
    }
    let value = value.trim_ascii();
    if value.is_empty() {
        return Ok(Vec::new());
    }
    let body = value.strip_suffix(b";").unwrap_or(value);
    let mut alternatives = Vec::new();
    let mut remaining = MAX_TOKENS;
    for part in split_top_level(body, |b| b == b';')? {
        let part = part.trim_ascii();
        if part.is_empty() {
            return Err(ValueError::EmptyAlternative);
        }
        if alternatives.len() == MAX_ALTERNATIVES {
            return Err(ValueError::TooManyAlternatives);
        }
        let alternative = parse_alternative(part)?;
        let count = alternative.aliases.len() + alternative.pins.as_ref().map_or(0, Vec::len);
        remaining = remaining
            .checked_sub(count)
            .ok_or(ValueError::TooManyTokens)?;
        alternatives.push(alternative);
    }
    Ok(alternatives)
}

/// The caller has already checked balance and nesting across the whole value.
fn parse_alternative(text: &[u8]) -> Result<Alternative<'_>, ValueError> {
    let (head, pins) = if let Some(open) = text.iter().position(|&byte| byte == b'(') {
        let close = matching_close(text, open).ok_or(ValueError::UnbalancedParenthesis)?;
        if close + 1 != text.len() {
            return Err(ValueError::TrailingAfterPins);
        }
        let pins = split_top_level(&text[open + 1..close], |b| b.is_ascii_whitespace())?
            .into_iter()
            .filter(|token| !token.is_empty())
            .collect();
        (&text[..open], Some(pins))
    } else {
        (text, None)
    };
    let aliases: Vec<_> = head
        .split(u8::is_ascii_whitespace)
        .filter(|token| !token.is_empty())
        .collect();
    if aliases.is_empty() {
        return Err(ValueError::MissingAlias);
    }
    Ok(Alternative { aliases, pins })
}

/// Splits at separator bytes outside parentheses, checking balance and depth.
fn split_top_level(bytes: &[u8], separator: fn(u8) -> bool) -> Result<Vec<&[u8]>, ValueError> {
    let mut parts = Vec::new();
    let mut depth = 0_usize;
    let mut start = 0;
    for (index, &byte) in bytes.iter().enumerate() {
        if byte == b'(' {
            depth += 1;
            if depth > MAX_DEPTH {
                return Err(ValueError::TooDeep);
            }
        } else if byte == b')' {
            depth = depth
                .checked_sub(1)
                .ok_or(ValueError::UnbalancedParenthesis)?;
        } else if depth == 0 && separator(byte) {
            parts.push(&bytes[start..index]);
            start = index + 1;
        }
    }
    if depth != 0 {
        return Err(ValueError::UnbalancedParenthesis);
    }
    parts.push(&bytes[start..]);
    Ok(parts)
}

/// Index of the parenthesis closing the one at `open`.
fn matching_close(bytes: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for (index, &byte) in bytes.iter().enumerate().skip(open) {
        if byte == b'(' {
            depth += 1;
        } else if byte == b')' {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}

#[cfg(test)]
#[path = "codec_tests.rs"]
mod tests;
