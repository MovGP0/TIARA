use super::invalid;
use std::io::{self, Write};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Form {
    pub keyword: String,
    pub fields: Vec<Field>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Field {
    Identifier(String),
    Integer(String),
    String(String),
    Form(Form),
}

impl Form {
    #[must_use]
    pub fn is(&self, name: &str) -> bool {
        self.keyword.eq_ignore_ascii_case(name)
    }
    pub fn children(&self) -> impl Iterator<Item = &Self> {
        self.fields.iter().filter_map(|f| {
            if let Field::Form(v) = f {
                Some(v)
            } else {
                None
            }
        })
    }
    pub(super) fn one(&self, name: &str) -> io::Result<Option<&Self>> {
        let mut hits = self.children().filter(|f| f.is(name));
        let found = hits.next();
        if hits.next().is_some() {
            return Err(invalid(format!("Duplicate {name} in {}", self.keyword)));
        }
        Ok(found)
    }
    pub(super) fn need(&self, name: &str) -> io::Result<&Self> {
        self.one(name)?
            .ok_or_else(|| invalid(format!("Missing {name} in {}", self.keyword)))
    }
}

fn identifier(s: &str) -> bool {
    let Some(first) = s.as_bytes().first() else {
        return false;
    };
    (first.is_ascii_alphabetic() || (*first == b'&' && s.len() > 1))
        && s.as_bytes()[1..]
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || *c == b'_')
}

struct Reader<'a> {
    rest: &'a str,
    remaining: usize,
}

impl<'a> Reader<'a> {
    fn token(&mut self) -> io::Result<&'a str> {
        let end = self
            .rest
            .find(|c: char| c.is_ascii_whitespace() || matches!(c, '(' | ')' | '"'))
            .unwrap_or(self.rest.len());
        if end == 0 {
            return Err(invalid("Expected EDIF token"));
        }
        let (word, rest) = self.rest.split_at(end);
        self.rest = rest;
        Ok(word)
    }

    fn quoted(&mut self) -> io::Result<String> {
        let (raw, rest) = self.rest[1..]
            .split_once('"')
            .ok_or_else(|| invalid("Unterminated EDIF string"))?;
        self.rest = rest;
        let mut text = String::new();
        let mut pieces = raw.split('%').peekable();
        while let Some(literal) = pieces.next() {
            text.push_str(literal);
            if let Some(numbers) = pieces.next() {
                if numbers.trim().is_empty() {
                    return Err(invalid("Empty EDIF character escape"));
                }
                for number in numbers.split_ascii_whitespace() {
                    let code = number
                        .parse::<u8>()
                        .map_err(|_| invalid("Invalid EDIF character code"))?;
                    text.push(char::from(code));
                }
                if pieces.peek().is_none() {
                    return Err(invalid("Unterminated EDIF character escape"));
                }
            }
        }
        Ok(text)
    }

    fn form(&mut self, depth: u8) -> io::Result<Form> {
        if depth >= 96 {
            return Err(invalid("EDIF nesting limit reached"));
        }
        self.rest = self
            .rest
            .strip_prefix('(')
            .ok_or_else(|| invalid("Expected EDIF list"))?
            .trim_ascii_start();
        let keyword = self.token()?;
        if !identifier(keyword) {
            return Err(invalid("Invalid EDIF keyword"));
        }
        let mut fields = Vec::new();
        loop {
            self.rest = self.rest.trim_ascii_start();
            if let Some(tail) = self.rest.strip_prefix(')') {
                self.rest = tail;
                return Ok(Form {
                    keyword: keyword.to_owned(),
                    fields,
                });
            }
            self.remaining = self
                .remaining
                .checked_sub(1)
                .ok_or_else(|| invalid("EDIF item limit reached"))?;
            fields.push(match self.rest.as_bytes().first() {
                Some(b'(') => Field::Form(self.form(depth + 1)?),
                Some(b'"') => Field::String(self.quoted()?),
                None => return Err(invalid("Unclosed EDIF list")),
                _ => {
                    let word = self.token()?;
                    let digits = word.strip_prefix(['+', '-']).unwrap_or(word);
                    if identifier(word) {
                        Field::Identifier(word.to_owned())
                    } else if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                        Field::Integer(word.to_owned())
                    } else {
                        return Err(invalid(format!("Invalid EDIF token {word}")));
                    }
                }
            });
        }
    }
}

pub fn parse(bytes: &[u8]) -> io::Result<Form> {
    if bytes.len() > 64 * 1024 * 1024 || !bytes.is_ascii() || bytes.contains(&0) {
        return Err(invalid("Expected bounded ASCII EDIF input"));
    }
    let mut reader = Reader {
        rest: std::str::from_utf8(bytes)
            .map_err(io::Error::other)?
            .trim_ascii_start(),
        remaining: 1_000_000,
    };
    let root = reader.form(0)?;
    if !reader.rest.trim_ascii().is_empty() || !root.is("edif") {
        return Err(invalid("Expected one EDIF root"));
    }
    root.name()?;
    for (name, expected) in [
        ("edifVersion", &["2", "0", "0"][..]),
        ("edifLevel", &["0"][..]),
        ("keywordLevel", &["0"][..]),
    ] {
        let parent = if name == "keywordLevel" {
            root.need("keywordMap")?
        } else {
            &root
        };
        let fields = &parent.need(name)?.fields;
        if fields.len() != expected.len()
            || !fields
                .iter()
                .zip(expected)
                .all(|(f, n)| matches!(f,Field::Integer(i) if i==n))
        {
            return Err(invalid(format!("Unsupported EDIF {name}")));
        }
    }
    Ok(root)
}

pub fn string(text: &str) -> io::Result<String> {
    use std::fmt::Write as _;
    let mut out = String::from("\"");
    for c in text.chars() {
        if c == '"' || c == '%' || !c.is_ascii_graphic() && c != ' ' {
            let code = u8::try_from(c)
                .map_err(|_| invalid("EDIF label outside the supported character set"))?;
            write!(out, "% {code} %").map_err(io::Error::other)?;
        } else {
            out.push(c);
        }
    }
    out.push('"');
    Ok(out)
}

pub fn write(form: &Form, out: &mut Vec<u8>, depth: u8) -> io::Result<()> {
    if depth >= 96 || !identifier(&form.keyword) {
        return Err(invalid("Invalid EDIF form"));
    }
    write!(out, "({}", form.keyword)?;
    for item in &form.fields {
        out.push(b' ');
        match item {
            Field::Form(child) => write(child, out, depth + 1)?,
            Field::String(s) => out.extend(string(s)?.bytes()),
            Field::Identifier(s) | Field::Integer(s) => out.extend(s.bytes()),
        }
    }
    out.push(b')');
    Ok(())
}
