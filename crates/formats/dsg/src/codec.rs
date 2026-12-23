use std::fmt;
use std::io::{self, BufRead, Write};
use tiara_format_psg::{Edge, Sequence};
use tiara_formats::numeric_format::parse_engineering_number;
use tiara_signals::PulseLevel;

const FILE_HEADER: &str = "@ Digital Signal Generator file";
const PERIOD_MARKER: &str = ".# Period";
const LENGTH_MARKER: &str = ".# Length";
const DEFAULT_MARKER: &str = "Default";
const CHANNEL_END_MARKER: &str = ".# end of psg";
const FILE_END_MARKER: &str = ".@ end of file";

#[derive(Debug, Clone, PartialEq)]
pub struct Channel {
    pub name: String,
    pub sequence: Sequence,
}

/// Partial documents are used by the legacy in-place reader.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Definition {
    pub period: Option<f64>,
    pub length: Option<u32>,
    pub channels: Vec<Channel>,
}

impl Definition {
    pub(crate) fn checked_header(&self) -> io::Result<(f64, u32)> {
        let period = self
            .period
            .filter(|n| n.is_finite() && *n > 0.0)
            .ok_or_else(|| io::Error::other("missing or invalid DSG period"))?;
        let length = self
            .length
            .filter(|n| *n > 0)
            .ok_or_else(|| io::Error::other("missing or invalid DSG length"))?;
        let mut names = std::collections::HashSet::new();
        for channel in &self.channels {
            let name = channel.name.as_str();
            if name.trim() != name
                || name.is_empty()
                || name.contains(['\n', '\r', '\0'])
                || matches!(
                    name,
                    PERIOD_MARKER
                        | LENGTH_MARKER
                        | CHANNEL_END_MARKER
                        | FILE_END_MARKER
                        | DATA_MARKER
                )
                || !names.insert(name)
            {
                return Err(io::Error::other(format!(
                    "invalid or duplicate DSG channel {name:?}"
                )));
            }
            channel.sequence.validate()?;
        }
        Ok((period, length))
    }
}

const DATA_MARKER: &str = ".# Data";

#[derive(Debug)]
pub enum DsgReadError {
    Io(io::Error),
    InvalidHeader(String),
    UnexpectedEnd(&'static str),
    MissingDefault(String),
    InvalidPeriod(String),
    InvalidLength(String),
    InvalidMoment(String),
    InvalidLevel(String),
}

impl fmt::Display for DsgReadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "cannot read the DSG file: {error}"),
            Self::InvalidHeader(header) => write!(formatter, "invalid DSG header: {header}"),
            Self::UnexpectedEnd(expected) => {
                write!(formatter, "the DSG file ended before {expected}")
            }
            Self::MissingDefault(channel) => {
                write!(formatter, "channel {channel} has no Default marker")
            }
            Self::InvalidPeriod(value) => write!(formatter, "invalid DSG period: {value}"),
            Self::InvalidLength(value) => write!(formatter, "invalid DSG length: {value}"),
            Self::InvalidMoment(value) => write!(formatter, "invalid DSG moment: {value}"),
            Self::InvalidLevel(value) => write!(formatter, "invalid DSG level: {value}"),
        }
    }
}

impl std::error::Error for DsgReadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::InvalidHeader(_)
            | Self::UnexpectedEnd(_)
            | Self::MissingDefault(_)
            | Self::InvalidPeriod(_)
            | Self::InvalidLength(_)
            | Self::InvalidMoment(_)
            | Self::InvalidLevel(_) => None,
        }
    }
}

impl From<io::Error> for DsgReadError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Write a complete definition (`FUN_01510cb0`).
/// # Errors
/// Checks framing, channel names and numbers before writing.
pub fn encode(mut writer: impl Write, definition: &Definition) -> io::Result<()> {
    let (period, length) = definition.checked_header()?;
    writeln!(
        writer,
        "{FILE_HEADER}\n\n{PERIOD_MARKER}\n{period}\n{LENGTH_MARKER}\n{length}\n"
    )?;
    for channel in &definition.channels {
        writeln!(
            writer,
            "{}\n{DEFAULT_MARKER}\n{}\n",
            channel.name, channel.sequence.default
        )?;
        for edge in &channel.sequence.edges {
            writeln!(writer, "{}\n{}\n", edge.seconds, edge.level)?;
        }
        writeln!(writer, "{CHANNEL_END_MARKER}")?;
    }
    writeln!(writer, "{FILE_END_MARKER}")
}

