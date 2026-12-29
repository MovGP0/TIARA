//! Two-port measurements and simulated sweeps share one frequency-indexed
//! matrix. The plot displays reflections, while cursors can read all entries.

use super::AnalysisRun;
use super::analysis::{NodalSamples, RunTable, next_result_id};
use std::io::Read;
use std::path::Path;
use tiara_format_ports::Import;
use tiara_format_touchstone::Touchstone;
use tiara_simulation::ac_response::{Curve, Plot};
use tiara_simulation::run_results::MAX_TABLE_CELLS;

const MAX_BYTES: u64 = 8 * 1024 * 1024;
const COLUMNS: [&str; 9] = [
    "Frequency [Hz]",
    "Re S11",
    "Im S11",
    "Re S12",
    "Im S12",
    "Re S21",
    "Im S21",
    "Re S22",
    "Im S22",
];

pub(super) fn read(path: &Path) -> Result<AnalysisRun, String> {
    let file = std::fs::File::open(path).map_err(|why| why.to_string())?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|why| why.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("The Touchstone file exceeds the 8 MiB result import limit.".into());
    }
    let network = Touchstone { ports: 2 }
        .import(&bytes)
        .map_err(|why| format!("Cannot open the two-port Touchstone file. {why}"))?;
    // The strict adapter already converted units to Hz and reordered legacy
    // S11,S21,S12,S22 files. Never infer reverse transmission from S21.
    let [s11, s12, s21, s22] = network.parameters.as_slice() else {
        return Err("Expected four two-port Touchstone parameters.".into());
    };
    let [r1, r2] = network.port_references.as_slice() else {
        return Err("Expected two Touchstone port references.".into());
    };
    let mut rows = Vec::with_capacity(s11.len());
    for (index, point) in s11.iter().enumerate() {
        let mut row = Vec::with_capacity(COLUMNS.len());
        row.push(point.frequency);
        for trace in [s11, s12, s21, s22] {
            let pair = trace
                .get(index)
                .filter(|pair| pair.frequency.to_bits() == point.frequency.to_bits())
                .ok_or("The Touchstone frequency grids differ.")?;
            row.extend([pair.first, pair.second]);
        }
        rows.push(row);
    }
    let title = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    matrix_page(title, "Touchstone", [*r1, *r2], rows)
}

/// Build a Smith result for a simulated sweep with equal port references.
///
/// # Errors
/// Rejects invalid impedances, malformed matrices and unordered frequencies.
pub fn page(
    title: String,
    engine: &'static str,
    reference_ohms: f64,
    rows: Vec<Vec<f64>>,
) -> Result<AnalysisRun, String> {
    matrix_page(title, engine, [reference_ohms; 2], rows)
}

fn matrix_page(
    title: String,
    engine: &'static str,
    references: [f64; 2],
    rows: Vec<Vec<f64>>,
) -> Result<AnalysisRun, String> {
    if references.iter().any(|r| !r.is_finite() || *r <= 0.) {
        return Err("Smith charts require positive, finite port reference resistances.".into());
    }
    if rows.is_empty() || rows.len() > MAX_TABLE_CELLS / COLUMNS.len() {
        return Err("The two-port matrix is empty or exceeds the result table size limit.".into());
    }
    if rows
        .iter()
        .any(|row| row.len() != COLUMNS.len() || row.iter().any(|v| !v.is_finite()))
    {
        return Err("Expected a complete, finite two-port matrix at every frequency.".into());
    }
    if rows[0][0] < 0. || rows.windows(2).any(|pair| pair[0][0] >= pair[1][0]) {
        return Err("Smith chart frequencies must be nonnegative and strictly increasing.".into());
    }
    let reflection = |name: &str, column: usize| Curve {
        name: name.into(),
        points: rows
            .iter()
            .map(|row| Some([row[column], row[column + 1]]))
            .collect(),
    };
    let plot = Plot {
        title: "Smith",
        x_label: "Real".into(),
        y_label: "Imaginary".into(),
        logarithmic: false,
        logarithmic_y: false,
        curves: vec![reflection("S11", 1), reflection("S22", 7)],
    };
    Ok(AnalysisRun {
        id: next_result_id(),
        title,
        engine,
        domain: "smith",
        summary: format!(
            "{} samples · Port 1 {} Ω · Port 2 {} Ω",
            rows.len(),
            references[0],
            references[1]
        ),
        table: RunTable {
            columns: COLUMNS.map(String::from).into(),
            rows,
        },
        plots: Some(vec![plot]),
        curve_groups: Vec::new(),
        output_groups: Vec::new(),
        processing: super::post_processor::Page::default(),
        sample_revision: None,
        speaker_audio: None,
        fourier_series: None,
        phasor_diagram: None,
        noise: None,
        nodal: NodalSamples::default(),
        curve_width: 0,
        archive: None,
    })
}

#[cfg(test)]
mod tests;
