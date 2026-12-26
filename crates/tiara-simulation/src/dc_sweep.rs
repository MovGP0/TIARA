//! DC sweep ranges and nested curve families, independent of the solver.
//!
//! Each nested value uses an ordinary main-source request. This also lets
//! an external adapter return its usual table without guessing a nested CSV
//! layout. All families must succeed and align before a result is returned.

use std::collections::{BTreeMap, BTreeSet};

use crate::simulator::Table;
use crate::spice_netlist::{DcSweepRange, Netlist};

#[path = "dc_sweep_request.rs"]
mod request;
pub use request::{LogarithmicRange, NestedSweep, Request, logarithmic_values};

#[path = "dc_sweep_command.rs"]
mod command;
pub use command::CommandRequest;

#[path = "dc_sweep_resistance.rs"]
mod resistance;
pub(crate) use resistance::validate_resistive_bounds;

/// Ordered source values, kept numeric so an edited circuit can be bound
/// once and evaluated repeatedly without round-tripping its model cards.
pub(crate) struct SourceGrid {
    pub main: SourceAxis,
    pub nested: Option<SourceAxis>,
}

pub(crate) struct SourceAxis {
    pub name: String,
    pub values: Vec<f64>,
}

/// Maximum number of solved source combinations in one request.
pub const MAX_CASES: usize = 100_000;
pub(crate) const MAX_RESULT_CELLS: usize = 5_000_000;

/// Finite sample values in the requested order, including both exact endpoints.
///
/// # Errors
/// Returns a named error for invalid values or an excessive sample count.
pub fn linear_values(from: f64, to: f64, increment: f64) -> Result<Vec<f64>, String> {
    if !from.is_finite()
        || !to.is_finite()
        || !increment.is_finite()
        || (to <= from && increment >= 0.0)
        || (to >= from && increment <= 0.0)
    {
        return Err(
            "DC range needs finite distinct bounds and an increment toward the end".to_owned(),
        );
    }
    if (to - from) / increment > 99_999.0 * (1.0 + 1e-9) {
        return Err(format!("DC range exceeds {MAX_CASES} cases"));
    }
    let ascending = to > from;
    let mut values = vec![from];
    let mut value = from;
    let mut index = 1_u32;
    loop {
        if (ascending && value >= to) || (!ascending && value <= to) {
            return Ok(values);
        }
        if values.len() >= MAX_CASES {
            return Err(format!("DC range exceeds {MAX_CASES} cases"));
        }
        let next = if (to - value).abs() <= increment.abs() * (1.0 + 1e-9) {
            to
        } else {
            increment
                .mul_add(f64::from(index), from)
                .clamp(from.min(to), from.max(to))
        };
        if !next.is_finite() || (ascending && next <= value) || (!ascending && next >= value) {
            return Err("DC increment cannot advance the source value".to_owned());
        }
        values.push(next);
        value = next;
        index += 1;
    }
}

fn values(range: &DcSweepRange) -> Result<Vec<f64>, String> {
    let read = |text: &str| {
        crate::expression::evaluate(text)
            .map_err(|_| format!("{} has an invalid DC range: {text}", range.source))
    };
    linear_values(read(&range.from)?, read(&range.to)?, read(&range.step)?)
}

fn source_line(netlist: &Netlist, source: &str) -> Result<usize, String> {
    if !matches!(
        source.as_bytes().first().map(u8::to_ascii_uppercase),
        Some(b'V' | b'I')
    ) {
        return Err(format!(
            "{source} is not an independent voltage or current source"
        ));
    }
    let matches: Vec<_> = netlist
        .lines
        .iter()
        .enumerate()
        .filter(|(_, line)| {
            let words: Vec<_> = line.split_whitespace().collect();
            words.len() >= 4 && words[0].eq_ignore_ascii_case(source)
        })
        .map(|(at, _)| at)
        .collect();
    if matches.len() != 1 {
        return Err(format!("{source} must name exactly one independent source"));
    }
    Ok(matches[0])
}

struct NestedSetting {
    line: usize,
    prefix: String,
}

impl NestedSetting {
    fn source(netlist: &Netlist, source: &str) -> Result<Self, String> {
        let line = source_line(netlist, source)?;
        let card = netlist.lines[line]
            .split_whitespace()
            .take(3)
            .collect::<Vec<_>>()
            .join(" ");
        Ok(Self {
            line,
            prefix: format!("{card} "),
        })
    }

    fn temperature(netlist: &Netlist) -> Self {
        Self {
            line: netlist.lines.len(),
            prefix: format!(".OPTIONS {}=", crate::temperature::SWEPT),
        }
    }

    fn apply(&self, netlist: &mut Netlist, value: f64) {
        let line = format!("{}{value}", self.prefix);
        if self.line == netlist.lines.len() {
            netlist.lines.push(line);
        } else {
            netlist.lines[self.line] = line;
        }
    }
}

