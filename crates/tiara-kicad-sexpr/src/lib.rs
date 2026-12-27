//! Library list syntax. No file access, variable substitution or interpretation.
#![forbid(unsafe_code)]
use std::io::{Error, ErrorKind, Result};

mod stream;
pub use stream::{MAX_CHILD_BYTES, parse_record, visit_children};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Atom(String),
    List(Vec<Self>),
}

#[must_use]
pub fn invalid(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::InvalidData, message.into())
}

impl Node {
    #[must_use]
    pub fn items(&self) -> &[Self] {
        match self {
            Self::List(nodes) => nodes,
            Self::Atom(_) => &[],
        }
    }
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Atom(value) => Some(value),
            Self::List(_) => None,
        }
    }
    #[must_use]
    pub fn at(&self, index: usize) -> Option<&str> {
        self.items().get(index)?.text()
    }
    /// # Errors
    /// The indexed token must exist and be an atom.
    pub fn require(&self, index: usize) -> Result<&str> {
        self.at(index).ok_or_else(|| {
            invalid(format!(
                "Expected field {index} in {}",
                self.at(0).unwrap_or("list")
            ))
        })
    }
    /// # Errors
    /// Rejects missing or non-finite numeric fields.
    pub fn number(&self, index: usize) -> Result<f64> {
        self.require(index)?
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .ok_or_else(|| invalid("Invalid numeric field"))
    }
    pub fn children<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a Self> {
        self.items()
            .iter()
            .skip(1)
            .filter(move |n| n.at(0) == Some(key))
    }
    #[must_use]
    pub fn child(&self, key: &str) -> Option<&Self> {
        self.items().iter().skip(1).find(|n| n.at(0) == Some(key))
    }
    #[must_use]
    pub fn value(&self, key: &str) -> Option<&str> {
        self.child(key)?.at(1)
    }
    /// # Errors
    /// A named child must exist.
    pub fn need(&self, key: &str) -> Result<&Self> {
        self.child(key)
            .ok_or_else(|| invalid(format!("Missing {key}")))
    }
    /// # Errors
    /// Accepts bare flags, empty lists and explicit yes/no settings.
    pub fn flag(&self, key: &str, default: bool) -> Result<bool> {
        // The first atom after a symbol or model token is a name, even
        // when the user has named the symbol "in_bom" or the file "hide".
        let start = match self.at(0) {
            Some("model" | "symbol") => 2,
            Some("pin") => 3,
            _ => 1,
        };
        let mut flags = self
            .items()
            .iter()
            .skip(start)
            .filter(|n| n.text() == Some(key) || n.at(0) == Some(key));
        let Some(n) = flags.next() else {
            return Ok(default);
        };
        if flags.next().is_some() {
            return Err(invalid(format!("Duplicate {key} flag")));
        }
        match n.items() {
            [] | [_] => Ok(true),
            [_, value] if value.text() == Some("no") => Ok(false),
            [_, value] if value.text() == Some("yes") => Ok(true),
            _ => Err(invalid(format!("Invalid {key} flag"))),
        }
    }
}

struct Reader<'a> {
    rest: &'a str,
    remaining: usize,
}
impl Reader<'_> {
    fn skip(&mut self) {
        loop {
            self.rest = self.rest.trim_start();
            if !self.rest.starts_with(['#', ';']) {
                break;
            }
            self.rest = self.rest.split_once('\n').map_or("", |(_, rest)| rest);
        }
    }
    fn quoted(&mut self) -> Result<Node> {
        let mut out = String::new();
        let mut chars = self.rest[1..].chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => {
                    self.rest = chars.as_str();
                    return Ok(Node::Atom(out));
                }
                '\\' => match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some(c @ ('"' | '\\')) => out.push(c),
                    Some(c) => {
                        out.push('\\');
                        out.push(c);
                    }
                    None => break,
                },
                c => out.push(c),
            }
        }
        // A streaming reader can retry this token after receiving more input.
        self.rest = "";
        Err(invalid("Unclosed string"))
    }
    fn list(&mut self, depth: u8, mut span: impl FnMut(usize, usize)) -> Result<Node> {
        let mut list = Vec::new();
        loop {
            self.skip();
            if let Some(tail) = self.rest.strip_prefix(')') {
                self.rest = tail;
                return Ok(Node::List(list));
            }
            let start = self.rest.len();
            list.push(self.read(depth + 1)?);
            span(start, self.rest.len());
        }
    }
    fn read(&mut self, depth: u8) -> Result<Node> {
        if depth > 64 || self.remaining == 0 {
            return Err(invalid("KiCad expression exceeds structural limits"));
        }
        self.remaining -= 1;
        if let Some(after) = self.rest.strip_prefix('(') {
            self.rest = after;
            return self.list(depth, |_, _| {});
        }
        if self.rest.starts_with('"') {
            return self.quoted();
        }
        let end = self
            .rest
            .find(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | '"'))
            .unwrap_or(self.rest.len());
        if end == 0 {
            return Err(invalid("Expected token or closing parenthesis"));
        }
        let (atom, rest) = self.rest.split_at(end);
        self.rest = rest;
        Ok(Node::Atom(atom.into()))
    }
}

pub const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_NODES: usize = 12_000_000;

/// # Errors
/// Requires one UTF-8 expression with the expected root and bounded nesting.
pub fn parse(bytes: &[u8], root: &str) -> Result<Node> {
    if bytes.len() > MAX_BYTES || bytes.contains(&0) {
        return Err(invalid("Invalid KiCad file size or NUL byte"));
    }
    let input = std::str::from_utf8(bytes).map_err(|_| invalid("Expected UTF-8"))?;
    let mut reader = Reader {
        rest: input.strip_prefix('\u{feff}').unwrap_or(input),
        remaining: MAX_NODES,
    };
    reader.skip();
    let result = reader.read(0)?;
    reader.skip();
    if result.at(0) != Some(root) || !reader.rest.is_empty() {
        return Err(invalid(format!("Expected a single {root} document")));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strings_comments_and_bounds() -> Result<()> {
        let n = parse(
            b"; heading\n(doc (name \"a (b) \\\"c\\\" \\\\ \\n\") (hide yes))",
            "doc",
        )?;
        assert_eq!(n.value("name"), Some("a (b) \"c\" \\ \n"));
        assert!(n.flag("hide", false)?);
        assert!(!parse(b"(model hide)", "model")?.flag("hide", false)?);
        assert!(parse(b"(model hide hide)", "model")?.flag("hide", false)?);
        for bad in [
            "(doc (",
            "(doc)(doc)",
            "(other)",
            "(doc \"x)",
            "(doc \0)",
            "(doc))",
            &"(".repeat(80),
        ] {
            assert!(parse(bad.as_bytes(), "doc").is_err());
        }
        Ok(())
    }
}
