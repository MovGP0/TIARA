use super::{Card, Deck, Dialect, Line, invalid};
use std::io;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Termination {
    Circuit,
    Macro,
    InlineMacro,
}

/// Ordered fields of an exported simulator deck. Unrecognized statements
/// remain in the body. Raw line endings stay in the underlying source deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sections {
    pub title: String,
    pub dc: Option<String>,
    pub ac: Option<String>,
    pub transient: Option<String>,
    pub statements: Vec<String>,
    pub libraries: Vec<String>,
    pub termination: Termination,
}

impl<D: Dialect> Deck<D> {
    /// Recover leading analysis groups and trailing library references without
    /// treating directives inside subcircuits as top-level selections.
    /// # Errors
    /// Rejects inconsistent framing or a terminator followed by additional
    /// records that cannot be represented in the generated sections.
    pub fn sections(&self) -> io::Result<Sections> {
        self.validate()?;
        let (title, used) = D::read_heading(&self.title.text, &self.body);
        let mut lines = self
            .body
            .get(used..)
            .ok_or_else(|| invalid("Invalid SPICE heading."))?;
        for prefix in D::PREFIX {
            if lines.first().is_some_and(|line| line.text == *prefix) {
                lines = &lines[1..];
            }
        }
        let last = lines
            .iter()
            .rposition(|line| !line.text.trim_ascii().is_empty())
            .ok_or_else(|| invalid("Missing deck contents."))?;
        let termination = if lines[last].text.trim_ascii().eq_ignore_ascii_case(".END") {
            lines = &lines[..last];
            Termination::Circuit
        } else if lines[last].text.trim_ascii().eq_ignore_ascii_case(".ENDS")
            && last + 1 == lines.len()
        {
            lines = &lines[..last];
            Termination::Macro
        } else if lines.iter().any(|line| {
            matches!(Card::parse(&line.text),
            Card::Directive{keyword,..} if keyword.eq_ignore_ascii_case(".END"))
        }) {
            return Err(invalid("Trailing records require the original SPICE deck."));
        } else {
            Termination::InlineMacro
        };
        if let Some((line, rest)) = lines.split_last()
            && line.text.is_empty()
        {
            lines = rest;
        }
        for postfix in D::POSTFIX.iter().rev() {
            if let Some((line, rest)) = lines.split_last()
                && line.text == *postfix
            {
                lines = rest;
            }
        }
        let mut libraries = Vec::new();
        while let Some((line, rest)) = lines.split_last() {
            let Some(path) = line
                .text
                .strip_prefix(D::LIBRARY)
                .and_then(|value| value.strip_prefix(" \""))
                .and_then(|value| value.strip_suffix('"'))
                .filter(|value| !value.is_empty() && !value.contains('"'))
            else {
                break;
            };
            libraries.push(path.to_owned());
            lines = rest;
        }
        libraries.reverse();
        let dc = extract::<D>(&mut lines, ".DC");
        let ac = extract::<D>(&mut lines, ".AC");
        let transient = extract::<D>(&mut lines, ".TRAN");
        let mut statements: Vec<String> = Vec::new();
        for line in lines {
            if line.text.trim_ascii_start().starts_with('+')
                && let Some(previous) = statements.last_mut()
            {
                previous.push('\n');
                previous.push_str(&line.text);
            } else {
                statements.push(line.text.clone());
            }
        }
        Ok(Sections {
            title,
            dc,
            ac,
            transient,
            statements,
            libraries,
            termination,
        })
    }
}

fn extract<D: Dialect>(lines: &mut &[Line], keyword: &str) -> Option<String> {
    let (line, rest) = lines.split_first()?;
    if !line
        .text
        .split_ascii_whitespace()
        .next()?
        .eq_ignore_ascii_case(keyword)
    {
        return None;
    }
    let mut group = line.text.clone();
    *lines = rest;
    while let Some((next, rest)) = lines.split_first() {
        let text = next.text.trim_ascii_start();
        if !text.starts_with('+')
            && !D::OUTPUT_PREFIXES
                .iter()
                .any(|prefix| text.starts_with(prefix))
        {
            break;
        }
        group.push('\n');
        group.push_str(&next.text);
        *lines = rest;
    }
    Some(group)
}
