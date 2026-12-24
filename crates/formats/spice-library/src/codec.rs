//! Format-native SPICE subcircuit declarations of a model library.
//!
//! A library is read as logical cards: `*` lines, blank lines, `;` tail
//! comments and `$` tail comments that stand alone (at the start of a line or
//! after whitespace) are ignored, and `+` lines continue the previous card even
//! across ignored lines. Only `.SUBCKT` and `.ENDS` are recognised, without
//! regard to ASCII case. Other cards and includes are ignored. Nested
//! declarations are checked and kept private to their enclosing subcircuit.
pub mod index;
use std::io;
use std::str::SplitWhitespace;

/// Line prefixes, matched without regard to ASCII case, that mark a library
/// whose models are encrypted rather than readable SPICE.
const ENCRYPTION_MARKERS: [&str; 2] = ["<Encrypted Library>", "$CDNENCSTART"];
/// Keywords that introduce the parameters of a `.SUBCKT` header.
const PARAMETER_KEYWORDS: [&str; 2] = ["PARAMS:", "PARAM:"];

/// A named terminal and its unevaluated fallback node in a `PSpice` header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionalPin {
    pub name: String,
    pub default_node: String,
}

// Some libraries use a parenthesized suffix as part of the model name.
// Require a single balanced group and verify the full spelling on .ENDS
// so a parenthesized terminal list cannot silently become the model name.
pub(super) fn model_name(name: &str) -> bool {
    if is_plain(name) {
        return true;
    }
    let Some((base, tail)) = name.split_once('(') else {
        return false;
    };
    let Some(group) = tail.strip_suffix(')') else {
        return false;
    };
    !group.is_empty() && is_plain(base) && is_plain(group)
}

fn optional_nodes<'a>(
    mut tail: &'a str,
    line: usize,
    required: usize,
    pins: &mut Vec<OptionalPin>,
) -> io::Result<&'a str> {
    while !tail.is_empty() && parameter_keyword(tail).is_none() {
        let (pair, rest) = word_and_rest(tail);
        let Some((name, node)) = pair.split_once('=') else {
            return Err(invalid(line, "Expected OPTIONAL: name=node."));
        };
        if name.is_empty()
            || node.is_empty()
            || !is_plain(name)
            || !is_plain(node)
            || node.contains('=')
            || name.contains(':')
            || required + pins.len() >= 4096
        {
            return Err(invalid(line, "Invalid optional pin or default node."));
        }
        pins.push(OptionalPin {
            name: name.to_owned(),
            default_node: node.to_owned(),
        });
        tail = rest;
    }
    if pins.is_empty() {
        return Err(invalid(line, "Missing optional pins."));
    }
    Ok(tail)
}

/// A top-level `.SUBCKT` declaration, as written in the library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subcircuit {
    /// Name with its case preserved.
    pub name: String,
    /// Pins in declaration order, with their case preserved.
    pub nodes: Vec<String>,
    /// Defaulted terminals are distinct from required nodes and parameters.
    pub optional: Vec<OptionalPin>,
    /// Unevaluated defaults on the logical card, without the parameter keyword.
    pub parameters: String,
    /// 1-based line on which the `.SUBCKT` card starts.
    pub line: usize,
    /// 1-based line on which the matching `.ENDS` card ends, inclusive.
    pub end_line: usize,
}

/// Reads the top-level subcircuit declarations of decoded library text, in
/// source order and with duplicates kept.
///
/// # Errors
///
/// Returns [`io::ErrorKind::InvalidData`], naming the line, when the text
/// contains NUL characters or encrypted models, when a continuation has no card
/// to continue, when a `.SUBCKT` header is malformed or uses syntax whose pins
/// cannot be told reliably, or when `.SUBCKT` and `.ENDS` cards do not pair up.
pub fn parse(source: &str) -> io::Result<Vec<Subcircuit>> {
    let mut parser = Parser::default();
    visit(source, |card| parser.card(&card))?;
    parser.finish()
}

/// Also expose private declarations when compiling an embedded library.
/// The picker continues to use only the public records returned by parse.
pub(super) fn visit_scoped(
    source: &str,
    mut emit: impl FnMut(Card, Option<&Subcircuit>) -> io::Result<()>,
) -> io::Result<()> {
    let mut parser = Parser {
        keep_nested: true,
        ..Parser::default()
    };
    visit(source, |card| {
        let next = parser.records.len();
        parser.card(&card)?;
        emit(card, parser.records.get(next))
    })?;
    parser.finish().map(drop)
}

