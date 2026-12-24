use super::{Corners, Edge, PinRlc, ReceiverField, Record, Table, invalid};
use std::io;
use std::ops::Range;

/// IBIS 4.0 section 3 uses a single, case-sensitive scale prefix.
/// # Errors
/// Rejects invalid numbers, malformed exponents and non-finite results.
pub fn number(token: &str) -> io::Result<f64> {
    let bad = || invalid(format!("Invalid IBIS number {token:?}."));
    let decimal = token.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let suffix = &token[decimal.len()..];
    let scale = match suffix.as_bytes().first() {
        Some(b'T') => 1e12,
        Some(b'G') => 1e9,
        Some(b'M') => 1e6,
        Some(b'k') => 1e3,
        Some(b'm') => 1e-3,
        Some(b'u') => 1e-6,
        Some(b'n') => 1e-9,
        Some(b'p') => 1e-12,
        Some(b'f') => 1e-15,
        Some(b'e' | b'E') => return Err(bad()),
        _ => 1.0,
    };
    let value = decimal.parse::<f64>().map_err(|_| bad())? * scale;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(bad())
    }
}

fn optional(token: &str) -> io::Result<Option<f64>> {
    if token.eq_ignore_ascii_case("NA") {
        Ok(None)
    } else {
        number(token).map(Some)
    }
}

fn three(text: &str) -> io::Result<[&str; 3]> {
    let mut fields = text.split_ascii_whitespace();
    match (fields.next(), fields.next(), fields.next(), fields.next()) {
        (Some(a), Some(b), Some(c), None) => Ok([a, b, c]),
        _ => Err(invalid("Expected three IBIS fields.")),
    }
}

fn corners(text: &str) -> io::Result<Corners> {
    let [a, b, c] = three(text)?;
    Ok([optional(a)?, optional(b)?, optional(c)?])
}

fn receiver(field: ReceiverField, text: &str) -> io::Result<Record> {
    let values = corners(text)?;
    if values[0].is_none() {
        return Err(invalid(format!("Missing typical value for {field:?}.")));
    }
    Ok(Record::Receiver(field, values))
}

fn sample(token: &str) -> io::Result<Option<(f64, f64)>> {
    if token.eq_ignore_ascii_case("NA") {
        return Ok(None);
    }
    let (voltage, time) = token
        .split_once('/')
        .ok_or_else(|| invalid("Invalid ramp sample."))?;
    let time = number(time)?;
    if time <= 0.0 {
        return Err(invalid("Non-positive IBIS ramp time."));
    }
    Ok(Some((number(voltage)?, time)))
}

fn split(text: &str) -> (&str, &str) {
    text.split_once(|c: char| c.is_ascii_whitespace())
        .map_or((text, ""), |(head, rest)| (head, rest.trim_ascii()))
}

fn pin_columns(text: &str) -> io::Result<Option<[usize; 3]>> {
    let (signal, rest) = split(text);
    let (model, columns) = split(rest);
    if !signal.eq_ignore_ascii_case("signal_name") || !model.eq_ignore_ascii_case("model_name") {
        return Err(invalid("Invalid IBIS pin header."));
    }
    if columns.is_empty() {
        return Ok(None);
    }
    let names = three(columns)?;
    let index = |field: &str| {
        names
            .iter()
            .position(|name| name.eq_ignore_ascii_case(field))
            .ok_or_else(|| invalid(format!("Missing {field} column.")))
    };
    Ok(Some([index("R_pin")?, index("L_pin")?, index("C_pin")?]))
}

fn pin(text: &str, columns: Option<[usize; 3]>) -> io::Result<Record> {
    let (name, rest) = split(text);
    let (signal, rest) = split(rest);
    let (model, rest) = split(rest);
    if model.is_empty() {
        return Err(invalid("Incomplete pin row."));
    }
    let rlc = if rest.is_empty() {
        None
    } else {
        let columns = columns.ok_or_else(|| invalid("Pin overrides have no column headers."))?;
        let values = corners(rest)?;
        Some(PinRlc {
            resistance: values[columns[0]],
            inductance: values[columns[1]],
            capacitance: values[columns[2]],
            columns,
        })
    };
    Ok(Record::Pin {
        name: name.into(),
        signal: signal.into(),
        model: model.into(),
        rlc,
    })
}

#[derive(Default)]
struct Parser {
    comment: Option<char>,
    section: String,
    columns: Option<[usize; 3]>,
    ended: bool,
}

impl Parser {
    fn header(&mut self, keyword: &str, argument: &str) -> io::Result<Record> {
        if self.section.is_empty() && keyword != "IBIS VER" {
            return Err(invalid("Missing [IBIS Ver]."));
        }
        if keyword == "IBIS VER"
            && (!self.section.is_empty()
                || !argument
                    .parse::<f64>()
                    .is_ok_and(|v| v.is_finite() && v > 0.0))
        {
            return Err(invalid("Invalid IBIS version."));
        }
        keyword.clone_into(&mut self.section);
        match keyword {
            "COMMENT CHAR" => {
                let (value, _) = split(argument);
                let mut chars = value.chars();
                let first = chars
                    .next()
                    .ok_or_else(|| invalid("Missing IBIS comment character."))?;
                if !first.is_ascii_punctuation()
                    || matches!(first, '[' | ']')
                    || !chars.as_str().eq_ignore_ascii_case("_char")
                {
                    return Err(invalid("Invalid IBIS comment character."));
                }
                self.comment = Some(first);
            }
            "COMPONENT" | "MODEL" | "MODEL SELECTOR" if argument.is_empty() => {
                return Err(invalid("Empty IBIS declaration."));
            }
            "PIN" => self.columns = pin_columns(argument)?,
            "VOLTAGE RANGE" => return Ok(Record::VoltageRange(corners(argument)?)),
            "GND CLAMP REFERENCE" => return receiver(ReceiverField::GroundReference, argument),
            "POWER CLAMP REFERENCE" => return receiver(ReceiverField::PowerReference, argument),
            "END" => {
                if !argument.is_empty() {
                    return Err(invalid("Unexpected [End] argument."));
                }
                self.ended = true;
            }
            _ => {}
        }
        Ok(Record::Header {
            keyword: keyword.into(),
            argument: argument.into(),
        })
    }

