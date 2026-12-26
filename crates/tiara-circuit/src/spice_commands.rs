//! Shared rows and parser boundary for the recovered SPICE command editor.
//! This module has no window, simulator process or file dependency.
//!
//! The command editor and editable netlist share a supported subset of
//! SPICE syntax. Directive names and keywords ignore ASCII case. Numeric
//! arguments are separated by ASCII whitespace, and a semicolon starts
//! an inline comment. Sweep counts use positive decimal integers through
//! `i32::MAX`. The netlist scanner handles continuation lines separately.
//!
//! A signed decimal may include a decimal point and an `e` or `E` exponent
//! with an optional sign and required digits. Scales are case-insensitive
//! `T G MEG K M U N P F` (decimal exponents 12, 9, 6, 3, -3, -6, -9, -12, -15)
//! and `MIL` (25.4 micrometres). In particular `M` means milli here. The
//! schematic value editor has its own SI rules. See [`parse_number`] for
//! embedded scales. The full native suffix table has not been verified.

use std::fmt;

use serde::{Deserialize, Serialize};

pub mod ac;
pub mod dc;
pub mod noise;
pub mod strict;
pub mod transient;

pub const ANALYSIS_COMMANDS: [&str; 4] = [".ac", ".dc", ".noise", ".tran"];

pub const PROCESSING_UNSUPPORTED: &str =
    "Use Execute in the SPICE Command Editor to run stored SPICE commands.";

#[derive(Clone, Copy)]
enum Scale {
    Decimal(i8),
    Mil,
}

impl Scale {
    fn apply(self, decimal: &str) -> Option<f64> {
        match self {
            Self::Decimal(power) => {
                tiara_formats::numeric_format::parse_scaled_decimal(decimal, power)
            }
            Self::Mil => decimal.parse::<f64>().ok().map(|value| value * 25.4e-6),
        }
    }
}

fn scale(text: &str) -> Option<(&str, Scale)> {
    use Scale::{Decimal, Mil};
    const SCALES: [(&str, Scale); 10] = [
        ("meg", Decimal(6)),
        ("mil", Mil),
        ("t", Decimal(12)),
        ("g", Decimal(9)),
        ("k", Decimal(3)),
        ("m", Decimal(-3)),
        ("u", Decimal(-6)),
        ("n", Decimal(-9)),
        ("p", Decimal(-12)),
        ("f", Decimal(-15)),
    ];
    SCALES.iter().find_map(|&(prefix, value)| {
        let (start, rest) = text.split_at_checked(prefix.len())?;
        start.eq_ignore_ascii_case(prefix).then_some((rest, value))
    })
}

pub(crate) fn scaled_value(decimal: &str, suffix: &str) -> Option<f64> {
    scale(suffix).map_or_else(|| decimal.parse().ok(), |(_, factor)| factor.apply(decimal))
}

/// Parses one finite SPICE number with an optional exponent and scale.
/// TINA also reads one scale between mantissa digits as a multiplier,
/// so `1k2` is `12k`. ASCII unit letters may follow the number.
///
/// # Errors
/// Refuses nonfinite results, repeated scales and malformed exponents.
pub fn parse_number(token: &str) -> Result<f64, String> {
    let decimal = token.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let suffix = &token[decimal.len()..];
    let invalid = || format!("{token:?} is not a finite SPICE number");
    // Reserve E for the exponent, even if a unit follows the missing digits.
    if suffix.starts_with(['e', 'E']) {
        return Err(invalid());
    }
    if scale(suffix).is_some_and(|(unit, _)| repeated_scale(unit)) {
        return Err(invalid());
    }
    let value = if let Some(value) = scaled_value(decimal, suffix) {
        value
    } else {
        if repeated_scale(suffix) {
            return Err(invalid());
        }
        embedded_scale(decimal).ok_or_else(invalid)?
    };
    value.is_finite().then_some(value).ok_or_else(invalid)
}

