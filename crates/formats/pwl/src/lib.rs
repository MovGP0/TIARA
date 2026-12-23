//! `Piecewise linear waveform` import and export boundary (TIARA-8a4.36.8).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "pwl",
    name: "Piecewise linear waveform",
    extensions: &["pwl"],
};

use std::borrow::Cow;
use tiara_formats::{
    numeric_format::parse_engineering_number,
    windows_1252::{ansi_byte, ansi_char},
};

/// Parsed standalone program. Source text retains comments, unit spelling,
/// quoted references and separators. FILE paths are never opened by the codec.
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    text: String,
    time_scale: f64,
    value_scale: f64,
    entries: Vec<Entry>,
    has_forever: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    File(String),
    Point {
        time: f64,
        relative: bool,
        value: f64,
    },
    Repeat {
        iterations: Option<u32>,
        points: Vec<Self>,
    },
}

#[derive(Clone, Copy)]
enum Token<'a> {
    Word(&'a str),
    File {
        keyword: &'a str,
        reference: &'a str,
    },
}

impl Document {
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
    #[must_use]
    pub const fn time_scale(&self) -> f64 {
        self.time_scale
    }
    #[must_use]
    pub const fn value_scale(&self) -> f64 {
        self.value_scale
    }
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
    #[must_use]
    pub const fn has_forever(&self) -> bool {
        self.has_forever
    }

    /// Parse without resolving external files or expanding repeat blocks.
    /// # Errors
    /// Reports invalid scales, tokens and repeat structure.
    pub fn parse(text: &str) -> Result<Self, String> {
        if text.contains('\0') {
            return Err("PWL text cannot contain a NUL character.".into());
        }
        let mut lexed = Vec::new();
        for line in text.lines() {
            tokenize_line(line, &mut lexed)?;
        }
        let mut tokens = lexed.as_slice();
        let mut time_scale = 1.0;
        let mut value_scale = 1.0;
        let mut read_time = false;
        let mut read_value = false;
        while let Some((Token::Word(head), tail)) = tokens.split_first() {
            let (scale, seen) = if head.eq_ignore_ascii_case("TIME_SCALE_FACTOR") {
                (&mut time_scale, &mut read_time)
            } else if head.eq_ignore_ascii_case("VALUE_SCALE_FACTOR") {
                (&mut value_scale, &mut read_value)
            } else {
                break;
            };
            if *seen {
                return Err(format!("duplicate {head}"));
            }
            *seen = true;
            tokens = tail;
            *scale = take_number(&mut tokens, head)?;
        }
        if time_scale <= 0.0 {
            return Err("TIME_SCALE_FACTOR must be positive".into());
        }

        let has_forever = has_forever(tokens);
        let entries = read_entries(&mut tokens, 0)?;
        if entries.is_empty() {
            return Err("piecewise-linear signal has no time/value points".into());
        }
        Ok(Self {
            text: text.to_owned(),
            time_scale,
            value_scale,
            entries,
            has_forever,
        })
    }

    /// # Errors
    /// Rejects invalid PWL syntax.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        Self::parse(&decode_pwl_text(bytes))
    }

    /// # Errors
    /// Rejects characters outside the native code page.
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        encode_pwl_text(&self.text, false)
    }

    /// # Errors
    /// Reports malformed syntax when translating a legacy whole-table repeat.
    pub fn from_table(text: &str, repeat: bool) -> Result<Self, String> {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        if repeat {
            Self::parse(&explicit_repeat(&text)?)
        } else {
            Self::parse(&text)
        }
    }
}

/// Decodes a standalone PWL text file and normalizes its line endings for editing.
#[must_use]
pub fn decode_pwl_text(bytes: &[u8]) -> Cow<'_, str> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let text = std::str::from_utf8(bytes).map_or_else(
        |_| Cow::Owned(bytes.iter().copied().map(ansi_char).collect()),
        Cow::Borrowed,
    );
    if text.contains('\r') {
        Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        text
    }
}

/// Encodes a standalone PWL text file in the native Windows code page.
///
/// # Errors
/// Rejects text that cannot be represented in native PWL files.
pub fn encode_pwl_text(text: &str, repeat_entire: bool) -> Result<Vec<u8>, String> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = if repeat_entire {
        explicit_repeat(&text)?
    } else {
        Cow::Borrowed(text.as_str())
    };
    encode_line(&text.replace('\n', "\r\n")).map_err(str::to_owned)
}