    fn row(&self, text: &str) -> io::Result<Record> {
        let (key, rest) = split(text);
        Ok(match self.section.as_str() {
            "" => return Err(invalid("Expected [IBIS Ver].")),
            "PIN" => return pin(text, self.columns),
            "PACKAGE" => Record::Package {
                key: key.into(),
                values: corners(rest)?,
            },
            "MODEL SELECTOR" => Record::Choice {
                model: key.into(),
                description: rest.into(),
            },
            "MODEL SPEC" if key.eq_ignore_ascii_case("Vinl") => {
                return receiver(ReceiverField::Vinl, rest);
            }
            "MODEL SPEC" if key.eq_ignore_ascii_case("Vinh") => {
                return receiver(ReceiverField::Vinh, rest);
            }
            "MODEL" if key.eq_ignore_ascii_case("C_comp") => Record::Capacitance(corners(rest)?),
            "MODEL"
                if ["Model_type", "Polarity", "Vinl", "Vinh"]
                    .iter()
                    .any(|name| key.eq_ignore_ascii_case(name)) =>
            {
                let value = rest.trim_start_matches('=').trim_ascii();
                if value.is_empty() {
                    return Err(invalid("Missing IBIS model value."));
                }
                Record::Property {
                    key: key.into(),
                    value: value.into(),
                }
            }
            "RAMP"
                if key.eq_ignore_ascii_case("dV/dt_r") || key.eq_ignore_ascii_case("dV/dt_f") =>
            {
                let edge = if key.eq_ignore_ascii_case("dV/dt_r") {
                    Edge::Rising
                } else {
                    Edge::Falling
                };
                let [a, b, c] = three(rest)?;
                Record::Ramp {
                    edge,
                    samples: [sample(a)?, sample(b)?, sample(c)?],
                }
            }
            "POWER CLAMP" | "GND CLAMP" | "PULLUP" | "PULLDOWN" => {
                let table = match self.section.as_str() {
                    "POWER CLAMP" => Table::PowerClamp,
                    "GND CLAMP" => Table::GroundClamp,
                    "PULLUP" => Table::Pullup,
                    _ => Table::Pulldown,
                };
                Record::Current {
                    table,
                    voltage: number(key)?,
                    current: corners(rest)?,
                }
            }
            _ => Record::Other(text.into()),
        })
    }

    fn line(&mut self, raw: &str) -> io::Result<Option<(Record, usize)>> {
        let marker = self.comment.unwrap_or('|');
        if raw.is_empty() || raw.starts_with(marker) {
            return Ok(None);
        }
        if self.ended {
            return Err(invalid("Unexpected data after [End]."));
        }
        if let Some(header) = raw.strip_prefix('[') {
            let (keyword, rest) = header
                .split_once(']')
                .ok_or_else(|| invalid("Unterminated IBIS keyword."))?;
            if keyword.trim().is_empty() {
                return Err(invalid("Empty IBIS keyword."));
            }
            let keyword = keyword.replace('_', " ").to_ascii_uppercase();
            // The marker itself is the first character of the declaration.
            let search = if keyword == "COMMENT CHAR" && !rest.trim_start().is_empty() {
                rest.len() - rest.trim_start().len()
                    + rest.trim_start().chars().next().map_or(0, char::len_utf8)
            } else {
                0
            };
            let end = rest[search..]
                .find(marker)
                .map_or(rest.len(), |i| search + i);
            let body = &rest[..end];
            let length = raw.len() - rest.len() + body.trim_end().len();
            return Ok(Some((self.header(&keyword, body.trim())?, length)));
        }
        let text = raw
            .split_once(marker)
            .map_or(raw, |(data, _)| data)
            .trim_end();
        Ok(Some((self.row(text)?, text.len())))
    }
}

pub fn records(source: &str) -> io::Result<Vec<(Record, Range<usize>)>> {
    if source.contains('\0') {
        return Err(invalid("Embedded NUL in IBIS data."));
    }
    let mut parser = Parser::default();
    let mut rows = Vec::new();
    let body = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut offset = source.len() - body.len();
    for (index, line) in body.split_inclusive('\n').enumerate() {
        let text = line.trim_start();
        let start = offset + line.len() - text.len();
        if let Some((record, len)) = parser
            .line(text.trim_end())
            .map_err(|why| invalid(format!("IBIS line {}: {why}", index + 1)))?
        {
            rows.push((record, start..start + len));
        }
        offset += line.len();
    }
    if !parser.ended {
        return Err(invalid("Missing IBIS [End]."));
    }
    Ok(rows)
}
