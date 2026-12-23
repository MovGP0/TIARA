//! `Pulse generator sequence` import and export boundary (TIARA-8a4.36.7).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "psg",
    name: "Pulse generator sequence",
    extensions: &["psg"],
};

use std::fmt;
use std::io::{self, BufRead, Write};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_signals::{PulseLevel, PulsePoint, PulseSequence};

const FILE_HEADER: &str = "@ Pulse generator file";
const DEFAULT_MARKER: &str = "Default";
const END_MARKER: &str = ".@ end of file";

/// A timed change following the implicit default at time zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    pub seconds: f64,
    pub level: PulseLevel,
}

/// The same sequence is embedded in each DSG channel.
#[derive(Debug, Clone, PartialEq)]
pub struct Sequence {
    pub default: PulseLevel,
    pub edges: Vec<Edge>,
}

impl Sequence {
    #[must_use]
    pub fn from_points(points: &[PulsePoint]) -> Self {
        Self {
            default: points.first().copied().unwrap_or_default().level,
            edges: points
                .iter()
                .skip(1)
                .map(|p| Edge {
                    seconds: p.moment,
                    level: p.level,
                })
                .collect(),
        }
    }

    pub fn points(&self) -> impl Iterator<Item = PulsePoint> + '_ {
        std::iter::once(PulsePoint {
            moment: 0.0,
            level: self.default,
        })
        .chain(self.edges.iter().map(|edge| PulsePoint {
            moment: edge.seconds,
            level: edge.level,
        }))
    }

    /// # Errors
    /// The Default line cannot express an absent or delayed first point.
    pub fn try_from_points(points: &[PulsePoint]) -> io::Result<Self> {
        if points.first().is_none_or(|p| p.moment != 0.0) {
            return Err(io::Error::other("a default level at time zero is required"));
        }
        let sequence = Self::from_points(points);
        sequence.validate()?;
        Ok(sequence)
    }

    /// # Errors
    /// Rejects non-finite times before writing any data.
    pub fn validate(&self) -> io::Result<()> {
        if self.edges.iter().any(|e| !e.seconds.is_finite()) {
            return Err(io::Error::other("non-finite pulse time"));
        }
        Ok(())
    }
}

#[derive(Debug)]
pub enum PsgReadError {
    Io(io::Error),
    UnexpectedEnd(&'static str),
    MissingDefault,
    InvalidMoment(String),
    InvalidLevel(String),
}

impl fmt::Display for PsgReadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "cannot read the PSG file: {error}"),
            Self::UnexpectedEnd(expected) => {
                write!(formatter, "the PSG file ended before {expected}")
            }
            Self::MissingDefault => formatter.write_str("the PSG file has no Default section"),
            Self::InvalidMoment(value) => write!(formatter, "invalid pulse moment: {value}"),
            Self::InvalidLevel(value) => write!(formatter, "invalid pulse level: {value}"),
        }
    }
}

impl std::error::Error for PsgReadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::UnexpectedEnd(_)
            | Self::MissingDefault
            | Self::InvalidMoment(_)
            | Self::InvalidLevel(_) => None,
        }
    }
}

impl From<io::Error> for PsgReadError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Read the default and each complete edge incrementally (`FUN_013f8580`).
/// # Errors
/// A malformed record or I/O error leaves earlier callbacks intact.
pub fn read_edges(reader: impl BufRead, emit: impl FnMut(Edge)) -> Result<(), PsgReadError> {
    read_stream(reader, false, emit)
}

fn read_stream(
    reader: impl BufRead,
    strict: bool,
    mut emit: impl FnMut(Edge),
) -> Result<(), PsgReadError> {
    // The Windows text stream can contain a single-byte micro sign in
    // engineering times. Decode UTF-8 first, then legacy single-byte text.
    let mut lines = reader.split(b'\n').map(|line| {
        let mut bytes = line?;
        if bytes.last() == Some(&b'\r') {
            bytes.pop();
        }
        Ok(String::from_utf8(bytes)
            .unwrap_or_else(|error| error.into_bytes().into_iter().map(char::from).collect()))
    });

    let header = next_non_empty(&mut lines)?.ok_or(PsgReadError::UnexpectedEnd("the header"))?;
    if strict && header != FILE_HEADER {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid PSG header").into());
    }
    let default =
        next_non_empty(&mut lines)?.ok_or(PsgReadError::UnexpectedEnd("the Default section"))?;
    if default != DEFAULT_MARKER {
        return Err(PsgReadError::MissingDefault);
    }

    let first_level =
        next_non_empty(&mut lines)?.ok_or(PsgReadError::UnexpectedEnd("the default level"))?;

    emit(Edge {
        seconds: 0.0,
        level: parse_level(&first_level)?,
    });
    loop {
        let Some(moment_text) = next_non_empty(&mut lines)? else {
            return Err(PsgReadError::UnexpectedEnd("the end marker"));
        };
        if moment_text.starts_with(".@") {
            if strict && (moment_text != END_MARKER || next_non_empty(&mut lines)?.is_some()) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "invalid PSG end marker or trailing data",
                )
                .into());
            }
            return Ok(());
        }

        // FUN_013f8580 reads each time through the engineering parser
        // FUN_00b8f030. The level occupies its own line.
        let moment = tiara_formats::numeric_format::parse_engineering_number(&moment_text)
            .ok()
            // The editor validates complete rows and reports the row number.
            .filter(|v| !strict || v.is_finite())
            .ok_or(PsgReadError::InvalidMoment(moment_text))?;
        let level_text =
            next_non_empty(&mut lines)?.ok_or(PsgReadError::UnexpectedEnd("a pulse level"))?;
        let level = parse_level(&level_text)?;
        emit(Edge {
            seconds: moment,
            level,
        });
    }
}

