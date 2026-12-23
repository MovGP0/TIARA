use super::{Point, invalid};
use std::io::{self, Write};
use tiara_formats::windows_1252::{ansi_byte, ansi_char};

const MAGIC: &[u8] = &[255, 216, 255, 219];
const OPEN: u8 = 0xab;
const CLOSE: u8 = 0xbb;
const BOM: &[u8] = b"\xef\xbb\xbf";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tag {
    pub name: String,
    pub fields: Vec<Field>,
    pub children: Vec<Self>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Field {
    Word(String),
    Point(Point),
    Quoted { text: String, utf8: bool },
}

fn legacy(bytes: &[u8]) -> String {
    bytes.iter().copied().map(ansi_char).collect()
}

struct Reader<'a> {
    rest: &'a [u8],
    remaining: usize,
}

impl<'a> Reader<'a> {
    const fn take(&mut self, n: usize) -> &'a [u8] {
        let (token, tail) = self.rest.split_at(n);
        self.rest = tail;
        token
    }

    fn word(&mut self) -> io::Result<String> {
        let n = self
            .rest
            .iter()
            .take_while(|&&b| !b.is_ascii_whitespace() && !matches!(b, OPEN | CLOSE | b'"'))
            .count();
        if n == 0 {
            return Err(invalid("Missing QSCH word"));
        }
        Ok(legacy(self.take(n)))
    }

    fn field(&mut self) -> io::Result<Field> {
        if self.rest.starts_with(b"\"") {
            self.take(1);
            // A UTF-8 BOM itself contains the closing delimiter byte.
            let n = self
                .rest
                .iter()
                .position(|&b| b == b'"')
                .ok_or_else(|| invalid("Unterminated QSCH string"))?;
            let bytes = self.take(n);
            self.take(1);
            return Ok(if let Some(body) = bytes.strip_prefix(BOM) {
                Field::Quoted {
                    text: std::str::from_utf8(body)
                        .map_err(io::Error::other)?
                        .to_owned(),
                    utf8: true,
                }
            } else {
                Field::Quoted {
                    text: legacy(bytes),
                    utf8: false,
                }
            });
        }
        let word = self.word()?;
        if let Some(inner) = word.strip_prefix('(').and_then(|v| v.strip_suffix(')'))
            && let Some((x, y)) = inner.split_once(',')
            && let (Ok(x), Ok(y)) = (x.parse(), y.parse())
        {
            return Ok(Field::Point([x, y]));
        }
        Ok(Field::Word(word))
    }

    fn tag(&mut self, depth: u8) -> io::Result<Tag> {
        if depth >= 64 || self.rest.first() != Some(&OPEN) {
            return Err(invalid("Invalid or deeply nested QSCH tag"));
        }
        self.take(1);
        let mut tag = Tag {
            name: self.word()?,
            fields: vec![],
            children: vec![],
        };
        loop {
            self.rest = self.rest.trim_ascii_start();
            self.remaining = self
                .remaining
                .checked_sub(1)
                .ok_or_else(|| invalid("Too many QSCH fields"))?;
            match self.rest.first() {
                Some(&CLOSE) => {
                    self.take(1);
                    return Ok(tag);
                }
                Some(&OPEN) => tag.children.push(self.tag(depth + 1)?),
                None => return Err(invalid("Unclosed QSCH tag")),
                _ if tag.children.is_empty() => tag.fields.push(self.field()?),
                _ => return Err(invalid("Unexpected field after QSCH child")),
            }
        }
    }
}

pub fn parse(bytes: &[u8]) -> io::Result<Tag> {
    if bytes.len() > 32 * 1024 * 1024 || bytes.contains(&0) {
        return Err(invalid("Expected bounded QSCH data without NUL"));
    }
    let rest = bytes
        .strip_prefix(MAGIC)
        .ok_or_else(|| invalid("Missing QSCH header"))?;
    let mut reader = Reader {
        rest: rest.trim_ascii_start(),
        remaining: 1_000_000,
    };
    let tag = reader.tag(0)?;
    if !reader.rest.trim_ascii().is_empty() {
        return Err(invalid("Trailing QSCH data"));
    }
    Ok(tag)
}

fn ansi(out: &mut Vec<u8>, text: &str) -> io::Result<()> {
    for c in text.chars() {
        out.push(ansi_byte(c).ok_or_else(|| invalid("QSCH field outside Windows-1252"))?);
    }
    Ok(())
}

fn write(out: &mut Vec<u8>, tag: &Tag, depth: u8) -> io::Result<()> {
    if depth >= 64 {
        return Err(invalid("Too many nested QSCH tags"));
    }
    let indent = "  ".repeat(usize::from(depth));
    out.extend(indent.bytes());
    out.push(OPEN);
    ansi(out, &tag.name)?;
    for item in &tag.fields {
        out.push(b' ');
        match item {
            Field::Word(word) => ansi(out, word)?,
            Field::Point([x, y]) => write!(out, "({x},{y})")?,
            Field::Quoted { text, utf8 } => {
                if text.contains(['"', '\r', '\n']) {
                    return Err(invalid("Unrepresentable QSCH string"));
                }
                out.push(b'"');
                if *utf8 {
                    out.extend(BOM);
                    out.extend(text.bytes());
                } else {
                    ansi(out, text)?;
                }
                out.push(b'"');
            }
        }
    }
    if !tag.children.is_empty() {
        out.extend(b"\r\n");
        for child in &tag.children {
            write(out, child, depth + 1)?;
        }
        out.extend(indent.bytes());
    }
    out.extend([CLOSE, b'\r', b'\n']);
    Ok(())
}

pub fn encode(root: &Tag) -> io::Result<Vec<u8>> {
    let mut out = MAGIC.to_vec();
    write(&mut out, root, 0)?;
    Ok(out)
}
