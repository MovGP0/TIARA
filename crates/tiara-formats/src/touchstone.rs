use std::fmt;

use crate::complex_parameter::{ComplexPoint, PhaseUnit};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SParameterCandidate {
    pub port_count: usize,
    pub parameters: Vec<Vec<ComplexPoint>>,
    pub port_references: Vec<f64>,
}

impl SParameterCandidate {
    #[must_use]
    pub fn parameter(&self, output_port: usize, input_port: usize) -> Option<&[ComplexPoint]> {
        if output_port >= self.port_count || input_port >= self.port_count {
            return None;
        }
        self.parameters
            .get(output_port * self.port_count + input_port)
            .map(Vec::as_slice)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TouchstoneParseError {
    PortCountOverflow(usize),
}

impl fmt::Display for TouchstoneParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PortCountOverflow(port_count) => {
                write!(
                    formatter,
                    "S-parameter count overflows for {port_count} ports."
                )
            }
        }
    }
}

impl std::error::Error for TouchstoneParseError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ValueFormat {
    Rectangular,
    MagnitudeAngle,
    DecibelAngle,
}

#[derive(Debug, Clone, Copy)]
struct Options {
    frequency_multiplier: f64,
    value_format: ValueFormat,
    reference: f64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            frequency_multiplier: 1.0,
            value_format: ValueFormat::Rectangular,
            reference: 0.0,
        }
    }
}

/// Ports Ghidra function `FUN_017002a0` at `0x017002A0`.
///
/// The parser prepares `N * N` parameter targets and `N` port targets before
/// it scans the supplied string-list rows. A first `#` row selects Hz through
/// THz scaling, RI, MA, or DB values, and one common reference value. A second
/// option row stops the scan. Blank rows and rows whose first character is
/// `!`, `*`, or `.` do not change parser state. Data can continue on later
/// rows. Completed pairs remain stored when a later pair is missing or invalid.
/// Two-port input swaps the middle pair targets to preserve the recovered S2P
/// order. Every returned sample is rectangular and uses Hz.
///
/// TIARA's existing [`ComplexPoint`] supplies the sample model and polar
/// conversion. The maintained `touchstone` crate 0.14.2 was evaluated and not
/// selected: its complete standards parser returns a validated network or an
/// error, while this compatibility path must expose the recovered target-clear,
/// partial-row, silent-invalid-pair, and second-option stop behavior.
///
/// # Errors
///
/// Returns [`TouchstoneParseError::PortCountOverflow`] before changing the
/// candidate when `N * N` cannot be represented. Numeric conversion failures
/// are recovered as incomplete pairs, not returned errors.
pub fn parse_touchstone_s_parameters(
    lines: &[String],
    port_count: usize,
    candidate: &mut SParameterCandidate,
) -> Result<(), TouchstoneParseError> {
    let parameter_count = port_count
        .checked_mul(port_count)
        .ok_or(TouchstoneParseError::PortCountOverflow(port_count))?;
    *candidate = SParameterCandidate {
        port_count,
        parameters: vec![Vec::new(); parameter_count],
        port_references: vec![0.0; port_count],
    };

    let mut options = Options::default();
    let mut option_seen = false;
    let mut parameter_index = 0;
    let mut frequency = f64::NAN;

    for line in lines {
        if line.is_empty() || starts_ignored_row(line) {
            continue;
        }
        if line.starts_with('#') {
            if option_seen {
                break;
            }
            options = parse_options(line);
            option_seen = true;
            continue;
        }

        let mut tokens = line.split_ascii_whitespace();
        if parameter_index == 0 {
            frequency = parse_or_nan(tokens.next()) * options.frequency_multiplier;
        }
        while parameter_index < parameter_count {
            let first = parse_or_nan(tokens.next());
            let second = parse_or_nan(tokens.next());
            if first.is_nan() || second.is_nan() {
                break;
            }
            let point = rectangular_point(frequency, first, second, options.value_format);
            let target_index = target_index(parameter_index, port_count);
            candidate.parameters[target_index].push(point);

            parameter_index += 1;
            if parameter_index == parameter_count {
                parameter_index = 0;
                break;
            }
        }
    }

    candidate.port_references.fill(options.reference);
    Ok(())
}

const fn starts_ignored_row(line: &str) -> bool {
    matches!(line.as_bytes().first(), Some(b'!' | b'*' | b'.'))
}

fn parse_options(line: &str) -> Options {
    let mut tokens = line[1..].split_ascii_whitespace();
    let frequency_multiplier = tokens.next().map_or(1.0, frequency_multiplier);
    let _network_parameter = tokens.next();
    let value_format = tokens.next().map_or(ValueFormat::Rectangular, |token| {
        if token.eq_ignore_ascii_case("MA") {
            ValueFormat::MagnitudeAngle
        } else if token.eq_ignore_ascii_case("DB") {
            ValueFormat::DecibelAngle
        } else {
            ValueFormat::Rectangular
        }
    });
    let _reference_marker = tokens.next();
    let reference = parse_or_nan(tokens.next());
    Options {
        frequency_multiplier,
        value_format,
        reference: if reference.is_nan() { 0.0 } else { reference },
    }
}

const fn frequency_multiplier(unit: &str) -> f64 {
    if unit.eq_ignore_ascii_case("KHZ") {
        1.0e3
    } else if unit.eq_ignore_ascii_case("MHZ") {
        1.0e6
    } else if unit.eq_ignore_ascii_case("GHZ") {
        1.0e9
    } else if unit.eq_ignore_ascii_case("THZ") {
        1.0e12
    } else {
        1.0
    }
}

fn parse_or_nan(token: Option<&str>) -> f64 {
    token
        .and_then(|value| value.parse().ok())
        .unwrap_or(f64::NAN)
}

fn rectangular_point(frequency: f64, first: f64, second: f64, format: ValueFormat) -> ComplexPoint {
    match format {
        ValueFormat::Rectangular => ComplexPoint::new(frequency, first, second),
        ValueFormat::MagnitudeAngle => {
            ComplexPoint::new(frequency, first, second).to_rectangular(PhaseUnit::Degrees)
        }
        ValueFormat::DecibelAngle => {
            let magnitude = 10.0_f64.powf(first / 20.0);
            ComplexPoint::new(frequency, magnitude, second).to_rectangular(PhaseUnit::Degrees)
        }
    }
}

const fn target_index(source_index: usize, port_count: usize) -> usize {
    if port_count == 2 {
        match source_index {
            1 => 2,
            2 => 1,
            _ => source_index,
        }
    } else {
        source_index
    }
}

#[cfg(test)]
#[path = "touchstone_tests.rs"]
mod touchstone_tests;
