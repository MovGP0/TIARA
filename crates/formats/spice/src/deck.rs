use std::borrow::Cow;
use std::io;
use std::ops::Range;

use super::{Dialect, END, Spice, invalid};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Lf,
    CrLf,
    Cr,
    None,
}

impl Ending {
    const fn text(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
            Self::Cr => "\r",
            Self::None => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub ending: Ending,
}

impl Line {
    #[must_use]
    pub const fn new(text: String) -> Self {
        Self {
            text,
            ending: Ending::Lf,
        }
    }
}

/// A view into a source line or a joined statement. Leave expressions,
/// device-specific terminal lists and numeric suffixes in source units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Card<'a> {
    Blank,
    Comment(&'a str),
    Continuation(&'a str),
    Directive {
        keyword: &'a str,
        arguments: &'a str,
    },
    Device {
        reference: &'a str,
        fields: &'a str,
    },
    Other(&'a str),
}

impl<'a> Card<'a> {
    #[must_use]
    pub fn parse(line: &'a str) -> Self {
        let line = line.trim_ascii();
        let Some(&first) = line.as_bytes().first() else {
            return Self::Blank;
        };
        let (word, rest) = line
            .split_once(|c: char| c.is_ascii_whitespace())
            .map_or((line, ""), |(word, tail)| (word, tail.trim_ascii_start()));
        match first {
            b'*' | b';' | b'$' => Self::Comment(line),
            b'+' => Self::Continuation(line[1..].trim_ascii_start()),
            b'.' => Self::Directive {
                keyword: word,
                arguments: rest,
            },
            b'a'..=b'z' | b'A'..=b'Z' => Self::Device {
                reference: word,
                fields: rest,
            },
            _ => Self::Other(line),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement<'a> {
    /// Zero-based range in the body. The title is outside this range.
    pub lines: Range<usize>,
    pub text: Cow<'a, str>,
}

impl Statement<'_> {
    #[must_use]
    pub fn card(&self) -> Card<'_> {
        Card::parse(&self.text)
    }
}

/// Physical lines are authoritative so a parser never rewrites an unfamiliar
/// directive, evaluates an expression or opens a referenced file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deck<D = Spice> {
    pub dialect: D,
    pub utf8_bom: bool,
    pub title: Line,
    pub body: Vec<Line>,
}

pub fn read_line<'a>(input: &mut &'a str) -> Option<(&'a str, Ending)> {
    if input.is_empty() {
        return None;
    }
    let (text, rest) = input.split_at(input.find(['\r', '\n']).unwrap_or(input.len()));
    let ending = match rest.as_bytes() {
        [b'\r', b'\n', ..] => Ending::CrLf,
        [b'\n', ..] => Ending::Lf,
        [b'\r', ..] => Ending::Cr,
        _ => Ending::None,
    };
    *input = &rest[ending.text().len()..];
    Some((text, ending))
}

impl<D: Dialect> Deck<D> {
    /// Create a new simulator deck. Statements can span multiple physical
    /// lines, for example an analysis followed by its output directives.
    #[must_use]
    pub fn assemble<'a>(
        dialect: D,
        title: &str,
        statements: impl IntoIterator<Item = &'a str>,
        libraries: &[String],
        separator: bool,
        termination: Option<&str>,
    ) -> Self {
        let mut headings = D::heading(title).into_iter();
        let title = Line::new(headings.next().unwrap_or_default());
        let mut body: Vec<_> = headings.map(Line::new).collect();
        body.extend(D::PREFIX.iter().map(|line| Line::new((*line).into())));
        for statement in statements {
            body.extend(statement.split('\n').map(|text| Line::new(text.to_owned())));
        }
        body.extend(
            libraries
                .iter()
                .map(|path| Line::new(format!("{} \"{path}\"", D::LIBRARY))),
        );
        body.extend(D::POSTFIX.iter().map(|line| Line::new((*line).into())));
        if separator {
            body.push(Line::new(String::new()));
        }
        if let Some(end) = termination {
            body.push(Line::new(end.into()));
        }
        Self {
            dialect,
            utf8_bom: false,
            title,
            body,
        }
    }

    /// # Errors
    /// Invalid UTF-8, dangling continuations or broken deck boundaries.
    pub fn decode(bytes: &[u8]) -> io::Result<Self> {
        let text = std::str::from_utf8(bytes).map_err(invalid)?;
        let utf8_bom = text.starts_with('\u{feff}');
        let mut source = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut lines = std::iter::from_fn(|| read_line(&mut source)).map(|(text, ending)| Line {
            text: text.to_owned(),
            ending,
        });
        let title = lines
            .next()
            .ok_or_else(|| invalid("Missing SPICE title line."))?;
        let deck = Self {
            dialect: D::default(),
            utf8_bom,
            title,
            body: lines.collect(),
        };
        deck.validate()?;
        Ok(deck)
    }

