//! Library list syntax. No file access, variable substitution or interpretation.
#![forbid(unsafe_code)]
use std::io::{Error, ErrorKind, Result};

mod stream;
pub use stream::{MAX_CHILD_BYTES, parse_record, visit_body, visit_children};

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
            Some("model" | "symbol" | "footprint") => 2,
            Some("group") if self.at(1).is_some() => 2,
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
    document(input, root, |_, _| {})
}

/// Read a complete document and locate each immediate item in the original UTF-8 bytes.
/// The first span covers the tag. Surrounding whitespace, BOM and comments stay outside spans.
///
/// # Errors
/// Reject malformed, oversized or multiple documents exactly as [`parse`] does.
pub fn parse_document(input: &str, root: &str) -> Result<(Node, Vec<std::ops::Range<usize>>)> {
    if input.len() > MAX_BYTES || input.as_bytes().contains(&0) {
        return Err(invalid("Invalid KiCad file size or NUL byte"));
    }
    let mut spans = Vec::new();
    let node = document(input, root, |start, end| {
        spans.push(input.len() - start..input.len() - end);
    })?;
    Ok((node, spans))
}

fn document(input: &str, root: &str, span: impl FnMut(usize, usize)) -> Result<Node> {
    let mut reader = Reader {
        rest: input.strip_prefix('\u{feff}').unwrap_or(input),
        remaining: MAX_NODES - 1,
    };
    reader.skip();
    reader.rest = reader
        .rest
        .strip_prefix('(')
        .ok_or_else(|| invalid("Expected a KiCad document"))?;
    let result = reader.list(0, span)?;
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
    fn document_spans_keep_comment_and_multibyte_boundaries() -> Result<()> {
        let text = "\u{feff}; μ\r\n(footprint \"Å\" # note\r\n (at 1 2) (descr \"() ; #\")) ; end";
        let (tree, spans) = parse_document(text, "footprint")?;
        assert_eq!(parse(text.as_bytes(), "footprint")?, tree);
        assert_eq!(
            spans
                .into_iter()
                .map(|range| &text[range])
                .collect::<Vec<_>>(),
            ["footprint", "\"Å\"", "(at 1 2)", "(descr \"() ; #\")"]
        );
        for extra in ["\0", "\n(foo)", "\n)"] {
            assert!(parse_document(&format!("{text}\n{extra}"), "footprint").is_err());
        }
        Ok(())
    }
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