pub(crate) fn library_number(text: &str) -> Result<f64, String> {
    // Embedded libraries use SPICE numeric literals, not the legacy editor's
    // special digit-infix notation. Render values as SI numbers on output.
    let numeric = text.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    if numeric.parse::<f64>().is_err() {
        return Err(format!("Unsupported SPICE value {text}."));
    }
    parse_number(text)
}

fn repeated_scale(unit: &str) -> bool {
    // F is also the unit of capacitance (uF, nF, pF).
    !unit.eq_ignore_ascii_case("F") && scale(unit).is_some()
}

// FUN_016a4200 joins mantissa digits around a scale. Never search past
// the first letter: an exponent must not acquire digits from a later scale.
fn embedded_scale(decimal: &str) -> Option<f64> {
    let start = decimal.find(|c: char| c.is_ascii_alphabetic())?;
    let (before, tail) = decimal.split_at(start);
    let (after, factor) = scale(tail)?;
    if !before.ends_with(|c: char| c.is_ascii_digit())
        || !after.starts_with(|c: char| c.is_ascii_digit())
    {
        return None;
    }
    factor.apply(&[before, after].concat())
}

fn before_comment(source: &str) -> &str {
    source
        .split_once(';')
        .map_or(source, |(arguments, _)| arguments)
}

fn positive_count(token: &str) -> Result<u32, String> {
    token
        .parse::<u32>()
        .ok()
        .filter(|&count| count > 0 && i32::try_from(count).is_ok())
        .ok_or_else(|| format!("{token:?} must be an integer from 1 to 2147483647"))
}

/// An unquoted SPICE node, reference or parameter identifier.
#[must_use]
pub fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b':' | b'$' | b'-')
        })
}

/// Decoded analysis directives for one editor draft.
#[derive(Debug, Default)]
pub struct Directives {
    pub transient: Option<transient::Arguments>,
    pub ac: Option<ac::Arguments>,
    pub dc: Option<dc::Arguments>,
    pub noise: Option<noise::Arguments>,
}

/// Decodes complete editor rows into temporary analysis inputs.
///
/// # Errors
/// Identifies the first unsupported or repeated directive or invalid argument by row.
pub fn parse_directives(rows: &[CommandRow]) -> Result<Directives, String> {
    let mut directives = Directives::default();
    let mut seen = [None; ANALYSIS_COMMANDS.len()];
    for (index, row) in rows.iter().enumerate() {
        if row.command.is_empty() || row.value.is_empty() {
            continue;
        }
        let directive = row.command.trim_ascii();
        if let Some(slot) = ANALYSIS_COMMANDS
            .iter()
            .position(|name| name.eq_ignore_ascii_case(directive))
            && let Some(first) = seen[slot].replace(index + 1)
        {
            return Err(format!(
                "Row {}: duplicate {directive} directive (first used on row {first})",
                index + 1
            ));
        }
        let result = match directive.to_ascii_lowercase().as_str() {
            ".ac" => ac::parse(&row.value).map(|arguments| directives.ac = Some(arguments)),
            ".dc" => dc::parse(&row.value).map(|arguments| directives.dc = Some(arguments)),
            ".noise" => {
                noise::parse(&row.value).map(|arguments| directives.noise = Some(arguments))
            }
            ".tran" => {
                transient::parse(&row.value).map(|arguments| directives.transient = Some(arguments))
            }
            _ => Err(format!("Syntax checking for {directive:?} is unavailable")),
        };
        result.map_err(|error| format!("Row {}: {error}", index + 1))?;
    }
    Ok(directives)
}

/// Checks complete editor rows without changing the source or simulation.
///
/// # Errors
/// Identifies the first unsupported directive or invalid argument by row.
pub fn validate_directives(rows: &[CommandRow]) -> Result<(), String> {
    parse_directives(rows).map(|_| ())
}

