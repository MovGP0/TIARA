//! Typed formatted text from the `CSysTextDlg` template handlers and `FUN_01D166E0`.
//! Handlers: `FUN_01469770`, `FUN_014697B0`, `FUN_014697F0`, `FUN_01469830`.

use std::fmt;

use crate::equation_style::EquationStyle;
use serde::{Deserialize, Serialize};

/// Explicit adapter limits, not recovered native limits.
pub const MAX_SOURCE_BYTES: usize = 65_536;
pub const MAX_NESTING: usize = 64;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextFormat {
    #[default]
    Plain,
    Tina,
}

impl TextFormat {
    #[must_use]
    pub const fn is_plain(&self) -> bool {
        matches!(self, Self::Plain)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EquationText {
    pub lines: Vec<Vec<EquationNode>>,
    pub fraction_distance: f64,
    pub line_height: f64,
    pub exponent_size: f64,
    pub exponent_overlap: f64,
    pub index_size: f64,
    pub index_overlap: f64,
    pub special_overlap: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum EquationNode {
    Text {
        value: String,
    },
    Fraction {
        numerator: Vec<Self>,
        denominator: Vec<Self>,
    },
    Exponent {
        base: Vec<Self>,
        exponent: Vec<Self>,
    },
    Index {
        base: Vec<Self>,
        index: Vec<Self>,
    },
    Overlay {
        base: Vec<Self>,
        accent: Vec<Self>,
    },
    Symbol {
        content: Vec<Self>,
    },
    Anchor {
        caption: Vec<Self>,
        destination: String,
    },
}

impl EquationText {
    /// Check whether this parsed text contains an anchor with the given stored destination.
    #[must_use]
    pub fn contains_anchor(&self, destination: &str) -> bool {
        self.lines
            .iter()
            .any(|nodes| contains_anchor(nodes, destination))
    }

    /// Source fragments which inherit the Symbol font, with one-based line numbers.
    /// An empty Symbol scope still requires the installed font.
    #[must_use]
    pub fn symbol_sources(&self) -> Option<Vec<(usize, &str)>> {
        let mut sources = Vec::new();
        let mut found = false;
        for (line, nodes) in self.lines.iter().enumerate() {
            collect_symbols(nodes, false, line + 1, &mut found, &mut sources);
        }
        found.then_some(sources)
    }
}

fn collect_symbols<'a>(
    nodes: &'a [EquationNode],
    symbol: bool,
    line: usize,
    found: &mut bool,
    sources: &mut Vec<(usize, &'a str)>,
) {
    for node in nodes {
        let pair = match node {
            EquationNode::Text { value } => {
                if symbol {
                    sources.push((line, value.as_str()));
                }
                continue;
            }
            EquationNode::Symbol { content } => {
                *found = true;
                collect_symbols(content, true, line, found, sources);
                continue;
            }
            EquationNode::Anchor { caption, .. } => {
                collect_symbols(caption, symbol, line, found, sources);
                continue;
            }
            EquationNode::Fraction {
                numerator,
                denominator,
            } => (numerator, denominator),
            EquationNode::Exponent { base, exponent } => (base, exponent),
            EquationNode::Index { base, index } => (base, index),
            EquationNode::Overlay { base, accent } => (base, accent),
        };
        collect_symbols(pair.0, symbol, line, found, sources);
        collect_symbols(pair.1, symbol, line, found, sources);
    }
}

fn contains_anchor(nodes: &[EquationNode], target: &str) -> bool {
    nodes.iter().any(|node| match node {
        EquationNode::Text { .. } => false,
        EquationNode::Anchor {
            caption,
            destination,
        } => destination == target || contains_anchor(caption, target),
        EquationNode::Symbol { content } => contains_anchor(content, target),
        EquationNode::Fraction {
            numerator,
            denominator,
        } => contains_anchor(numerator, target) || contains_anchor(denominator, target),
        EquationNode::Exponent { base, exponent } => {
            contains_anchor(base, target) || contains_anchor(exponent, target)
        }
        EquationNode::Index { base, index } => {
            contains_anchor(base, target) || contains_anchor(index, target)
        }
        EquationNode::Overlay { base, accent } => {
            contains_anchor(base, target) || contains_anchor(accent, target)
        }
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for TextError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Formatted text, line {}: {}",
            self.line, self.message
        )
    }
}

impl std::error::Error for TextError {}

/// # Errors
/// Refuses malformed, unsupported or over-limit formatted source.
pub fn parse(source: &str) -> Result<EquationText, TextError> {
    interpret(source, TextFormat::Tina)
}

/// Interpret only explicitly formatted source; plain legacy source stays literal.
/// # Errors
/// Refuses invalid input and unsupported formatted commands.
pub fn interpret(source: &str, format: TextFormat) -> Result<EquationText, TextError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(error(1, "Source exceeds 65,536 UTF-8 bytes."));
    }
    let normalized = source.replace("\r\n", "\n").replace('\r', "\n");
    let mut rows: Vec<_> = if normalized.is_empty() {
        Vec::new()
    } else {
        normalized.split('\n').collect()
    };
    if rows.last() == Some(&"") {
        rows.pop();
    }
    let lines = rows
        .into_iter()
        .enumerate()
        .map(|(line, row)| {
            if row.chars().any(|value| value.is_control() && value != '\t') {
                return Err(error(
                    line + 1,
                    "Source contains an unsupported control character.",
                ));
            }
            match format {
                TextFormat::Tina => parse_row(row, 0, line + 1),
                TextFormat::Plain => {
                    let mut nodes = Vec::new();
                    push_text(&mut nodes, row);
                    Ok(nodes)
                }
            }
        })
        .collect::<Result<_, _>>()?;
    let style = EquationStyle::default();
    Ok(EquationText {
        lines,
        fraction_distance: style.ratios.fraction_distance,
        line_height: style.line_height,
        exponent_size: style.ratios.exponent_size,
        exponent_overlap: style.ratios.exponent_overlap,
        index_size: style.ratios.index_size,
        index_overlap: style.ratios.index_overlap,
        special_overlap: style.ratios.special_overlap,
    })
}

fn error(line: usize, message: impl Into<String>) -> TextError {
    TextError {
        line,
        message: message.into(),
    }
}

fn parse_row(source: &str, nesting: usize, line: usize) -> Result<Vec<EquationNode>, TextError> {
    let mut nodes = Vec::new();
    let mut text_start = 0;
    let mut index = 0;
    while index < source.len() {
        let remaining = &source[index..];
        if remaining.starts_with("\\f(")
            || remaining.starts_with("\\e(")
            || remaining.starts_with("\\i(")
            || remaining.starts_with("\\o(")
            || remaining.starts_with("\\s(")
            || remaining.starts_with("\\a(")
        {
            if nesting >= MAX_NESTING {
                return Err(error(line, "Formatted text nesting exceeds 64 levels."));
            }
            push_text(&mut nodes, &source[text_start..index]);
            let (node, closing) = parse_command(source, index, nesting, line)?;
            nodes.push(node);
            index = closing + 1;
            text_start = index;
            continue;
        }
        if let Some(command) = remaining.strip_prefix('\\') {
            let mut characters = command.chars();
            let name = characters.next();
            if characters.next() == Some('(') {
                return Err(error(
                    line,
                    format!("Command \\{} is not supported yet.", name.unwrap_or(' ')),
                ));
            }
        }
        index += remaining.chars().next().map_or(1, char::len_utf8);
    }
    push_text(&mut nodes, &source[text_start..]);
    Ok(nodes)
}

fn parse_command(
    source: &str,
    index: usize,
    nesting: usize,
    line: usize,
) -> Result<(EquationNode, usize), TextError> {
    let command = source.as_bytes()[index + 1];
    let name = match command {
        b'f' => "Fraction",
        b'e' => "Exponent",
        b'i' => "Index",
        b'o' => "Overlay",
        b'a' => "Anchor",
        _ => "Symbol",
    };
    let (comma, closing) = arguments(source, index + 2, line, name)?;
    if command == b's' {
        return Ok((
            EquationNode::Symbol {
                content: parse_row(&source[index + 3..closing], nesting + 1, line)?,
            },
            closing,
        ));
    }
    let comma =
        comma.ok_or_else(|| error(line, format!("{name} is missing its separating comma.")))?;
    let first = parse_row(&source[index + 3..comma], nesting + 1, line)?;
    if command == b'a' {
        return Ok((
            EquationNode::Anchor {
                caption: first,
                destination: source[comma + 1..closing].into(),
            },
            closing,
        ));
    }
    let second = parse_row(&source[comma + 1..closing], nesting + 1, line)?;
    Ok((
        match command {
            b'f' => EquationNode::Fraction {
                numerator: first,
                denominator: second,
            },
            b'e' => EquationNode::Exponent {
                base: first,
                exponent: second,
            },
            b'i' => EquationNode::Index {
                base: first,
                index: second,
            },
            _ => EquationNode::Overlay {
                base: first,
                accent: second,
            },
        },
        closing,
    ))
}

fn push_text(nodes: &mut Vec<EquationNode>, value: &str) {
    if !value.is_empty() {
        nodes.push(EquationNode::Text {
            value: value.into(),
        });
    }
}

/// `FUN_01D12460`: first comma at depth one, then the matching closing parenthesis.
fn arguments(
    source: &str,
    opening: usize,
    line: usize,
    name: &str,
) -> Result<(Option<usize>, usize), TextError> {
    let mut depth = 1;
    let mut comma = None;
    for (offset, character) in source[opening + 1..].char_indices() {
        let index = opening + 1 + offset;
        match character {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Ok((comma, index));
                }
            }
            ',' if depth == 1 && comma.is_none() => comma = Some(index),
            _ => {}
        }
    }
    Err(error(
        line,
        format!("{name} is missing its closing parenthesis."),
    ))
}

#[cfg(test)]
mod exponent_tests;
#[cfg(test)]
mod index_tests;
#[cfg(test)]
mod overlay_tests;
#[cfg(test)]
mod symbol_tests;
#[cfg(test)]
mod tests;
