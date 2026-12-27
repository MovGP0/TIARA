//! Single-run, real-valued Common Simulation Data (.csd) for Probe.
//!
//! The reference dialect is Sandia's [time/DC Probe writer](https://github.com/Xyce/Xyce/blob/master/src/IOInterfacePKG/N_IO_OutputterTimeProbe.C)
//! and its [transient reference archive](https://github.com/Xyce/Xyce_Regression/blob/master/OutputData/Output/TRAN/tran-probe.cir.csd).
//! Units follow the sweep variable and electrical expression. Values are in
//! seconds, volts and amperes, independent of display prefixes and axis labels.

use std::collections::BTreeSet;
use std::io::{self, Write};

use tiara_format_ports::{Export, Format, Import};

mod read;
pub use read::decode;
#[cfg(test)]
mod tests;

pub const FORMAT: Format = Format {
    id: "csd",
    name: "Common Simulation Data",
    extensions: &["csd"],
};

pub const MAX_TRACES: usize = 4096;
/// Covers all valid exports, including long names and wrapped data records.
pub const MAX_BYTES: usize = 160 * 1024 * 1024;
/// Includes the independent coordinate once per sample.
pub const MAX_VALUES: usize = 4_000_000;
pub const MAX_NAME_BYTES: usize = 124;
pub const MAX_TITLE_BYTES: usize = 240;
const REAL_FORMAT: &str = "0 VOLTSorAMPS;EFLOAT : NODEorBRANCH;NODE";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Volt,
    Ampere,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sweep {
    /// Transient analysis, in seconds.
    Time,
    /// DC sweep of a named voltage source, in volts.
    Voltage(String),
    /// DC sweep of a named current source, in amperes.
    Current(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trace {
    /// Full native variable name such as V(out) or I(V1).
    pub name: String,
    pub unit: Unit,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Data {
    pub title: String,
    pub sweep: Sweep,
    pub x: Vec<f64>,
    pub traces: Vec<Trace>,
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn identifier(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.$:+-/[]!#@%~".contains(&c))
}

/// Resolve the unit carried by a native Probe expression.
///
/// # Errors
/// Rejects ambiguous names, derived quantities and unsafe text.
pub fn trace_unit(name: &str) -> io::Result<Unit> {
    if name.len() > MAX_NAME_BYTES {
        return Err(invalid(
            "CSD trace names may contain at most 124 ASCII characters.",
        ));
    }
    if let Some((kind, body)) = name.strip_suffix(')').and_then(|s| s.split_once('(')) {
        if kind.eq_ignore_ascii_case("V")
            && body
                .split_once(',')
                .map_or_else(|| identifier(body), |(a, b)| identifier(a) && identifier(b))
        {
            return Ok(Unit::Volt);
        }
        if kind.eq_ignore_ascii_case("I") && identifier(body) {
            return Ok(Unit::Ampere);
        }
    }
    Err(invalid(
        "CSD requires a voltage V(node), V(node,ref) or current I(branch) trace.",
    ))
}

/// Resolve a DC sweep designator or voltage/current expression.
///
/// # Errors
/// Rejects unknown units, parameters, and malformed names.
pub fn dc_sweep(name: &str) -> io::Result<Sweep> {
    let unit = if name.len() >= 2 && name.len() <= MAX_NAME_BYTES && identifier(name) {
        match name.as_bytes()[0].to_ascii_uppercase() {
            b'V' => Some(Unit::Volt),
            b'I' => Some(Unit::Ampere),
            _ => None,
        }
    } else {
        trace_unit(name).ok()
    };
    match unit {
        Some(Unit::Volt) => Ok(Sweep::Voltage(name.to_owned())),
        Some(Unit::Ampere) => Ok(Sweep::Current(name.to_owned())),
        None => Err(invalid(
            "CSD DC sweeps require a named voltage or current source.",
        )),
    }
}

fn check_count(count: usize) -> io::Result<()> {
    if (1..=MAX_TRACES).contains(&count) {
        Ok(())
    } else {
        Err(invalid("CSD requires between 1 and 4096 traces."))
    }
}

fn check_size(count: usize, samples: usize) -> io::Result<()> {
    if samples == 0 || samples > MAX_VALUES / (count + 1) {
        return Err(invalid(
            "CSD requires samples and allows at most 4,000,000 scalar values.",
        ));
    }
    Ok(())
}

impl Data {
    fn validate(&self) -> io::Result<()> {
        check_count(self.traces.len())?;
        check_size(self.traces.len(), self.x.len())?;
        if self.title.len() > MAX_TITLE_BYTES
            || self
                .title
                .bytes()
                .any(|b| !(32..=126).contains(&b) || b == b'\'')
        {
            return Err(invalid(
                "CSD titles require at most 240 printable ASCII characters without apostrophes.",
            ));
        }
        if self.x.iter().any(|x| !x.is_finite()) {
            return Err(invalid("CSD coordinates must be finite."));
        }
        match &self.sweep {
            Sweep::Time if self.x[0] < 0.0 || self.x.windows(2).any(|p| p[0] >= p[1]) => {
                return Err(invalid(
                    "CSD time must be nonnegative and strictly increasing.",
                ));
            }
            Sweep::Time => {}
            Sweep::Voltage(name) | Sweep::Current(name) => {
                if dc_sweep(name)? != self.sweep {
                    return Err(invalid(
                        "CSD sweep name does not match the specified source unit.",
                    ));
                }
                if !self.x.windows(2).all(|p| p[0] < p[1])
                    && !self.x.windows(2).all(|p| p[0] > p[1])
                {
                    return Err(invalid("CSD requires one strictly monotonic DC sweep."));
                }
            }
        }
        let mut names = BTreeSet::new();
        for trace in &self.traces {
            if trace_unit(&trace.name)? != trace.unit {
                return Err(invalid(format!("CSD unit disagrees with {}.", trace.name)));
            }
            if !names.insert(trace.name.to_ascii_uppercase()) {
                return Err(invalid(format!("Duplicate CSD variable {}.", trace.name)));
            }
            if trace.values.len() != self.x.len() || trace.values.iter().any(|v| !v.is_finite()) {
                return Err(invalid(format!(
                    "CSD requires one finite {} value at every coordinate.",
                    trace.name
                )));
            }
        }
        Ok(())
    }
}

pub struct Csd;

impl Import<Data> for Csd {
    type Error = io::Error;

    fn import(&self, bytes: &[u8]) -> io::Result<Data> {
        decode(bytes)
    }
}

impl Export<Data> for Csd {
    type Error = io::Error;

    fn export(&self, data: &Data, out: &mut dyn Write) -> io::Result<()> {
        data.validate()?;
        let (analysis, variable) = match &data.sweep {
            Sweep::Time => ("Transient Analysis", "Time"),
            Sweep::Voltage(name) | Sweep::Current(name) => ("DC Sweep", name.as_str()),
        };
        let count = data.traces.len();
        write!(
            out,
            "#H\r\nSOURCE='TIARA' VERSION='{}'\r\n",
            env!("CARGO_PKG_VERSION")
        )?;
        write!(
            out,
            "TITLE='{}'\r\nSUBTITLE=''\r\nANALYSIS='{analysis}'\r\n",
            data.title
        )?;
        write!(out, "ALLVALUES='NO' COMPLEXVALUES='NO' NODES='{count}'\r\n")?;
        write!(out, "SWEEPVAR='{variable}' SWEEPMODE='VAR_STEP'\r\n")?;
        write!(
            out,
            "XBEGIN='{:.16e}' XEND='{:.16e}'\r\n",
            data.x[0],
            data.x[data.x.len() - 1]
        )?;
        write!(out, "FORMAT='{REAL_FORMAT}  '\r\nDGTLDATA='NO'\r\n#N\r\n")?;
        let mut width = 0;
        let mut names = 0;
        for trace in &data.traces {
            if width + trace.name.len() + 3 >= 128 || names == 12 {
                out.write_all(b"\r\n")?;
                width = 0;
                names = 0;
            }
            write!(out, "'{}' ", trace.name)?;
            width += trace.name.len() + 3;
            names += 1;
        }
        out.write_all(b"\r\n")?;
        for (row, x) in data.x.iter().enumerate() {
            write!(out, "#C {x:.16e} {count}\r\n")?;
            for (index, trace) in data.traces.iter().enumerate() {
                let col = index + 1;
                let end = if col == count || col.is_multiple_of(4) {
                    "\r\n"
                } else {
                    "   "
                };
                write!(out, "{:.16e}:{col}{end}", trace.values[row])?;
            }
        }
        out.write_all(b"#;\r\n")
    }
}

/// Encode a single dense, real-valued transient or DC analysis.
///
/// # Errors
/// Rejects incompatible sweep and trace units, unsafe labels, incomplete
/// samples, invalid coordinates, and inputs exceeding the codec limits.
pub fn encode(data: &Data) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    Csd.export(data, &mut bytes)?;
    Ok(bytes)
}
