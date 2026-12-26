//! Whitespace-delimited cards in an editable source.
//!
//! This view also covers incomplete text and records the
//! original UTF-8 byte range of every token, even on continued lines.
use super::deck::read_line;
use std::ops::Range;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token<'a> {
    pub text: &'a str,
    pub bytes: Range<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record<'a> {
    pub head: Token<'a>,
    pub fields: Vec<Token<'a>>,
}

impl Record<'_> {
    #[must_use]
    pub fn bytes(&self) -> Range<usize> {
        self.head.bytes.start..self.fields.last().unwrap_or(&self.head).bytes.end
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Source<'a> {
    pub title: Token<'a>,
    pub records: Vec<Record<'a>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Problem {
    pub bytes: Range<usize>,
    pub message: &'static str,
}

fn fields(mut text: &str, mut start: usize, digital: bool) -> impl Iterator<Item = Token<'_>> {
    std::iter::from_fn(move || {
        let trimmed = text.trim_ascii_start();
        start += text.len() - trimmed.len();
        if trimmed.is_empty() || trimmed.starts_with(';') {
            return None;
        }
        let len = trimmed
            .find(|c: char| c.is_ascii_whitespace() || c == ';')
            .unwrap_or(trimmed.len());
        let (word, rest) = trimmed.split_at(len);
        text = rest;
        if word.starts_with('$') && !(digital && word.to_ascii_uppercase().starts_with("$G_")) {
            return None;
        }
        let bytes = start..start + len;
        start += len;
        Some(Token { text: word, bytes })
    })
}

/// Split punctuation on a physical token without losing original offsets.
/// Used for model assignments and waveform argument lists.
pub fn parts<'a>(token: &Token<'a>) -> impl Iterator<Item = Token<'a>> {
    let mut text = token.text;
    let mut offset = token.bytes.start;
    std::iter::from_fn(move || {
        if text.is_empty() {
            return None;
        }
        let size = text.find(['(', ')', ',', '=']).unwrap_or(text.len()).max(1);
        let (word, rest) = text.split_at(size);
        text = rest;
        let start = offset;
        offset += size;
        Some(Token {
            text: word,
            bytes: start..offset,
        })
    })
}

/// The first physical line is the title. Blank lines and whole comments may
/// separate a statement from its continuation.
///
/// This view only supports unquoted fields separated by whitespace.
/// The consumer must validate
/// their meaning, including the circuit terminator and argument counts.
///
/// # Errors
/// Reject NUL, missing title, empty or orphan continuations and oversized input.
pub fn scan(source: &str) -> Result<Source<'_>, Problem> {
    scan_cards(source, false)
}

/// Read digital cards with `PSpice` global supply names such as `$G_DPWR`.
/// Other dollar-prefixed words continue to introduce inline comments.
///
/// # Errors
/// Returns the same source diagnostics as [`scan`].
pub fn scan_digital(source: &str) -> Result<Source<'_>, Problem> {
    scan_cards(source, true)
}

fn scan_cards(source: &str, digital: bool) -> Result<Source<'_>, Problem> {
    if source.len() > 8 * 1024 * 1024 {
        return Err(Problem {
            bytes: 0..0,
            message: "SPICE source exceeds 8 MiB.",
        });
    }
    if let Some(i) = source.find('\0') {
        return Err(Problem {
            bytes: i..i + 1,
            message: "Unexpected NUL in SPICE source.",
        });
    }
    let mut rest = source.strip_prefix('\u{feff}').unwrap_or(source);
    let offset = source.len() - rest.len();
    let (text, _) = read_line(&mut rest).ok_or(Problem {
        bytes: offset..offset,
        message: "Missing SPICE title line.",
    })?;
    let title = Token {
        text,
        bytes: offset..offset + text.len(),
    };
    let mut records: Vec<Record<'_>> = Vec::new();
    let mut remaining = 1_000_000usize;
    while !rest.is_empty() {
        let offset = source.len() - rest.len();
        let Some((line, _)) = read_line(&mut rest) else {
            break;
        };
        let trimmed = line.trim_ascii_start();
        if trimmed.is_empty() || trimmed.starts_with(['*', ';', '$']) {
            continue;
        }
        let start = offset + line.len() - trimmed.len();
        let continuation = trimmed.starts_with('+');
        let skip = usize::from(continuation);
        let mut words = fields(&trimmed[skip..], start + skip, digital);
        let record = if continuation {
            let record = records.last_mut().ok_or(Problem {
                bytes: start..start + 1,
                message: "Orphan continuation.",
            })?;
            let first = words.next().ok_or(Problem {
                bytes: start..start + 1,
                message: "Empty continuation.",
            })?;
            record.fields.push(first);
            record
        } else {
            let Some(head) = words.next() else {
                continue;
            };
            records.push_mut(Record {
                head,
                fields: Vec::new(),
            })
        };
        let limit = || Problem {
            bytes: record.head.bytes.clone(),
            message: "Too many SPICE fields.",
        };
        remaining = remaining.checked_sub(1).ok_or_else(limit)?;
        for word in words {
            remaining = remaining.checked_sub(1).ok_or_else(limit)?;
            record.fields.push(word);
        }
    }
    Ok(Source { title, records })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn digital_power_tokens_do_not_change_analog_comment_rules() {
        let text = "Gate\nU1 INV $G_DPWR $g_dgnd in out delay IO_STD $ ignored";
        assert_eq!(scan(text).unwrap().records[0].fields.len(), 1);
        let digital = scan_digital(text).unwrap();
        let fields = &digital.records[0].fields;
        assert_eq!(fields.len(), 7);
        assert_eq!(&text[fields[2].bytes.clone()], "$g_dgnd");
    }

    #[test]
    fn original_byte_ranges_survive_comments_continuations_and_bom() {
        let source = "Divider 😀\r\n* Ω note\nV1 1 0 DC 10\rR1 1 2 1k\nR2 2 0\r\n+ 3k\n.OP\n.END\n";
        let deck = scan(source).unwrap();
        assert_eq!(source.len(), 69);
        assert_eq!(deck.records.len(), 5);
        let r = &deck.records[2];
        assert_eq!(&source[r.bytes()], "R2 2 0\r\n+ 3k");
        assert_eq!(r.fields[2].bytes, 57..59);
        assert_eq!(source[..57].encode_utf16().count(), 54);
        let marked = format!("\u{feff}{source}");
        let deck = scan(&marked).unwrap();
        assert_eq!(deck.title.text, "Divider 😀");
        assert_eq!(deck.records[2].fields[2].bytes, 60..62);
        for record in deck.records {
            for token in std::iter::once(record.head).chain(record.fields) {
                assert_eq!(&marked[token.bytes], token.text);
            }
        }
    }
    #[test]
    fn comments_end_at_their_physical_line() {
        let source =
            "Title\nR1 a$1\t0; trailing Ω\r\n$ note\n* another\n\n \t+1K $ trailing\n.END ; final";
        let deck = scan(source).unwrap();
        let r = &deck.records[0];
        assert_eq!(
            r.fields.iter().map(|t| t.text).collect::<Vec<_>>(),
            ["a$1", "0", "1K"]
        );
        assert_eq!(&source[r.fields[2].bytes.clone()], "1K");
        assert!(deck.records[1].fields.is_empty());
        for text in ["", "t\n+ bad", "t\nR1 1 2\n+ ; empty", "t\nR1 1 \0 2"] {
            assert!(scan(text).is_err(), "{text:?}");
        }
    }
}