pub(super) fn visit(source: &str, mut emit: impl FnMut(Card) -> io::Result<()>) -> io::Result<()> {
    if let Some(index) = source.lines().position(|line| line.contains('\0')) {
        return Err(invalid(
            index + 1,
            "the library contains NUL characters. Check the file encoding.",
        ));
    }
    let mut pending: Option<Card> = None;
    for (index, raw) in source.lines().enumerate() {
        let number = index + 1;
        let trimmed = raw.trim_start();
        if ENCRYPTION_MARKERS
            .iter()
            .any(|marker| strip_prefix_ignore_case(trimmed, marker).is_some())
        {
            return Err(invalid(
                number,
                "the library is encrypted. Select a readable SPICE model.",
            ));
        }
        if trimmed.starts_with('*') {
            continue;
        }
        let text = strip_comment(trimmed).trim();
        if text.is_empty() {
            continue;
        }
        if let Some(rest) = text.strip_prefix('+') {
            let Some(card) = pending.as_mut() else {
                return Err(invalid(
                    number,
                    "this '+' continuation has no card before it to continue.",
                ));
            };
            card.text.push(' ');
            card.text.push_str(rest);
            card.end_line = number;
            continue;
        }
        let card = Card {
            line: number,
            end_line: number,
            text: text.to_owned(),
        };
        if let Some(done) = pending.replace(card) {
            emit(done)?;
        }
    }
    if let Some(done) = pending {
        emit(done)?;
    }
    Ok(())
}

/// A logical card with its continuations folded in.
pub(super) struct Card {
    pub line: usize,
    end_line: usize,
    pub text: String,
}

/// A `.SUBCKT` waiting for its `.ENDS`.
struct Scope {
    name: String,
    line: usize,
    /// Index of the returned record; `None` for a nested declaration.
    record: Option<usize>,
}

#[derive(Default)]
struct Parser {
    keep_nested: bool,
    records: Vec<Subcircuit>,
    scopes: Vec<Scope>,
}

impl Parser {
    fn card(&mut self, card: &Card) -> io::Result<()> {
        let mut words = card.text.split_whitespace();
        let Some(keyword) = words.next() else {
            return Ok(());
        };
        if keyword.eq_ignore_ascii_case(".SUBCKT") {
            self.open(card, card.text[keyword.len()..].trim_start())
        } else if keyword.eq_ignore_ascii_case(".ENDS") {
            self.close(card, words)
        } else {
            Ok(())
        }
    }

    fn open(&mut self, card: &Card, tail: &str) -> io::Result<()> {
        let line = card.line;
        if card.text.contains('\u{fffd}') {
            return Err(invalid(
                line,
                "the .SUBCKT header contains undecodable text. Use UTF-8.",
            ));
        }
        if self.scopes.len() >= 256 || self.records.len() >= 65_536 {
            return Err(invalid(line, "too many nested or top-level declarations."));
        }
        let (name, rest) = word_and_rest(tail);
        if name.is_empty() {
            return Err(invalid(
                line,
                ".SUBCKT has no name. Write .SUBCKT <name> <pins...>.",
            ));
        }
        if name.contains('=') || parameter_keyword(name).is_some() || !model_name(name) {
            return Err(invalid(
                line,
                &format!(".SUBCKT name \"{name}\" is not a plain subcircuit name."),
            ));
        }
        let mut optional = Vec::new();
        let (nodes, parameters) = header(rest, line, &mut optional)?;
        let record = if self.keep_nested || self.scopes.is_empty() {
            self.records.push(Subcircuit {
                name: name.to_owned(),
                nodes,
                optional,
                parameters,
                line,
                end_line: card.end_line,
            });
            Some(self.records.len() - 1)
        } else {
            None
        };
        self.scopes.push(Scope {
            name: name.to_owned(),
            line,
            record,
        });
        Ok(())
    }

    fn close(&mut self, card: &Card, mut words: SplitWhitespace<'_>) -> io::Result<()> {
        let line = card.line;
        let Some(scope) = self.scopes.pop() else {
            return Err(invalid(
                line,
                ".ENDS has no open .SUBCKT. Remove it or restore the missing declaration.",
            ));
        };
        if scope.name.contains('(') && words.clone().next().is_none() {
            return Err(invalid(
                line,
                "A parenthesized model name must be confirmed by .ENDS.",
            ));
        }
        if let Some(name) = words.next()
            && !name.eq_ignore_ascii_case(&scope.name)
        {
            return Err(invalid(
                line,
                &format!(
                    ".ENDS {name} would close .SUBCKT {} opened on line {}. Correct the name or the nesting.",
                    scope.name, scope.line
                ),
            ));
        }
        if let Some(extra) = words.next() {
            return Err(invalid(
                line,
                &format!(".ENDS takes at most a subcircuit name, but \"{extra}\" follows it."),
            ));
        }
        if let Some(record) = scope.record.and_then(|index| self.records.get_mut(index)) {
            record.end_line = card.end_line;
        }
        Ok(())
    }

