//! AC response diagrams from the solver's magnitude/degree-phase table.
//! Nodal voltages use volts or dBV. Transfer magnitudes are dimensionless.

use serde::Serialize;

use crate::analysis_request::{AcDiagram, AcTransferSettings, Spacing};
use crate::simulator::Table;

#[derive(Debug, Clone, Serialize)]
pub struct Curve {
    pub name: String,
    /// A missing point is a gap, including undefined phase at zero magnitude.
    pub points: Vec<Option<[f64; 2]>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plot {
    pub title: &'static str,
    pub x_label: String,
    pub y_label: String,
    pub logarithmic: bool,
    pub logarithmic_y: bool,
    pub curves: Vec<Curve>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantity {
    Amplitude,
    Phase,
    Decibels,
    Nyquist,
    Delay,
}

impl Plot {
    /// Identifies a plot title created by the solver AC projection.
    #[must_use]
    pub fn ac_quantity(&self) -> Option<Quantity> {
        [
            Quantity::Amplitude,
            Quantity::Phase,
            Quantity::Decibels,
            Quantity::Nyquist,
            Quantity::Delay,
        ]
        .into_iter()
        .find(|kind| self.title == kind.labels().0)
    }
}

impl Quantity {
    const fn labels(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Amplitude => ("Amplitude", "Frequency [Hz]", "Amplitude [V]"),
            Self::Phase => ("Phase", "Frequency [Hz]", "Phase [deg]"),
            Self::Decibels => ("Bode amplitude", "Frequency [Hz]", "Amplitude [dBV]"),
            Self::Nyquist => ("Nyquist", "Real [V]", "Imaginary [V]"),
            Self::Delay => ("Group Delay", "Frequency [Hz]", "Group delay [s]"),
        }
    }
}

pub(crate) fn quantities(settings: &AcTransferSettings) -> Vec<Quantity> {
    let mut kinds = Vec::new();
    for diagram in [
        AcDiagram::Amplitude,
        AcDiagram::Phase,
        AcDiagram::Bode,
        AcDiagram::Nyquist,
        AcDiagram::GroupDelay,
    ] {
        if settings.diagrams.contains(&diagram) {
            match diagram {
                AcDiagram::Amplitude => kinds.push(Quantity::Amplitude),
                AcDiagram::Phase => kinds.push(Quantity::Phase),
                AcDiagram::Bode => {
                    kinds.push(Quantity::Decibels);
                    // Bode has a phase axis even when Phase is not separately selected.
                    if !settings.diagrams.contains(&AcDiagram::Phase) {
                        kinds.push(Quantity::Phase);
                    }
                }
                AcDiagram::Nyquist => kinds.push(Quantity::Nyquist),
                AcDiagram::GroupDelay => kinds.push(Quantity::Delay),
            }
        }
    }
    kinds
}

fn phases(table: &Table, magnitude: usize, phase: usize) -> Vec<Option<f64>> {
    let mut previous: Option<f64> = None;
    table
        .rows
        .iter()
        .map(|row| {
            if row[magnitude] <= 0.0 {
                previous = None;
                return None;
            }
            let wrapped = row[phase].rem_euclid(360.0);
            let value = previous.map_or(wrapped, |last| {
                last + (wrapped - last + 180.0).rem_euclid(360.0) - 180.0
            });
            // Preserve the solver's first phase branch, then follow the nearest branch.
            let value = if previous.is_none() {
                row[phase]
            } else {
                value
            };
            previous = value.is_finite().then_some(value);
            previous
        })
        .collect()
}

fn delay(table: &Table, phase: &[Option<f64>], index: usize) -> Option<f64> {
    let value = phase[index]?;
    let left = index.checked_sub(1);
    let right = (index + 1 < phase.len()).then_some(index + 1);
    let slope = match (left, right) {
        (Some(left), Some(right)) => {
            let low = table.rows[index][0] - table.rows[left][0];
            let high = table.rows[right][0] - table.rows[index][0];
            // Derivative of a quadratic on a non-uniform frequency grid.
            let weight = low / (low + high);
            (1.0 - weight) * (value - phase[left]?) / low + weight * (phase[right]? - value) / high
        }
        (Some(left), None) => (value - phase[left]?) / (table.rows[index][0] - table.rows[left][0]),
        (None, Some(right)) => {
            (phase[right]? - value) / (table.rows[right][0] - table.rows[index][0])
        }
        (None, None) => return None,
    };
    let seconds = -slope / 360.0;
    seconds.is_finite().then_some(seconds)
}

fn pair(table: &Table, magnitude: usize, phase: usize, quantity: Quantity) -> Curve {
    let unwrapped = phases(table, magnitude, phase);
    let points = table
        .rows
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let amplitude = row[magnitude];
            let point = match quantity {
                Quantity::Amplitude => [row[0], amplitude],
                Quantity::Phase => [row[0], unwrapped[index]?],
                Quantity::Decibels => [row[0], 20.0 * amplitude.log10()],
                Quantity::Nyquist => {
                    let angle = row[phase].rem_euclid(360.0).to_radians();
                    [amplitude * angle.cos(), amplitude * angle.sin()]
                }
                Quantity::Delay => [row[0], delay(table, &unwrapped, index)?],
            };
            point.iter().all(|value| value.is_finite()).then_some(point)
        })
        .collect();
    Curve {
        name: table.columns[magnitude].clone(),
        points,
    }
}

