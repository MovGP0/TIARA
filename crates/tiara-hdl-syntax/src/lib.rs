//! Borrowed tokens for HDL interface readers. Includes and macros are never evaluated.
#![forbid(unsafe_code)]
use std::io::{Error, ErrorKind, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Vhdl,
    Verilog,
}

#[must_use]
pub fn invalid(message: &'static str) -> Error {
    Error::new(ErrorKind::InvalidData, message)
}

fn quoted(s: &str, vhdl: bool) -> Result<usize> {
    let mut chars = s.char_indices().skip(1).peekable();
    while let Some((pos, c)) = chars.next() {
        match c {
            '\\' if !vhdl => {
                chars.next();
            }
            '"' if vhdl && chars.next_if(|(_, ch)| *ch == '"').is_some() => {}
            '"' => return Ok(pos + 1),
            _ => {}
        }
    }
    Err(invalid("Unterminated HDL string"))
}

fn token_len(s: &str, vhdl: bool) -> Result<usize> {
    match s.as_bytes()[0] {
        b'"' => quoted(s, vhdl),
        b'\\' if vhdl => s[1..]
            .find('\\')
            .map(|i| i + 2)
            .ok_or_else(|| invalid("Unterminated extended identifier")),
        b'\\' => Ok(s.find(char::is_whitespace).unwrap_or(s.len())),
        b'\'' if vhdl && s.as_bytes().get(2) == Some(&b'\'') => Ok(3),
        b'\x60' if !vhdl => Ok(1 + s[1..]
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
            .count()),
        b if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$') => Ok(s
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$'))
            .count()),
        _ => Ok(s.chars().next().map_or(0, char::len_utf8)),
    }
}

/// # Errors
/// Rejects binary input and unfinished comments, quoted strings or escaped names.
pub fn tokens(source: &str, language: Language) -> Result<Vec<&str>> {
    tokens_located(source, language).map_err(|(_, error)| error)
}

/// Tokenize as in [`tokens`] and retain the failing token's source offset.
///
/// # Errors
/// Returns the byte index of the first invalid character or opening delimiter
/// together with the lexical error. The index is a UTF-8 character boundary.
pub fn tokens_located(
    source: &str,
    language: Language,
) -> std::result::Result<Vec<&str>, (usize, Error)> {
    if let Some(index) = source.find('\0') {
        return Err((index, invalid("Binary HDL input")));
    }
    let vhdl = language == Language::Vhdl;
    let mut s = source.trim_start_matches('\u{feff}').trim_start();
    let mut result = Vec::new();
    while !s.is_empty() {
        if s.starts_with(if vhdl { "--" } else { "//" }) {
            s = s.trim_start_matches(|c| c != '\n' && c != '\r');
        } else if let Some(comment) = s.strip_prefix("/*") {
            s = comment
                .split_once("*/")
                .ok_or_else(|| (source.len() - s.len(), invalid("Unterminated HDL comment")))?
                .1;
        } else {
            let len = token_len(s, vhdl).map_err(|error| (source.len() - s.len(), error))?;
            let (word, rest) = s.split_at(len);
            result.push(word);
            s = rest;
        }
        s = s.trim_start();
    }
    Ok(result)
}

/// # Errors
/// Requires a nonempty identifier, including the language's escaped syntax.
pub fn identifier<'a>(word: Option<&&'a str>, language: Language) -> Result<&'a str> {
    let name = *word.ok_or_else(|| invalid("Missing HDL name"))?;
    let basic = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && (language == Language::Verilog || !name.contains('$'));
    if basic
        || (name.starts_with('\\') && name.len() > if language == Language::Vhdl { 2 } else { 1 })
    {
        Ok(name)
    } else {
        Err(invalid("Invalid HDL name"))
    }
}

/// # Errors
/// Requires a parenthesized group. Returns its contents and the tokens after it.
pub fn group<'a, 's>(words: &'a [&'s str]) -> Result<(&'a [&'s str], &'a [&'s str])> {
    let body = words
        .strip_prefix(&["("])
        .ok_or_else(|| invalid("Expected '('"))?;
    let mut depth = 0;
    for (i, w) in body.iter().enumerate() {
        match *w {
            "(" => depth += 1,
            ")" if depth == 0 => return Ok((&body[..i], &body[i + 1..])),
            ")" => depth -= 1,
            _ => {}
        }
    }
    Err(invalid("Unclosed HDL declaration"))
}

/// # Errors
/// Splits only at the outer level and rejects unbalanced delimiters.
pub fn fields<'a, 's>(words: &'a [&'s str], sep: &str) -> Result<Vec<&'a [&'s str]>> {
    let mut start = 0;
    let mut result = Vec::new();
    let mut stack = Vec::new();
    for (i, &w) in words.iter().enumerate() {
        match w {
            "(" => stack.push(")"),
            "[" => stack.push("]"),
            "{" => stack.push("}"),
            ")" | "]" | "}" if stack.pop() != Some(w) => {
                return Err(invalid("Mismatched HDL delimiter"));
            }
            _ if stack.is_empty() && w == sep => {
                result.push(&words[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    if !stack.is_empty() {
        return Err(invalid("Unclosed HDL delimiter"));
    }
    if !words.is_empty() {
        result.push(&words[start..]);
    }
    Ok(result)
}