fn has_forever(tokens: &[Token<'_>]) -> bool {
    tokens
        .iter()
        .any(|token| matches!(token, Token::Word(word) if word.eq_ignore_ascii_case("FOREVER")))
}

fn explicit_repeat(text: &str) -> Result<Cow<'_, str>, String> {
    let mut tokens = Vec::new();
    for line in text.lines() {
        tokenize_line(line, &mut tokens)?;
    }
    if has_forever(&tokens) {
        return Ok(Cow::Borrowed(text));
    }
    let mut body = tokens.as_slice();
    while let [Token::Word(scale), Token::Word(_), rest @ ..] = body {
        if !(scale.eq_ignore_ascii_case("TIME_SCALE_FACTOR")
            || scale.eq_ignore_ascii_case("VALUE_SCALE_FACTOR"))
        {
            break;
        }
        body = rest;
    }
    let Some(token) = body.first() else {
        return Ok(Cow::Borrowed(text));
    };
    let first = match *token {
        Token::Word(word) | Token::File { keyword: word, .. } => word,
    };
    // Both addresses refer to the same input. The first body token gives
    // the insertion point after any scale declarations.
    let offset = first.as_ptr().addr() - text.as_ptr().addr();
    let (header, body) = text.split_at(offset);
    Ok(Cow::Owned(format!(
        "{header}\nREPEAT FOREVER\n{}\nENDREPEAT\n",
        body.trim_end_matches('\n')
    )))
}

/// # Errors
/// Rejects NUL or characters outside Windows-1252.
pub fn encode_line(text: &str) -> Result<Vec<u8>, &'static str> {
    if text.contains('\0') {
        return Err("PWL text cannot contain a NUL character.");
    }
    text.chars()
        .map(ansi_byte)
        .collect::<Option<_>>()
        .ok_or("The text cannot be stored in the native PWL encoding.")
}

const fn separator(c: char) -> bool {
    c.is_whitespace() || matches!(c, '(' | ')' | ',' | '=')
}

fn tokenize_line<'a>(line: &'a str, tokens: &mut Vec<Token<'a>>) -> Result<(), String> {
    let mut rest = line.trim_start();
    if rest.starts_with('*') {
        return Ok(());
    }
    loop {
        rest = rest.trim_start_matches(separator);
        if rest.is_empty() || rest.starts_with(';') {
            return Ok(());
        }
        let end = rest
            .find(|c| separator(c) || c == ';')
            .unwrap_or(rest.len());
        let (word, tail) = rest.split_at(end);
        rest = tail;
        if word.eq_ignore_ascii_case("FILE") {
            let (path, tail) = file_token(rest)?;
            tokens.push(Token::File {
                keyword: word,
                reference: path,
            });
            rest = tail;
        } else {
            tokens.push(Token::Word(word));
        }
    }
}

fn file_token(text: &str) -> Result<(&str, &str), String> {
    let text = text.trim_start_matches(|c: char| c.is_whitespace() || c == '=');
    let (path, rest) = if let Some(quote @ ('"' | '\'')) = text.chars().next() {
        text[1..]
            .split_once(quote)
            .ok_or("unterminated quoted FILE path")?
    } else {
        let end = text
            .find(|c: char| c.is_whitespace() || c == ';')
            .unwrap_or(text.len());
        text.split_at(end)
    };
    if path.is_empty() {
        return Err("missing FILE path".into());
    }
    Ok((path, rest))
}

