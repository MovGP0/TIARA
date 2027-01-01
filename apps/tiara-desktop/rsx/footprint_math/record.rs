//! Preserve unknown `KiCad` fields and comments during local form edits.
//! Offsets are measured in UTF-16 code units for the DOM selection API.
use super::encode;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Deserialize, Serialize)]
pub struct Token {
    pub start: usize,
    pub end: usize,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<Self>>,
}

impl Token {
    pub fn children(&self) -> &[Self] {
        self.items.as_deref().unwrap_or_default()
    }

    pub fn tag(&self) -> Option<&str> {
        self.children().first().map(|token| token.value.as_str())
    }

    pub fn find(&self, path: &[Key]) -> Option<&Self> {
        path.iter().try_fold(self, |parent, key| match key {
            Key::Index(index) => parent.children().get(*index),
            Key::Name(name) => parent
                .children()
                .iter()
                .find(|token| token.tag() == Some(name)),
        })
    }

    pub fn read(&self, path: &[Key]) -> &str {
        self.find(path).map_or("", |token| token.value.as_str())
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Key {
    Index(usize),
    Name(String),
}

impl From<usize> for Key {
    fn from(index: usize) -> Self {
        Self::Index(index)
    }
}
impl From<&str> for Key {
    fn from(name: &str) -> Self {
        Self::Name(name.into())
    }
}

const fn space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

fn quote(
    input: &mut std::iter::Peekable<std::str::Chars<'_>>,
    offset: &mut usize,
) -> Option<String> {
    let mut value = String::new();
    loop {
        let c = input.next()?;
        *offset += c.len_utf16();
        match c {
            '"' => return Some(value),
            '\\' => {
                let escaped = input.next()?;
                *offset += escaped.len_utf16();
                match escaped {
                    'n' => value.push('\n'),
                    'r' => value.push('\r'),
                    't' => value.push('\t'),
                    other => {
                        if !matches!(other, '"' | '\\') {
                            value.push('\\');
                        }
                        value.push(other);
                    }
                }
            }
            other => value.push(other),
        }
    }
}

pub(super) fn parse(text: &str) -> Option<Token> {
    let mut stack: Vec<Token> = Vec::new();
    let mut root = None;
    let mut input = text.chars().peekable();
    let mut offset = 0;
    while let Some(first) = input.next() {
        let start = offset;
        offset += first.len_utf16();
        if space(first) {
            continue;
        }
        if first == ';' {
            for c in input.by_ref().take_while(|c| *c != '\n') {
                offset += c.len_utf16();
            }
            offset += 1;
            continue;
        }
        let node = match first {
            ')' => {
                let mut node = stack.pop()?;
                node.end = offset;
                node
            }
            '(' => {
                // Keep nesting bounded even for malformed, unvalidated drafts.
                if stack.len() >= 512 {
                    return None;
                }
                stack.push(Token {
                    start,
                    end: offset,
                    value: "(".into(),
                    items: Some(Vec::new()),
                });
                continue;
            }
            _ => {
                let value = if first == '"' {
                    quote(&mut input, &mut offset)?
                } else {
                    let mut value = String::from(first);
                    while let Some(c) =
                        input.next_if(|c| !space(*c) && !matches!(*c, '(' | ')' | ';' | '"'))
                    {
                        offset += c.len_utf16();
                        value.push(c);
                    }
                    value
                };
                Token {
                    start,
                    end: offset,
                    value,
                    items: None,
                }
            }
        };
        if let Some(parent) = stack.last_mut() {
            parent.items.as_mut()?.push(node);
        } else if root.replace(node).is_some() {
            return None;
        }
    }
    if stack.is_empty() { root } else { None }
}

#[wasm_bindgen]
pub fn parse_footprint_record(text: &str) -> Result<Option<String>, JsError> {
    parse(text).as_ref().map(encode).transpose()
}

fn splice(text: &str, start: usize, end: usize, replacement: &str) -> String {
    let units: Vec<_> = text
        .encode_utf16()
        .take(start)
        .chain(replacement.encode_utf16())
        .chain(text.encode_utf16().skip(end))
        .collect();
    String::from_utf16_lossy(&units)
}

fn name(key: Option<&Key>) -> &str {
    match key {
        Some(Key::Name(tag)) => tag,
        _ => "undefined",
    }
}

fn tuple(index: usize, path: &[Key], parent: Option<&Token>, replacement: &str) -> String {
    let tag = name(path.last());
    let fill = if tag == "size"
        || path
            .iter()
            .any(|key| matches!(key,Key::Name(s) if s=="scale"))
    {
        "1"
    } else {
        "0"
    };
    let count = parent
        .and_then(|node| node.items.as_ref())
        .map_or(1, Vec::len);
    let mut parts = vec![fill; index.saturating_sub(count)];
    parts.push(replacement);
    if parent.is_some() {
        return parts.join(" ");
    }
    let arity = match tag {
        "xyz" => 3,
        "at" | "offset" | "size" => 2,
        _ => index,
    };
    if parts.len() < arity {
        parts.resize(arity, fill);
    }
    format!("({tag} {})", parts.join(" "))
}

#[wasm_bindgen]
pub fn edit_footprint_record(
    text: &str,
    keys: &str,
    replacement: &str,
    append: bool,
) -> Result<String, JsError> {
    let Some(root) = parse(text) else {
        return Ok(text.to_owned());
    };
    let keys: Vec<Key> = serde_json::from_str(keys)?;
    let mut path = keys.as_slice();
    let mut next = replacement.to_owned();
    if append {
        if let Some(parent) = root.find(path) {
            let at = parent.end.saturating_sub(1);
            return Ok(splice(text, at, at, &format!(" {next}")));
        }
        next = format!("({} {next})", name(path.last()));
    }
    loop {
        if let Some(original) = root.find(path) {
            return Ok(splice(text, original.start, original.end, &next));
        }
        let Some((last, prefix)) = path.split_last() else {
            return Ok(text.to_owned());
        };
        let parent = root.find(prefix);
        if let Key::Index(index) = last {
            next = tuple(*index, prefix, parent, &next);
        } else if parent.is_none() {
            next = format!("({} {next})", name(prefix.last()));
        }
        if let Some(parent) = parent {
            let at = parent.end.saturating_sub(1);
            return Ok(splice(text, at, at, &format!(" {next}")));
        }
        path = prefix;
    }
}
