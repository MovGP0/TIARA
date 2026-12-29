//! Turning what a simulator wrote into what the result windows draw.
//!
//! [`crate::simulator`] brings a run back as a [`Table`]: a column per
//! thing measured and a row per point. [`crate::analysis_result_publishing`]
//! is the original's own result manager, recovered whole, and it draws
//! [`AnalysisSeries`] - one curve, its two axis labels, and its points.
//!
//! This is the join between them, and it is the last piece of the road from
//! a drawn sheet to a curve on screen: draw, pins, nets, netlist, run,
//! table, series.
//!
//! **The first column is what everything else is measured against.** Every
//! table a SPICE-like engine writes puts the sweep first - `time` for a
//! transient, `frequency` for an AC sweep, the swept source for a DC one -
//! and every other column is a curve over it. That is the whole of the
//! convention this relies on, and a table whose first column is named
//! something unexpected still works: it is simply used as the horizontal
//! axis, which is what it is.

use std::collections::BTreeSet;

use crate::analysis_result_publishing::{AnalysisPoint, AnalysisSeries, AxisLabels};
use crate::independent_source::{self, Waveform};
use crate::simulator::Table;
use crate::spice_netlist::{Netlist, TransientInitialState};

/// Maximum number of cells in a desktop result table.
pub const MAX_TABLE_CELLS: usize = 5_000_000;

/// Every curve in a table, one per column after the first.
///
/// Empty where the table has fewer than two columns, since a single column
/// is a sweep with nothing measured over it.
#[must_use]
pub fn series_of(table: &Table) -> Vec<AnalysisSeries> {
    let Some(horizontal) = table.columns.first() else {
        return Vec::new();
    };

    table
        .columns
        .iter()
        .enumerate()
        .skip(1)
        .map(|(at, name)| {
            let points: Vec<AnalysisPoint> = table
                .rows
                .iter()
                .filter_map(|row| {
                    let across = row.first().copied()?;
                    let up = row.get(at).copied()?;
                    Some(AnalysisPoint::new(across, up))
                })
                // A row the engine could not write leaves a gap rather than
                // a point at nowhere.
                .filter(|point| point.independent.is_finite() && point.dependent.is_finite())
                .collect();

            AnalysisSeries::new(
                name.clone(),
                AxisLabels::new(horizontal.clone(), name.clone()),
                points,
            )
        })
        .collect()
}

/// One named curve out of a table, where it has one.
#[must_use]
pub fn series_called(table: &Table, name: &str) -> Option<AnalysisSeries> {
    series_of(table).into_iter().find(|it| it.name == name)
}

/// What a run measured, in a line fit for the status bar.
#[must_use]
pub fn described(table: &Table) -> String {
    let curves = table.columns.len().saturating_sub(1);
    let points = table.rows.len();
    match (curves, points) {
        (0, _) => "nothing was measured".to_owned(),
        (1, 1) => "1 curve at 1 point".to_owned(),
        (1, many) => format!("1 curve over {many} points"),
        (several, 1) => format!("{several} curves at 1 point"),
        (several, many) => format!("{several} curves over {many} points"),
    }
}