fn read_entries(tokens: &mut &[Token<'_>], depth: usize) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    while let Some((token, tail)) = tokens.split_first() {
        let token = match *token {
            Token::Word(word) => word,
            Token::File { reference, .. } => {
                entries.push(Entry::File(reference.to_owned()));
                *tokens = tail;
                continue;
            }
        };
        if token.eq_ignore_ascii_case("ENDREPEAT") {
            if depth == 0 {
                return Err("ENDREPEAT has no matching REPEAT".into());
            }
            *tokens = tail;
            return Ok(entries);
        }
        if token.eq_ignore_ascii_case("REPEAT") {
            if depth == 10 {
                return Err("more than ten nested REPEAT blocks".into());
            }
            *tokens = tail;
            let mode = take_word(tokens, "REPEAT mode")?;
            let iterations = if mode.eq_ignore_ascii_case("FOREVER") {
                None
            } else if mode.eq_ignore_ascii_case("FOR") {
                let number = take_word(tokens, "REPEAT FOR count")?;
                let count = number
                    .parse::<i32>()
                    .map_err(|_| format!("invalid repeat count {number:?}"))?;
                match count {
                    -1 => None,
                    0.. => Some(u32::try_from(count).map_err(|_| "invalid repeat count")?),
                    _ => return Err(format!("invalid repeat count {count}")),
                }
            } else {
                return Err(format!("unknown REPEAT mode {mode:?}"));
            };
            entries.push(Entry::Repeat {
                iterations,
                points: read_entries(tokens, depth + 1)?,
            });
        } else {
            entries.push(read_point(tokens)?);
        }
    }
    if depth > 0 {
        return Err("REPEAT has no matching ENDREPEAT".into());
    }
    Ok(entries)
}

fn read_point(tokens: &mut &[Token<'_>]) -> Result<Entry, String> {
    let first = take_word(tokens, "time")?;
    let relative = first.starts_with('+');
    let time = if first == "+" {
        take_number(tokens, "relative time")?
    } else {
        number(first, "time")?
    };
    let value = take_number(tokens, "level")?;
    Ok(Entry::Point {
        time,
        relative,
        value,
    })
}

fn take_word<'a>(tokens: &mut &[Token<'a>], field: &str) -> Result<&'a str, String> {
    let (token, tail) = tokens
        .split_first()
        .ok_or_else(|| format!("missing {field}"))?;
    let Token::Word(word) = *token else {
        return Err(format!("expected {field} before FILE"));
    };
    *tokens = tail;
    Ok(word)
}

fn take_number(tokens: &mut &[Token<'_>], field: &str) -> Result<f64, String> {
    number(take_word(tokens, field)?, field)
}

fn number(token: &str, field: &str) -> Result<f64, String> {
    parse_engineering_number(token)
        .ok()
        .filter(|n| n.is_finite())
        .ok_or_else(|| format!("invalid {field} {token:?}"))
}

/// Parse a FILE data table with at most one pair consumed per line.
/// # Errors
/// Returns the one-based row and invalid field.
pub fn decode_rows(bytes: &[u8]) -> Result<Vec<Entry>, String> {
    let mut points = Vec::new();
    let text = decode_pwl_text(bytes);
    // FUN_016be470 reads one pair per FILE row and resumes the saved
    // program at the directive, so its scales and repeat context still apply.
    let mut lexed = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.split(';').next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with('*') {
            continue;
        }
        lexed.clear();
        // Only the two values and an optional standalone '+' are consumed.
        lexed.extend(
            line.split(separator)
                .filter(|word| !word.is_empty())
                .take(3)
                .map(Token::Word),
        );
        let point = read_point(&mut lexed.as_slice())
            .map_err(|why| format!("line {}: {why}", index + 1))?;
        points.push(point);
    }
    Ok(points)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retain_source_and_references_without_reading_files() -> Result<(), String> {
        let input=b"* \x80\r\nTIME_SCALE_FACTOR=1m\r\nREPEAT FOR 2 (0,0) (+ 1,1) FILE 'unknown path' ENDREPEAT\r\n";
        let document = Document::decode(input)?;
        assert_eq!(document.encode()?, input);
        assert!(
            matches!(document.entries(),[Entry::Repeat{iterations:Some(2),points}] if matches!(&points[..],[Entry::Point{relative:false,..},Entry::Point{relative:true,..},Entry::File(name)] if name=="unknown path"))
        );
        Ok(())
    }
    #[test]
    fn reject_invalid_structure_or_lossy_encoding() {
        for text in [
            "",
            "1",
            "REPEAT FOREVER 0 1",
            "FILE ''",
            "0 1\0",
            "TIME_SCALE_FACTOR=0 0 1",
        ] {
            assert!(Document::parse(text).is_err());
        }
        assert!(
            Document::parse("* Ω\n0 0")
                .and_then(|d| d.encode())
                .is_err()
        );
    }
}