/// Solve one main sweep per nested value and label each dependent curve.
///
/// # Errors
/// Rejects invalid ranges, missing sources, failed solves, or inconsistent
/// tables. No partial result is returned.
pub fn run_nested(
    netlist: &Netlist,
    main: &DcSweepRange,
    nested: &DcSweepRange,
    solve: impl FnMut(&Netlist) -> Result<Table, String>,
) -> Result<Table, String> {
    run_nested_values(netlist, main, &nested.source, &values(nested)?, solve)
}

fn run_nested_values(
    netlist: &Netlist,
    main: &DcSweepRange,
    nested_source: &str,
    outer: &[f64],
    mut solve: impl FnMut(&Netlist) -> Result<Table, String>,
) -> Result<Table, String> {
    let horizontal = values(main)?;
    if main.source.eq_ignore_ascii_case(nested_source) {
        return Err("Main sweep and Nested sweep must use different sources".to_owned());
    }
    source_line(netlist, &main.source)?;
    let setting = NestedSetting::source(netlist, nested_source)?;
    let mut request = netlist.clone();
    run_nested_grid(&main.source, &horizontal, nested_source, outer, |value| {
        setting.apply(&mut request, value);
        solve(&request.clone().asking_for(main.analysis()))
    })
}

pub(crate) fn run_nested_grid(
    main_source: &str,
    horizontal: &[f64],
    nested_source: &str,
    outer: &[f64],
    mut solve_main: impl FnMut(f64) -> Result<Table, String>,
) -> Result<Table, String> {
    if horizontal
        .len()
        .checked_mul(outer.len())
        .is_none_or(|count| count > MAX_CASES)
    {
        return Err(format!("The combined sweep exceeds {MAX_CASES} cases"));
    }
    let mut result = Table {
        columns: vec![main_source.to_owned()],
        rows: horizontal.iter().map(|value| vec![*value]).collect(),
    };
    let mut columns = None;
    let mut occurrences = BTreeMap::<String, usize>::new();
    for &value in outer {
        let table = solve_main(value)
            .map_err(|why| format!("Nested sweep {nested_source}={value}: {why}"))?;
        validate_family(&table, horizontal, main_source, columns.as_deref())?;
        if columns.is_none() {
            if horizontal
                .len()
                .checked_mul(outer.len())
                .and_then(|cases| cases.checked_mul(table.columns.len()))
                .is_none_or(|cells| cells > MAX_RESULT_CELLS)
            {
                return Err("Nested DC result exceeds the table size limit".to_owned());
            }
            columns = Some(table.columns.clone());
        }
        let family = format!("{nested_source}={value}");
        let occurrence = occurrences.entry(family.clone()).or_default();
        *occurrence += 1;
        let family = if *occurrence > 1 {
            format!("{family} #{occurrence}")
        } else {
            family
        };
        result.columns.extend(
            table
                .columns
                .iter()
                .skip(1)
                .map(|column| format!("{column} [{family}]")),
        );
        for (row, family) in result.rows.iter_mut().zip(&table.rows) {
            row.extend_from_slice(&family[1..]);
        }
    }
    Ok(result)
}

fn validate_family(
    table: &Table,
    horizontal: &[f64],
    source: &str,
    columns: Option<&[String]>,
) -> Result<(), String> {
    let invalid =
        || "Nested DC table has missing, reordered, non-finite, or misaligned data".to_owned();
    if table.columns.len() < 2
        || !table.columns[0].eq_ignore_ascii_case(source)
        || table.rows.len() != horizontal.len()
        || columns.is_some_and(|previous| previous != table.columns)
        || table.columns.iter().collect::<BTreeSet<_>>().len() != table.columns.len()
    {
        return Err(invalid());
    }
    for (at, (row, expected)) in table.rows.iter().zip(horizontal).enumerate() {
        let spacing = if at == 0 {
            horizontal
                .get(1)
                .map_or(0.0, |next| (next - expected).abs())
        } else {
            (expected - horizontal[at - 1]).abs()
        };
        let tolerance = (4.0 * f64::EPSILON * expected.abs()).max(spacing * 1e-9);
        if row.len() != table.columns.len()
            || row.iter().any(|value| !value.is_finite())
            || (row[0] - expected).abs() > tolerance
            || (at > 0
                && if horizontal[1] > horizontal[0] {
                    row[0] <= table.rows[at - 1][0]
                } else {
                    row[0] >= table.rows[at - 1][0]
                })
        {
            return Err(invalid());
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "dc_sweep_tests.rs"]
mod dc_sweep_tests;

#[cfg(test)]
#[path = "dc_sweep_resistance_tests.rs"]
mod dc_sweep_resistance_tests;

#[cfg(test)]
#[path = "dc_logarithmic_tests.rs"]
mod dc_logarithmic_tests;