    /// # Errors
    /// Refuses unpaired end markers, incomplete records and active statements
    /// after a circuit terminator. Standalone macro decks may end in .ENDS.
    pub fn validate(&self) -> io::Result<()> {
        if !self.utf8_bom && self.title.text.starts_with('\u{feff}') {
            return Err(invalid("Ambiguous SPICE byte order mark."));
        }
        let mut previous = Ending::None;
        for (index, line) in std::iter::once(&self.title).chain(&self.body).enumerate() {
            if line.text.contains(['\0', '\n', '\r'])
                || (line.ending == Ending::None
                    && (index < self.body.len() || line.text.is_empty()))
                || (line.text.is_empty() && line.ending == Ending::Lf && previous == Ending::Cr)
            {
                return Err(invalid(format!("Invalid SPICE line {}.", index + 1)));
            }
            previous = line.ending;
            D::validate_line(&line.text)?;
        }
        let mut depth = 0usize;
        let mut terminated = false;
        let mut macro_end = false;
        let mut control = false;
        let mut may_continue = false;
        for (index, line) in self.body.iter().enumerate() {
            let card = Card::parse(&line.text);
            if matches!(card, Card::Blank | Card::Comment(_)) {
                continue;
            }
            let error = |message: &str| invalid(format!("SPICE line {}: {message}", index + 2));
            if terminated {
                return Err(error("Statement after .END."));
            }
            if let Card::Continuation(_) = card {
                if !may_continue {
                    return Err(error("Orphan continuation."));
                }
                continue;
            }
            may_continue = true;
            // A macro may own its final .ENDS before the library trailer.
            macro_end = macro_end
                && D::ALLOW_MACRO_FRAGMENT
                && matches!(card,Card::Directive {keyword,..} if keyword.eq_ignore_ascii_case(D::LIBRARY));
            let Card::Directive { keyword, arguments } = card else {
                continue;
            };
            if control {
                if keyword.eq_ignore_ascii_case(".ENDC") {
                    control = false;
                }
            } else if keyword.eq_ignore_ascii_case(".CONTROL") {
                control = true;
            } else if keyword.eq_ignore_ascii_case(".SUBCKT") {
                if arguments.is_empty() {
                    return Err(error("Missing subcircuit name."));
                }
                depth += 1;
            } else if keyword.eq_ignore_ascii_case(".ENDS") {
                if depth == 0 && !D::ALLOW_MACRO_FRAGMENT {
                    return Err(error("Unmatched .ENDS."));
                }
                depth = depth.saturating_sub(1);
                macro_end = depth == 0;
                may_continue = false;
            } else if keyword.eq_ignore_ascii_case(END) {
                if depth != 0 || (!arguments.is_empty() && !arguments.starts_with([';', '$', '*']))
                {
                    return Err(error("Invalid circuit terminator."));
                }
                terminated = true;
            }
        }
        if control || depth != 0 || !(terminated || macro_end) {
            return Err(invalid(
                "Unterminated SPICE circuit, subcircuit or control block.",
            ));
        }
        Ok(())
    }

    /// Join continuation fields, retaining the physical range for lossless
    /// projection of unrecognized statements, including intervening comments.
    #[must_use]
    pub fn statements(&self) -> Vec<Statement<'_>> {
        let mut output: Vec<Statement<'_>> = Vec::new();
        for (index, line) in self.body.iter().enumerate() {
            match Card::parse(&line.text) {
                Card::Blank | Card::Comment(_) => {}
                Card::Continuation(fields) if !output.is_empty() => {
                    if let Some(previous) = output.last_mut() {
                        previous.lines.end = index + 1;
                        let text = previous.text.to_mut();
                        text.push(' ');
                        text.push_str(fields);
                    }
                }
                _ => output.push(Statement {
                    lines: index..index + 1,
                    text: Cow::Borrowed(&line.text),
                }),
            }
        }
        output
    }

    /// Render a preview, including incomplete generated statements.
    #[must_use]
    pub fn render(&self) -> String {
        let mut output = String::new();
        if self.utf8_bom {
            output.push('\u{feff}');
        }
        for line in std::iter::once(&self.title).chain(&self.body) {
            output.push_str(&line.text);
            output.push_str(line.ending.text());
        }
        output
    }

    /// # Errors
    /// Rejects records that cannot be serialized without changing boundaries.
    pub fn encode(&self) -> io::Result<Vec<u8>> {
        self.validate()?;
        Ok(self.render().into_bytes())
    }
}