fn parse_level(value: &str) -> Result<PulseLevel, PsgReadError> {
    value
        .parse()
        .map_err(|_| PsgReadError::InvalidLevel(value.to_owned()))
}

// FUN_013f8520 skips empty lines and leaves the token itself intact.
fn next_non_empty(
    lines: &mut impl Iterator<Item = io::Result<String>>,
) -> Result<Option<String>, io::Error> {
    for line in lines {
        let line = line?;
        if !line.is_empty() {
            return Ok(Some(line));
        }
    }

    Ok(None)
}

/// # Errors
/// Rejects incomplete sequences and invalid times or levels.
pub fn decode(reader: impl BufRead) -> Result<Sequence, PsgReadError> {
    let mut default = None;
    let mut edges = Vec::new();
    read_stream(reader, true, |edge| {
        if default.is_none() {
            default = Some(edge.level);
        } else {
            edges.push(edge);
        }
    })?;
    Ok(Sequence {
        default: default.ok_or(PsgReadError::MissingDefault)?,
        edges,
    })
}

/// # Errors
/// Rejects non-finite times and propagates write failures.
pub fn encode(mut writer: impl Write, sequence: &Sequence) -> io::Result<()> {
    sequence.validate()?;
    writeln!(
        writer,
        "{FILE_HEADER}\n\n{DEFAULT_MARKER}\n{}\n",
        sequence.default
    )?;
    for point in &sequence.edges {
        // FUN_013f7f40 calls FUN_00b8fd60 with two fractional places.
        // Fall back to the exact decimal when rounding would move an edge.
        let time = tiara_formats::numeric_format::format_display_value(point.seconds, 2);
        if tiara_formats::numeric_format::parse_engineering_number(&time)
            .is_ok_and(|value| value.to_bits() == point.seconds.to_bits())
        {
            writeln!(writer, "{time}")?;
        } else {
            writeln!(writer, "{}", point.seconds)?;
        }
        writeln!(writer, "{}", point.level)?;
        writeln!(writer)?;
    }

    writeln!(writer, "{END_MARKER}")
}

#[derive(Debug, Clone, Copy)]
pub struct Psg;

impl ImportMapper<Sequence, PulseSequence> for Psg {
    type Error = io::Error;
    fn to_model(&self, record: &Sequence) -> io::Result<PulseSequence> {
        record.validate()?;
        let mut sequence = PulseSequence::empty();
        for point in record.points() {
            sequence.push(point);
        }
        Ok(sequence)
    }
}

impl ExportMapper<PulseSequence, Sequence> for Psg {
    type Error = io::Error;
    fn to_record(&self, model: &PulseSequence) -> io::Result<Sequence> {
        if model.repeat_from() != 0 {
            return Err(io::Error::other("PSG cannot store repeat points"));
        }
        Sequence::try_from_points(model.points())
    }
}

impl Import<PulseSequence> for Psg {
    type Error = PsgReadError;
    fn import(&self, bytes: &[u8]) -> Result<PulseSequence, Self::Error> {
        Ok(self.to_model(&decode(bytes)?)?)
    }
}

impl Export<PulseSequence> for Psg {
    type Error = io::Error;
    fn export(&self, model: &PulseSequence, output: &mut dyn Write) -> io::Result<()> {
        encode(output, &self.to_record(model)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn port_preserves_levels_and_rejects_lossy_exports() -> Result<(), Box<dyn std::error::Error>> {
        let mut sequence =
            Psg.import(b"@ Pulse generator file\nDefault\nHighZ\n2u\nDontcare\n.@ end of file")?;
        let mut bytes = Vec::new();
        Psg.export(&sequence, &mut bytes)?;
        assert_eq!(Psg.import(&bytes)?, sequence);
        sequence.set_repeat_from(1);
        assert!(Psg.to_record(&sequence).is_err());
        for invalid in [
            "header\nDefault\nLow\n.@ end of file",
            "@ Pulse generator file\nDefault\nLow\nNaN\nHigh\n.@ end of file",
            "@ Pulse generator file\nDefault\nLow\n1u\nunknown\n.@ end of file",
            "@ Pulse generator file\nDefault\nLow\n.@ end of file\nextra",
        ] {
            assert!(Psg.import(invalid.as_bytes()).is_err());
        }
        Ok(())
    }
    #[test]
    fn line_errors_propagate() {
        let mut lines = [Ok(String::new()), Err(io::Error::other("read failed"))].into_iter();
        assert!(matches!(next_non_empty(&mut lines),Err(e) if e.to_string()=="read failed"));
    }
}