    fn finish(self) -> io::Result<Vec<Subcircuit>> {
        if let Some(scope) = self.scopes.last() {
            return Err(invalid(
                scope.line,
                &format!(
                    ".SUBCKT {} is never closed. Add .ENDS {} after its body.",
                    scope.name, scope.name
                ),
            ));
        }
        Ok(self.records)
    }
}

fn word_and_rest(text: &str) -> (&str, &str) {
    let (word, rest) = text.split_at(text.find(char::is_whitespace).unwrap_or(text.len()));
    (word, rest.trim_start())
}

/// Keep the parameter tail intact, including spaces in quoted defaults.
fn header(
    mut tail: &str,
    line: usize,
    optional: &mut Vec<OptionalPin>,
) -> io::Result<(Vec<String>, String)> {
    let mut nodes = Vec::new();
    while !tail.is_empty() {
        let (word, rest) = word_and_rest(tail);
        if let Some(after_keyword) = strip_prefix_ignore_case(tail, "OPTIONAL:") {
            if nodes.is_empty() || !optional.is_empty() {
                return Err(invalid(
                    line,
                    "Expected one OPTIONAL: section after required pins.",
                ));
            }
            tail = optional_nodes(after_keyword.trim_start(), line, nodes.len(), optional)?;
            continue;
        }
        if let Some(after_keyword) = parameter_keyword(tail) {
            tail = after_keyword.trim_start();
            if tail.is_empty() {
                return Err(invalid(
                    line,
                    "expected defaults after the parameter keyword.",
                ));
            }
            break;
        }
        if word.contains('=') || rest.starts_with('=') {
            break;
        }
        if !is_plain(word) {
            return Err(invalid(
                line,
                &format!("unsupported terminal syntax {word:?}."),
            ));
        }
        if nodes.len() == 4096 {
            return Err(invalid(line, "a subcircuit exceeds 4096 terminals."));
        }
        nodes.push(word.to_owned());
        tail = rest;
    }
    if !tail.is_empty() {
        let Some((key, _)) = tail.split_once('=') else {
            return Err(invalid(line, "missing parameter assignment."));
        };
        let key = key.trim();
        if key.is_empty()
            || key.contains(char::is_whitespace)
            || tail.ends_with('=')
            || tail
                .split_whitespace()
                .any(|w| parameter_keyword(w).is_some())
        {
            return Err(invalid(line, "invalid subcircuit defaults."));
        }
    }
    Ok((nodes, tail.to_owned()))
}

/// The text after a `PARAMS:` or `PARAM:` prefix of a word.
pub(super) fn parameter_keyword(word: &str) -> Option<&str> {
    PARAMETER_KEYWORDS
        .iter()
        .find_map(|keyword| strip_prefix_ignore_case(word, keyword))
}

/// Whether a word is a name rather than an expression, a quoted string or a
/// keyword such as `TEXT:` whose meaning for pins is unsupported.
fn is_plain(word: &str) -> bool {
    !word.ends_with(':')
        && !word
            .chars()
            .any(|character| matches!(character, '(' | ')' | '{' | '}' | '"' | '\'' | ','))
}

/// The line up to a `;` comment or a `$` comment that stands alone.
fn strip_comment(line: &str) -> &str {
    let mut previous = ' ';
    let mut quote = None;
    for (index, character) in line.char_indices() {
        if let Some(delimiter) = quote {
            if character == delimiter {
                quote = None;
            }
        } else if matches!(character, '"' | '\'') {
            quote = Some(character);
        } else if character == ';' || (character == '$' && previous.is_whitespace()) {
            return &line[..index];
        }
        previous = character;
    }
    line
}

fn strip_prefix_ignore_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    if text.get(..prefix.len())?.eq_ignore_ascii_case(prefix) {
        text.get(prefix.len()..)
    } else {
        None
    }
}

fn invalid(line: usize, message: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("SPICE library line {line}: {message}"),
    )
}
