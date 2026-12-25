//! Scalar .OPTIONS entries with original spelling, order and UTF-8 byte ranges.
//! Dialect-specific option names, units and defaults belong to the consumer.
use super::source::{Problem, Record, Token, parts};

/// A bare flag or a name followed by an equals sign and a scalar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry<'a> {
    pub name: Token<'a>,
    pub value: Option<Token<'a>>,
}

fn invalid(field: &Token<'_>, message: &'static str) -> Problem {
    Problem {
        bytes: field.bytes.clone(),
        message,
    }
}

fn name(text: &str) -> bool {
    text.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

// Keep opaque numeric suffixes for the caller. Refuse expression syntax
// rather than splitting a complex value and mistaking its terms for flags.
fn scalar(text: &str) -> bool {
    if name(text) {
        return true;
    }
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    unsigned
        .as_bytes()
        .first()
        .is_some_and(|b| b.is_ascii_digit() || *b == b'.')
        && unsigned.bytes().enumerate().all(|(i, b)| {
            b.is_ascii_alphanumeric()
                || b == b'.'
                || (i > 0
                    && matches!(b, b'+' | b'-')
                    && matches!(unsigned.as_bytes()[i - 1], b'e' | b'E'))
        })
}

/// Read a single .OPTIONS card. Duplicates are retained in source order.
/// Whitespace or a single comma separates entries. An empty card is valid.
///
/// # Errors
/// Returns the source range of an unexpected field, missing value, malformed
/// separator or unsupported quoted, grouped or expression value.
pub fn parse<'a>(card: &Record<'a>) -> Result<Vec<Entry<'a>>, Problem> {
    if !card.head.text.eq_ignore_ascii_case(".OPTIONS") {
        return Err(invalid(&card.head, "Expected .OPTIONS."));
    }
    let mut tokens = card.fields.iter().flat_map(parts).peekable();
    let mut result = Vec::new();
    while let Some(key) = tokens.next() {
        if !name(key.text) {
            return Err(invalid(&key, "Expected a SPICE option name."));
        }
        let value = if let Some(eq) = tokens.next_if(|t| t.text == "=") {
            let t = tokens
                .next()
                .ok_or_else(|| invalid(&eq, "Missing option value."))?;
            if !scalar(t.text) {
                return Err(invalid(&t, "Expected an unquoted scalar option value."));
            }
            Some(t)
        } else {
            None
        };
        result.push(Entry { name: key, value });
        if let Some(comma) = tokens.next_if(|t| t.text == ",")
            && tokens.peek().is_none()
        {
            return Err(invalid(&comma, "Expected an option after the comma."));
        }
    }
    Ok(result)
}