/// Finds and validates the magnitude and phase columns in a solver AC result.
/// # Errors
/// Refuses malformed data, unknown column conventions and invalid frequencies.
pub fn column_pairs(columns: &[String], rows: &[Vec<f64>]) -> Result<Vec<(usize, usize)>, String> {
    named_pairs(columns, rows, 'V').ok_or_else(|| {
        "AC results require frequency in Hz and paired V(node)/P(node) columns (magnitude V, phase degrees)".to_owned()
    })
}

fn is_transfer(columns: &[String]) -> bool {
    columns.iter().any(|name| name.starts_with("H("))
}

/// Finds magnitude and phase columns in a voltage or transfer response.
/// # Errors
/// Refuses malformed results, including mixed voltage and gain columns.
pub fn response_column_pairs(
    columns: &[String],
    rows: &[Vec<f64>],
) -> Result<Vec<(usize, usize)>, String> {
    if is_transfer(columns) {
        named_pairs(columns, rows, 'H').ok_or_else(|| {
            "AC transfer results require frequency in Hz and paired H(output)/P(output) columns (gain, phase degrees)".to_owned()
        })
    } else {
        column_pairs(columns, rows)
    }
}

fn named_pairs(
    columns: &[String],
    rows: &[Vec<f64>],
    magnitude_prefix: char,
) -> Option<Vec<(usize, usize)>> {
    if columns
        .first()
        .is_none_or(|name| !name.eq_ignore_ascii_case("frequency"))
        || rows.is_empty()
        || columns
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != columns.len()
        || rows
            .iter()
            .any(|row| row.len() != columns.len() || row.iter().any(|value| !value.is_finite()))
        || rows.iter().any(|row| row[0] <= 0.0)
        || rows.windows(2).any(|rows| rows[1][0] <= rows[0][0])
    {
        return None;
    }
    let pairs: Vec<_> = columns
        .iter()
        .enumerate()
        .skip(1)
        .filter_map(|(index, name)| {
            name.strip_prefix(magnitude_prefix)
                .and_then(|node| node.strip_prefix('(')?.strip_suffix(')'))
                .map(|node| (index, format!("P({node})")))
        })
        .map(|(magnitude, phase)| {
            let phase = columns.iter().position(|name| *name == phase)?;
            rows.iter()
                .all(|row| row[magnitude] >= 0.0)
                .then_some((magnitude, phase))
        })
        .collect::<Option<Vec<_>>>()?;
    (!pairs.is_empty() && pairs.len() * 2 + 1 == columns.len()).then_some(pairs)
}

/// Converts complete finite magnitude/phase data to the requested AC diagrams.
/// # Errors
/// Refuses malformed/unknown AC column conventions, invalid frequencies or an
/// excessive derived result. It never guesses an external engine's phase units.
pub fn plots(table: &Table, settings: &AcTransferSettings) -> Result<Vec<Plot>, String> {
    let pairs = response_column_pairs(&table.columns, &table.rows)?;
    project(
        table,
        settings,
        &pairs,
        if is_transfer(&table.columns) {
            Unit::Gain
        } else {
            Unit::Volts
        },
    )
}

pub(crate) fn current_plots(
    table: &Table,
    settings: &AcTransferSettings,
) -> Result<Vec<Plot>, String> {
    let pairs =
        named_pairs(&table.columns, &table.rows, 'I').ok_or("Incomplete AC current result.")?;
    project(table, settings, &pairs, Unit::Amperes)
}

#[derive(Clone, Copy)]
enum Unit {
    Volts,
    Amperes,
    Gain,
}

fn project(
    table: &Table,
    settings: &AcTransferSettings,
    pairs: &[(usize, usize)],
    unit: Unit,
) -> Result<Vec<Plot>, String> {
    let kinds = quantities(settings);
    if table
        .rows
        .len()
        .checked_mul(pairs.len())
        .and_then(|points| points.checked_mul(kinds.len()))
        .is_none_or(|points| points > 1_000_000)
    {
        return Err("The selected AC diagrams exceed 1000000 curve points; reduce the sweep or diagram choices".into());
    }
    Ok(kinds
        .into_iter()
        .map(|kind| {
            let (title, x_label, y_label) = kind.labels();
            let (x_label, y_label) = match (unit, kind) {
                (Unit::Amperes, Quantity::Amplitude) => (x_label, "Amplitude [A]"),
                (Unit::Amperes, Quantity::Decibels) => (x_label, "Amplitude [dB re 1 A]"),
                (Unit::Amperes, Quantity::Nyquist) => ("Real [A]", "Imaginary [A]"),
                (Unit::Gain, Quantity::Amplitude) => (x_label, "Gain"),
                (Unit::Gain, Quantity::Decibels) => (x_label, "Gain [dB]"),
                (Unit::Gain, Quantity::Nyquist) => ("Real", "Imaginary"),
                _ => (x_label, y_label),
            };
            Plot {
                title,
                x_label: x_label.into(),
                y_label: y_label.into(),
                logarithmic: !matches!(kind, Quantity::Nyquist)
                    && settings.sweep_type == Spacing::Logarithmic,
                logarithmic_y: false,
                curves: pairs
                    .iter()
                    .map(|&(magnitude, phase)| pair(table, magnitude, phase, kind))
                    .collect(),
            }
        })
        .collect())
}

#[cfg(test)]
#[path = "ac_response_tests.rs"]
mod ac_response_tests;
