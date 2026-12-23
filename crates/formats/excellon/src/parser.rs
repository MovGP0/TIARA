// SPDX-License-Identifier: MIT
//! Codec for Excellon text. It records statements in source order and checks
//! their syntax. It applies no units, digit formats or tool selections.

use crate::record::{
    DrillFile, EndCode, FixedFormat, HeaderEnd, Line, Number, Position, ProgramEnd, Statement,
    ToolDefinition, ToolParameter, Unit, ZeroMode,
};
use crate::{ExcellonError, MAX_BYTES, MAX_MARKS, MAX_STATEMENTS};

/// Largest digit count accepted in one number.
const MAX_DIGITS: usize = 15;

/// Header directives that only configure the drilling machine.
const MACHINE_DIRECTIVES: [&str; 6] = ["VER,", "DETECT,", "ATC,", "TCST,", "BLKD,", "AFS,"];

/// Reads the statements of one drill file.
///
/// # Errors
/// Reports text over the size or statement limits, more than
/// [`MAX_MARKS`] drill hits and slots, a missing `M48` header or header end,
/// and malformed numbers, digit formats, units options or tool definitions.
/// Unknown commands are kept as [`Statement::Unknown`] for the mapper to refuse.
pub fn parse(source: &str) -> Result<DrillFile, ExcellonError> {
    if source.len() > MAX_BYTES {
        return Err(ExcellonError::TooLarge {
            bytes: source.len(),
        });
    }
    let mut reader = Reader::default();
    for (index, raw) in source.lines().enumerate() {
        let text = raw.trim();
        if !text.is_empty() {
            reader.read(index + 1, text)?;
        }
    }
    reader.finish()
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Phase {
    #[default]
    Preamble,
    Header,
    Body,
    Trailer,
}

#[derive(Default)]
struct Reader {
    phase: Phase,
    statements: usize,
    marks: usize,
    preamble: Vec<Line>,
    header: Vec<Line>,
    header_end: Option<HeaderEnd>,
    body: Vec<Line>,
    end: Option<ProgramEnd>,
    trailer: Vec<Line>,
}

impl Reader {
    fn read(&mut self, number: usize, text: &str) -> Result<(), ExcellonError> {
        self.statements += 1;
        if self.statements > MAX_STATEMENTS {
            return Err(ExcellonError::TooManyStatements);
        }
        let (code, comment) = split_comment(text);
        if let Some(next) = self.transition(number, code) {
            self.phase = next;
            if let Some(comment) = comment {
                let line = read_line(number, "", Some(comment))?;
                self.lines().push(line);
            }
            return Ok(());
        }
        if self.phase == Phase::Preamble && !code.is_empty() {
            return Err(ExcellonError::MissingHeader);
        }
        let line = read_line(number, code, comment)?;
        if matches!(line.statement, Statement::Hit(_) | Statement::Slot { .. }) {
            self.marks += 1;
            if self.marks > MAX_MARKS {
                return Err(ExcellonError::TooManyMarks);
            }
        }
        self.lines().push(line);
        Ok(())
    }

    fn transition(&mut self, number: usize, code: &str) -> Option<Phase> {
        match (self.phase, code) {
            (Phase::Preamble, "M48") => Some(Phase::Header),
            (Phase::Header, "%" | "M95") => {
                self.header_end = Some(if code == "%" {
                    HeaderEnd::Percent
                } else {
                    HeaderEnd::EndOfHeader
                });
                Some(Phase::Body)
            }
            (Phase::Body, "M30" | "M00") => {
                self.end = Some(ProgramEnd {
                    line: number,
                    code: if code == "M30" {
                        EndCode::Rewind
                    } else {
                        EndCode::Stop
                    },
                });
                Some(Phase::Trailer)
            }
            _ => None,
        }
    }

    const fn lines(&mut self) -> &mut Vec<Line> {
        match self.phase {
            Phase::Preamble => &mut self.preamble,
            Phase::Header => &mut self.header,
            Phase::Body => &mut self.body,
            Phase::Trailer => &mut self.trailer,
        }
    }

    fn finish(self) -> Result<DrillFile, ExcellonError> {
        if self.phase == Phase::Preamble {
            return Err(ExcellonError::MissingHeader);
        }
        let header_end = self.header_end.ok_or(ExcellonError::MissingHeaderEnd)?;
        Ok(DrillFile {
            preamble: self.preamble,
            header: self.header,
            header_end,
            body: self.body,
            end: self.end,
            trailer: self.trailer,
        })
    }
}

fn split_comment(text: &str) -> (&str, Option<&str>) {
    text.split_once(';')
        .map_or((text, None), |(code, comment)| (code.trim(), Some(comment)))
}

fn read_line(number: usize, code: &str, comment: Option<&str>) -> Result<Line, ExcellonError> {
    if code.is_empty() {
        return Ok(Line {
            number,
            statement: comment_statement(comment.unwrap_or_default(), number)?,
            comment: None,
        });
    }
    Ok(Line {
        number,
        statement: statement(code, number)?,
        comment: comment.map(str::to_owned),
    })
}

fn comment_statement(text: &str, number: usize) -> Result<Statement, ExcellonError> {
    let body = text.trim();
    if let Some(spec) = body.strip_prefix("FILE_FORMAT=") {
        return Ok(Statement::FileFormat {
            format: digit_format(spec.trim(), number)?,
            text: text.to_owned(),
        });
    }
    if let Some(rest) = body.strip_prefix("FORMAT={")
        && let Some((spec, _)) = rest.split_once('/')
        && spec.trim() != "-:-"
    {
        return Ok(Statement::FileFormat {
            format: digit_format(spec.trim(), number)?,
            text: text.to_owned(),
        });
    }
    Ok(Statement::Comment(text.to_owned()))
}

fn digit_format(spec: &str, number: usize) -> Result<FixedFormat, ExcellonError> {
    let parsed = spec.split_once(':').and_then(|(integer, decimal)| {
        Some(FixedFormat {
            integer: single_digit(integer)?,
            decimal: single_digit(decimal)?,
        })
    });
    match parsed {
        Some(format) if format.integer + format.decimal > 0 => Ok(format),
        _ => Err(ExcellonError::syntax(
            number,
            format!("invalid coordinate digit format {spec}"),
        )),
    }
}

fn single_digit(text: &str) -> Option<u8> {
    match text.trim().as_bytes() {
        [digit @ b'0'..=b'9'] => Some(digit - b'0'),
        _ => None,
    }
}

/// Reads a `000.000` pattern as digits before and after the point.
fn pattern_format(text: &str) -> Option<FixedFormat> {
    let (integer, decimal) = text.split_once('.')?;
    if !integer.bytes().chain(decimal.bytes()).all(|b| b == b'0') {
        return None;
    }
    let format = FixedFormat {
        integer: u8::try_from(integer.len()).ok().filter(|n| *n <= 9)?,
        decimal: u8::try_from(decimal.len()).ok().filter(|n| *n <= 9)?,
    };
    (format.integer + format.decimal > 0).then_some(format)
}

fn statement(code: &str, number: usize) -> Result<Statement, ExcellonError> {
    let simple = match code {
        "M71" => Some(Statement::UnitCode(Unit::Millimetre)),
        "M72" => Some(Statement::UnitCode(Unit::Inch)),
        "G90" => Some(Statement::Absolute),
        "G91" => Some(Statement::Incremental),
        "G05" => Some(Statement::DrillMode),
        _ => None,
    };
    if let Some(statement) = simple {
        return Ok(statement);
    }
    for (keyword, unit) in [("METRIC", Unit::Millimetre), ("INCH", Unit::Inch)] {
        if let Some(options) = code.strip_prefix(keyword)
            && (options.is_empty() || options.starts_with(','))
        {
            return units(unit, options, number);
        }
    }
    if let Some(version) = code.strip_prefix("FMAT,") {
        return version.parse().map(Statement::FormatVersion).map_err(|_| {
            ExcellonError::syntax(number, format!("invalid format version {version}"))
        });
    }
    if let Some(state) = code.strip_prefix("ICI,") {
        return match state {
            "ON" => Ok(Statement::IncrementalInput(true)),
            "OFF" => Ok(Statement::IncrementalInput(false)),
            _ => Err(ExcellonError::syntax(
                number,
                format!("invalid incremental input {state}"),
            )),
        };
    }
    if let Some(message) = code.strip_prefix("M47,") {
        return Ok(Statement::Message(message.to_owned()));
    }
    if MACHINE_DIRECTIVES
        .iter()
        .any(|prefix| code.starts_with(prefix))
    {
        return Ok(Statement::Directive(code.to_owned()));
    }
    let mut chars = code.chars();
    match (chars.next(), chars.next()) {
        (Some('T'), Some(digit)) if digit.is_ascii_digit() => tool(code, number),
        (Some('X' | 'Y'), _) => coordinates(code, number),
        _ => Ok(Statement::Unknown(code.to_owned())),
    }
}

fn units(unit: Unit, options: &str, number: usize) -> Result<Statement, ExcellonError> {
    let mut zeros = None;
    let mut format = None;
    for option in options.split(',').skip(1) {
        let option = option.trim();
        match (option, pattern_format(option)) {
            ("LZ", _) if zeros.is_none() => zeros = Some(ZeroMode::Leading),
            ("TZ", _) if zeros.is_none() => zeros = Some(ZeroMode::Trailing),
            (_, Some(found)) if format.is_none() => format = Some(found),
            _ => {
                return Err(ExcellonError::syntax(
                    number,
                    format!("unexpected or repeated units option {option}"),
                ));
            }
        }
    }
    Ok(Statement::Units {
        unit,
        zeros,
        format,
    })
}

/// Reads `T<n>` or `T<n>` followed by letter parameters including `C`.
fn tool(code: &str, number: usize) -> Result<Statement, ExcellonError> {
    // The caller checked that the code starts with the ASCII letter T.
    let rest = &code[1..];
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    let (digits, mut parameters_text) = rest.split_at(end);
    let tool = digits
        .parse::<u32>()
        .map_err(|_| ExcellonError::syntax(number, format!("invalid tool number {digits}")))?;
    if parameters_text.is_empty() {
        return Ok(Statement::ToolSelect(tool));
    }
    let mut diameter = None;
    let mut parameters = Vec::new();
    while let Some(letter) = parameters_text.chars().next() {
        if !letter.is_ascii_uppercase() {
            return Err(ExcellonError::syntax(
                number,
                format!("invalid tool parameter in {code}"),
            ));
        }
        let value_text = &parameters_text[1..];
        let end = value_text
            .find(|c: char| c.is_ascii_uppercase())
            .unwrap_or(value_text.len());
        let value = parse_number(&value_text[..end], number)?;
        parameters_text = &value_text[end..];
        if letter == 'C' {
            if diameter.replace(value).is_some() {
                return Err(ExcellonError::syntax(
                    number,
                    format!("tool T{tool} has two diameters"),
                ));
            }
        } else {
            parameters.push(ToolParameter { letter, value });
        }
    }
    let diameter = diameter
        .ok_or_else(|| ExcellonError::syntax(number, format!("tool T{tool} has no C diameter")))?;
    Ok(Statement::ToolDefinition(ToolDefinition {
        number: tool,
        diameter,
        parameters,
    }))
}

fn coordinates(code: &str, number: usize) -> Result<Statement, ExcellonError> {
    if let Some((start, end)) = code.split_once("G85") {
        return Ok(Statement::Slot {
            start: position(start, number)?,
            end: position(end, number)?,
        });
    }
    Ok(Statement::Hit(position(code, number)?))
}

fn position(text: &str, number: usize) -> Result<Position, ExcellonError> {
    let mut rest = text;
    let mut position = Position::default();
    if let Some(after) = rest.strip_prefix('X') {
        let end = after.find('Y').unwrap_or(after.len());
        position.x = Some(parse_number(&after[..end], number)?);
        rest = &after[end..];
    }
    if let Some(after) = rest.strip_prefix('Y') {
        position.y = Some(parse_number(after, number)?);
        rest = "";
    }
    if rest.is_empty() && (position.x.is_some() || position.y.is_some()) {
        Ok(position)
    } else {
        Err(ExcellonError::syntax(
            number,
            format!("invalid coordinates {text}"),
        ))
    }
}

fn parse_number(text: &str, number: usize) -> Result<Number, ExcellonError> {
    let negative = text.starts_with('-');
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    let (integer, fraction) = unsigned
        .split_once('.')
        .map_or((unsigned, None), |(integer, fraction)| {
            (integer, Some(fraction))
        });
    let digits = integer.len() + fraction.map_or(0, str::len);
    let valid = (1..=MAX_DIGITS).contains(&digits)
        && integer
            .bytes()
            .chain(fraction.unwrap_or_default().bytes())
            .all(|b| b.is_ascii_digit());
    if !valid {
        return Err(ExcellonError::syntax(
            number,
            format!("invalid number {text}"),
        ));
    }
    Ok(Number {
        negative,
        integer: integer.to_owned(),
        fraction: fraction.map(str::to_owned),
    })
}
