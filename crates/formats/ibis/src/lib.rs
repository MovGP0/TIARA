//! `IBIS device model` import boundary (TIARA-8a4.36.14).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "ibis",
    name: "IBIS device model",
    extensions: &["ibs"],
};

use std::io;
mod parse;
pub use parse::number;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Table {
    PowerClamp,
    GroundClamp,
    Pullup,
    Pulldown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Rising,
    Falling,
}

/// Typical, minimum and maximum. Missing corners stay unavailable.
pub type Corners = [Option<f64>; 3];

/// Threshold rows of [Model Spec] and explicit clamp voltage references.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceiverField {
    GroundReference,
    PowerReference,
    Vinl,
    Vinh,
}

/// All numeric values use base SI units. Pin overrides are independent of
/// process corners and use the column order declared by the pin header.
#[derive(Debug, Clone, PartialEq)]
pub enum Record {
    Header {
        keyword: String,
        argument: String,
    },
    VoltageRange(Corners),
    Receiver(ReceiverField, Corners),
    Package {
        key: String,
        values: Corners,
    },
    Pin {
        name: String,
        signal: String,
        model: String,
        rlc: Option<PinRlc>,
    },
    Choice {
        model: String,
        description: String,
    },
    Property {
        key: String,
        value: String,
    },
    Capacitance(Corners),
    Current {
        table: Table,
        voltage: f64,
        current: Corners,
    },
    Ramp {
        edge: Edge,
        samples: [Option<(f64, f64)>; 3],
    },
    Other(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PinRlc {
    pub resistance: Option<f64>,
    pub inductance: Option<f64>,
    pub capacitance: Option<f64>,
    /// Indices of resistance, inductance, capacitance in the source triple.
    pub columns: [usize; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct IbisFile {
    pub records: Vec<Record>,
    original: String,
}

fn invalid(message: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn scalar(value: Option<f64>) -> String {
    value.map_or_else(|| "NA".into(), |v| format!("{v:e}"))
}

fn triple(values: Corners) -> String {
    values.map(scalar).join(" ")
}

impl Record {
    fn render(&self) -> io::Result<String> {
        let text = match self {
            Self::Header { keyword, argument } => {
                if argument.is_empty() {
                    format!("[{keyword}]")
                } else {
                    format!("[{keyword}] {argument}")
                }
            }
            Self::VoltageRange(values) => format!("[Voltage Range] {}", triple(*values)),
            Self::Receiver(field, values) => {
                let key = match field {
                    ReceiverField::GroundReference => "[GND Clamp Reference]",
                    ReceiverField::PowerReference => "[POWER Clamp Reference]",
                    ReceiverField::Vinl => "Vinl",
                    ReceiverField::Vinh => "Vinh",
                };
                format!("{key} {}", triple(*values))
            }
            Self::Package { key, values } => format!("{key} {}", triple(*values)),
            Self::Pin {
                name,
                signal,
                model,
                rlc,
            } => {
                let mut row = format!("{name} {signal} {model}");
                if let Some(pin) = rlc {
                    let mut fields = [None; 3];
                    for (index, value) in pin.columns.into_iter().zip([
                        pin.resistance,
                        pin.inductance,
                        pin.capacitance,
                    ]) {
                        *fields
                            .get_mut(index)
                            .ok_or_else(|| invalid("Invalid pin column."))? = value;
                    }
                    row.push(' ');
                    row.push_str(&triple(fields));
                }
                row
            }
            Self::Choice { model, description } => format!("{model} {description}"),
            Self::Property { key, value } => {
                if key.eq_ignore_ascii_case("Vinl") || key.eq_ignore_ascii_case("Vinh") {
                    format!("{key} = {value}")
                } else {
                    format!("{key} {value}")
                }
            }
            Self::Capacitance(values) => format!("C_comp {}", triple(*values)),
            Self::Current {
                voltage, current, ..
            } => format!("{voltage:e} {}", triple(*current)),
            Self::Ramp { edge, samples } => {
                let name = match edge {
                    Edge::Rising => "dV/dt_r",
                    Edge::Falling => "dV/dt_f",
                };
                let fields = samples.map(|sample| {
                    sample.map_or_else(|| "NA".into(), |(v, t)| format!("{v:e}/{t:e}"))
                });
                format!("{name} {}", fields.join(" "))
            }
            Self::Other(text) => text.clone(),
        };
        if text.contains(['\n', '\r', '\0']) {
            return Err(invalid("Invalid IBIS field."));
        }
        Ok(text)
    }
}

/// # Errors
/// Checks header, end marker, named sections, pin columns and numeric data.
/// Other sections and comments are retained without assigning them meaning.
pub fn decode(bytes: &[u8]) -> io::Result<IbisFile> {
    let original = std::str::from_utf8(bytes).map_err(invalid)?.to_owned();
    let records = parse::records(&original)?
        .into_iter()
        .map(|(record, _)| record)
        .collect();
    Ok(IbisFile { records, original })
}

impl IbisFile {
    /// # Errors
    /// Requires a complete, self-consistent set of ordered records.
    pub fn from_records(records: &[Record]) -> io::Result<Self> {
        let mut text = String::new();
        for record in records {
            text.push_str(&record.render()?);
            text.push_str("\r\n");
        }
        let file = decode(text.as_bytes())?;
        if file.records != records {
            return Err(invalid("IBIS record order or field cannot be preserved."));
        }
        Ok(file)
    }
}

/// Replace edited fields in a source document. Keep comments, spacing on
/// untouched rows, and unsupported sections (including waveform tables).
/// # Errors
/// Refuses edits that would change the record layout or lose data.
pub fn encode(file: &IbisFile) -> io::Result<Vec<u8>> {
    let source = parse::records(&file.original)?;
    if source.len() != file.records.len() {
        return Err(invalid(
            "Structural IBIS edits require a new record sequence.",
        ));
    }
    let mut output = String::with_capacity(file.original.len());
    let mut begin = 0;
    for ((old, span), new) in source.into_iter().zip(&file.records) {
        if old != *new {
            output.push_str(&file.original[begin..span.start]);
            output.push_str(&new.render()?);
            begin = span.end;
        }
    }
    output.push_str(&file.original[begin..]);
    if decode(output.as_bytes())?.records != file.records {
        return Err(invalid("An IBIS field would change on reopen."));
    }
    Ok(output.into_bytes())
}