/// Adds the independent time-varying input signals to the transient diagram table.
///
/// A built-in run supplies its initial-state policy so its first sample uses the
/// same source value as the solve. An external run uses the engine's measurements.
///
/// # Errors
/// Names a source whose waveform or measurements cannot be resolved.
pub fn append_transient_excitation(
    netlist: &Netlist,
    table: &mut Table,
    built_in_initial: Option<TransientInitialState>,
) -> Result<(), String> {
    let mut drives = Vec::new();
    let mut names: BTreeSet<_> = table
        .columns
        .iter()
        .map(|name| name.to_ascii_uppercase())
        .collect();
    for line in &netlist.lines {
        let (fields, _) = independent_source::source_fields(line);
        let words: Vec<_> = fields.into_iter().map(|field| &line[field]).collect();
        let [name, positive, negative, values @ ..] = words.as_slice() else {
            continue;
        };
        let Some(kind @ (b'V' | b'I')) = name.as_bytes().first().map(u8::to_ascii_uppercase) else {
            continue;
        };
        if netlist.hidden_excitations.contains(*name)
            || !independent_source::has_time_waveform(values)
        {
            continue;
        }
        let column = format!("Excitation {}({name})", char::from(kind));
        if !names.insert(column.to_ascii_uppercase()) {
            return Err(format!("Duplicate transient excitation for {name}."));
        }
        let sample = if let Some(initial) = built_in_initial {
            let source = independent_source::read_with_programs(line, netlist.programs.as_deref())
                .map_err(|error| error.to_string())?;
            ExcitationSamples::Waveform {
                waveform: source
                    .waveform
                    .ok_or_else(|| format!("{name} has no verified waveform."))?,
                initial_dc: (initial == TransientInitialState::OperatingPoint).then_some(source.dc),
            }
        } else if kind == b'I' {
            ExcitationSamples::Current(excitation_column(table, name, &format!("I({name})"))?)
        } else {
            let terminal = |node: &str| {
                if node == "0" {
                    Ok(None)
                } else {
                    excitation_column(table, name, &format!("V({node})")).map(Some)
                }
            };
            ExcitationSamples::Voltage(terminal(positive)?, terminal(negative)?)
        };
        drives.push((column, sample));
    }
    if drives.is_empty() {
        return Ok(());
    }
    if table
        .columns
        .first()
        .is_none_or(|name| !name.eq_ignore_ascii_case("time"))
    {
        return Err("Transient excitation requires a time column.".into());
    }
    let width = table.columns.len() + drives.len();
    if table.rows.len().saturating_mul(width) > MAX_TABLE_CELLS {
        return Err(
            "The transient result exceeds the table limit with Draw excitation enabled.".into(),
        );
    }
    let mut data = Vec::with_capacity(table.rows.len() * drives.len());
    for row in &table.rows {
        for (name, sample) in &drives {
            data.push(
                sample
                    .at(row)?
                    .filter(|sample| sample.is_finite())
                    .ok_or_else(|| format!("Missing or non-finite transient sample for {name}."))?,
            );
        }
    }
    for (row, input) in table.rows.iter_mut().zip(data.chunks_exact(drives.len())) {
        row.extend_from_slice(input);
    }
    table
        .columns
        .extend(drives.into_iter().map(|(name, _)| name));
    Ok(())
}

enum ExcitationSamples {
    Waveform {
        waveform: Waveform,
        initial_dc: Option<f64>,
    },
    Voltage(Option<usize>, Option<usize>),
    Current(usize),
}

impl ExcitationSamples {
    fn at(&self, row: &[f64]) -> Result<Option<f64>, String> {
        let terminal =
            |column: Option<usize>| column.map_or(Some(0.0), |index| row.get(index).copied());
        Ok(match self {
            Self::Waveform {
                waveform,
                initial_dc,
            } => {
                let Some(&time) = row.first() else {
                    return Ok(None);
                };
                Some(
                    if time == 0.0
                        && let Some(dc) = initial_dc
                    {
                        *dc
                    } else {
                        waveform
                            .checked_at(time, true)
                            .map_err(|why| why.to_string())?
                    },
                )
            }
            Self::Voltage(positive, negative) => terminal(*positive)
                .zip(terminal(*negative))
                .map(|(a, b)| a - b),
            Self::Current(index) => row.get(*index).copied(),
        })
    }
}

fn excitation_column(table: &Table, source: &str, name: &str) -> Result<usize, String> {
    table
        .columns
        .iter()
        .position(|column| column.eq_ignore_ascii_case(name))
        .ok_or_else(|| {
            format!("The external simulator did not report {name} for excitation {source}.")
        })
}

#[cfg(test)]
#[path = "run_results_tests.rs"]
mod run_results_tests;