/// # Errors
/// Rejects invalid markers, missing metadata and malformed channels.
pub fn decode(reader: impl BufRead) -> Result<Definition, DsgReadError> {
    let mut document = Definition::default();
    read_selected(reader, &mut document, true, |_| true)?;
    document.checked_header()?;
    Ok(document)
}

pub fn read_selected(
    reader: impl BufRead,
    document: &mut Definition,
    strict: bool,
    select: impl Fn(&str) -> bool,
) -> Result<(), DsgReadError> {
    let mut lines = reader.split(b'\n').map(|line| {
        let bytes = line?;
        Ok(String::from_utf8(bytes)
            .unwrap_or_else(|e| e.into_bytes().into_iter().map(char::from).collect()))
    });
    let header = required_line(&mut lines, "the header")?;
    if header != FILE_HEADER {
        return Err(DsgReadError::InvalidHeader(header));
    }
    while let Some(line) = next_non_empty(&mut lines)? {
        match line.as_str() {
            FILE_END_MARKER => {
                if strict && next_non_empty(&mut lines)?.is_some() {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "trailing data after DSG end marker",
                    )
                    .into());
                }
                return Ok(());
            }
            PERIOD_MARKER => {
                let value = required_line(&mut lines, "the period value")?;
                if strict && document.period.is_some() {
                    return Err(DsgReadError::InvalidPeriod(value));
                }
                document.period = Some(seconds(&value).ok_or(DsgReadError::InvalidPeriod(value))?);
            }
            LENGTH_MARKER => {
                let value = required_line(&mut lines, "the length value")?;
                if strict && document.length.is_some() {
                    return Err(DsgReadError::InvalidLength(value));
                }
                document.length = Some(
                    value
                        .parse()
                        .map_err(|_| DsgReadError::InvalidLength(value))?,
                );
            }
            name if select(name) => read_channel(&mut lines, document, name)?,
            _ => skip_unknown_channel(&mut lines)?,
        }
    }
    Err(DsgReadError::UnexpectedEnd("the final marker"))
}

fn seconds(value: &str) -> Option<f64> {
    parse_engineering_number(value)
        .ok()
        .filter(|v| v.is_finite())
}

fn read_channel(
    lines: &mut impl Iterator<Item = io::Result<String>>,
    document: &mut Definition,
    channel_name: &str,
) -> Result<(), DsgReadError> {
    let marker = required_line(lines, "a channel Default marker")?;
    if marker != DEFAULT_MARKER {
        return Err(DsgReadError::MissingDefault(channel_name.to_owned()));
    }
    let level_text = required_line(lines, "the default channel level")?;
    let level = parse_level(&level_text)?;

    document.channels.push(Channel {
        name: channel_name.to_owned(),
        sequence: Sequence {
            default: level,
            edges: Vec::new(),
        },
    });
    let channel = document
        .channels
        .last_mut()
        .ok_or(DsgReadError::UnexpectedEnd("the channel"))?;
    loop {
        let line = required_line(lines, "a channel end marker")?;
        if line == CHANNEL_END_MARKER {
            return Ok(());
        }
        if line == FILE_END_MARKER {
            return Err(DsgReadError::UnexpectedEnd("a channel end marker"));
        }
        let moment = seconds(&line).ok_or(DsgReadError::InvalidMoment(line))?;
        let level_text = required_line(lines, "a channel level")?;
        let level = parse_level(&level_text)?;
        channel.sequence.edges.push(Edge {
            seconds: moment,
            level,
        });
    }
}

fn skip_unknown_channel(
    lines: &mut impl Iterator<Item = io::Result<String>>,
) -> Result<(), DsgReadError> {
    loop {
        let line = required_line(lines, "an unknown channel end marker")?;
        if line == CHANNEL_END_MARKER {
            return Ok(());
        }
        if line == FILE_END_MARKER {
            return Err(DsgReadError::UnexpectedEnd("an unknown channel end marker"));
        }
    }
}

fn parse_level(value: &str) -> Result<PulseLevel, DsgReadError> {
    value
        .parse()
        .map_err(|_| DsgReadError::InvalidLevel(value.to_owned()))
}

fn required_line(
    lines: &mut impl Iterator<Item = io::Result<String>>,
    expected: &'static str,
) -> Result<String, DsgReadError> {
    next_non_empty(lines)?.ok_or(DsgReadError::UnexpectedEnd(expected))
}

fn next_non_empty(
    lines: &mut impl Iterator<Item = io::Result<String>>,
) -> Result<Option<String>, io::Error> {
    for line in lines {
        let line = line?;
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            return Ok(Some(trimmed.to_owned()));
        }
    }
    Ok(None)
}