/// Help text recovered from `FUN_01472b90` at `0x01472B90`.
pub const SYNTAX_HINTS: [(&str, &str); 4] = [
    (
        ".ac",
        ".ac=<sweep type> <points value> <start frequency value> <end frequency value>",
    ),
    (
        ".dc",
        ".dc=[LIN] <sweep variable name> <start value> <end value> <increment value>\n[nested sweep specification]",
    ),
    (".noise", ".noise=V(<node> [,<node>]) <name>"),
    (
        ".tran",
        ".tran=<print step value> <final time value>\n[no-print value [step ceiling value]][SKIPBP]",
    ),
];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandRow {
    pub command: String,
    pub value: String,
}

/// Main's existing row-loading contract: split at the first literal space,
/// preserve the remaining text, and retain one editable row for an empty list.
#[must_use]
pub fn rows_from_commands(commands: &[String]) -> Vec<CommandRow> {
    let rows = commands
        .iter()
        .map(|line| {
            let (command, value) = line.split_once(' ').unwrap_or((line, ""));
            CommandRow {
                command: command.to_owned(),
                value: value.to_owned(),
            }
        })
        .collect::<Vec<_>>();
    if rows.is_empty() {
        vec![CommandRow::default()]
    } else {
        rows
    }
}

/// Collects only rows with both cells present, as `FUN_01472630` at
/// `0x01472630` does. Whitespace, case and row order remain unchanged.
#[must_use]
pub fn complete_commands(rows: &[CommandRow]) -> Vec<String> {
    rows.iter()
        .filter(|row| !row.command.is_empty() && !row.value.is_empty())
        .map(|row| format!("{} {}", row.command, row.value))
        .collect()
}

/// Selects unused analysis commands and the current row's original command.
/// This is the main selector contract traced to `FUN_014733e0` at `0x014733E0`.
#[must_use]
pub fn available_analysis_commands(rows: &[CommandRow], selected: usize) -> Vec<String> {
    let mut choices = ANALYSIS_COMMANDS
        .iter()
        .map(ToString::to_string)
        .filter(|candidate| {
            !rows
                .iter()
                .any(|row| !row.command.is_empty() && row.command.eq_ignore_ascii_case(candidate))
        })
        .collect::<Vec<_>>();
    if let Some(current) = rows
        .get(selected)
        .map(|row| row.command.as_str())
        .filter(|current| {
            !current.is_empty()
                && !choices
                    .iter()
                    .any(|choice| choice.eq_ignore_ascii_case(current))
        })
    {
        choices.push(current.to_owned());
    }
    choices
}

/// Host-supplied parser callback. The default preserves main's temporary
/// dot-prefix check; it is not a full SPICE parser or a simulation preflight.
#[derive(Clone, Copy)]
pub struct ParserAdapter {
    parse: fn(&[String]) -> Result<(), String>,
}

impl fmt::Debug for ParserAdapter {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ParserAdapter")
    }
}

impl Default for ParserAdapter {
    fn default() -> Self {
        Self::new(validate_command_names)
    }
}

impl ParserAdapter {
    #[must_use]
    pub const fn new(parse: fn(&[String]) -> Result<(), String>) -> Self {
        Self { parse }
    }

    /// Calls the parser with complete rows only; an empty list skips it.
    /// This preserves `FUN_014736b0` at `0x014736B0`'s input boundary.
    ///
    /// # Errors
    /// Returns the supplied parser's diagnostic without changing any rows.
    pub fn validate_rows(self, rows: &[CommandRow]) -> Result<(), String> {
        let commands = complete_commands(rows);
        if commands.is_empty() {
            Ok(())
        } else {
            (self.parse)(&commands)
        }
    }
}

/// The legacy port's default name check. It accepts unknown dot commands and
/// does not validate their values. Use a host parser for full syntax checking.
///
/// # Errors
/// Returns the first command whose name is missing its dot or is only a dot.
pub fn validate_command_names(commands: &[String]) -> Result<(), String> {
    commands
        .iter()
        .find(|command| {
            let name = command.split_whitespace().next().unwrap_or_default();
            !name.starts_with('.') || name.len() == 1
        })
        .map_or(Ok(()), |command| {
            Err(format!("Invalid SPICE command: {command}"))
        })
}

#[cfg(test)]
#[path = "spice_commands_tests.rs"]
mod tests;
