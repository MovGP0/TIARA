//! AC measurements on the immutable editor draft.
//!
//! SPICE AC card magnitudes are used directly as peak amplitudes.
use serde::{Deserialize, Serialize};
use tiara_core::{
    analysis_request::ac_nodal_frequency,
    editable_netlist::{AcNodeVoltage, Diagnostic},
    netlist_editor::{AnalysisCommand, AnalysisRun},
};

mod tones;
use tones::Tones;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum Settings {
    #[serde(rename = "acMultisine")]
    Multisine(Box<Tones>),
    #[serde(rename = "acVectorDiagram")]
    Vectors { frequency: Option<String> },
    #[serde(rename = "acTimeFunction")]
    Time {
        frequency: Option<String>,
        cycles: Option<u32>,
    },
}

impl Settings {
    pub const fn command(&self) -> AnalysisCommand {
        match self {
            Self::Multisine(_) => AnalysisCommand::AcMultisine,
            Self::Vectors { .. } => AnalysisCommand::AcVectorDiagram,
            Self::Time { .. } => AnalysisCommand::AcTimeFunction,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    #[serde(flatten)]
    settings: Settings,
    sources: Vec<String>,
    nodes: Vec<String>,
    result: Option<ResultData>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ResultData {
    Phasors {
        frequency: f64,
        vectors: Vec<Vector>,
    },
    Waveforms {
        frequency: f64,
        columns: Vec<String>,
        rows: Vec<Vec<f64>>,
    },
    Response {
        rows: Vec<Vec<f64>>,
    },
}

#[derive(Debug, Clone, Serialize)]
struct Vector {
    name: String,
    unit: &'static str,
    real: f64,
    imaginary: f64,
    amplitude: f64,
    phase: Option<f64>,
}

impl From<AcNodeVoltage> for Vector {
    fn from(value: AcNodeVoltage) -> Self {
        let (sin, cos) = value.phase_degrees.to_radians().sin_cos();
        Self {
            name: format!("V({})", value.node),
            unit: "V",
            real: value.magnitude * cos,
            imaginary: value.magnitude * sin,
            amplitude: value.magnitude,
            phase: (value.magnitude != 0.).then_some(value.phase_degrees),
        }
    }
}

fn diagnostic(message: impl Into<String>) -> Diagnostic {
    Diagnostic {
        bytes: 0..0,
        message: message.into(),
    }
}

pub(super) fn solve(
    run: &AnalysisRun,
    settings: &Settings,
) -> Result<(String, Report), Diagnostic> {
    if run.request().command != settings.command() {
        return Err(diagnostic("The AC command does not match these settings."));
    }
    let program = run.compile()?;
    let mut report = Report {
        settings: settings.clone(),
        sources: Vec::new(),
        nodes: Vec::new(),
        result: None,
    };
    let (frequency, cycles) = match settings {
        Settings::Multisine(tones) => {
            let message = tones.solve(&program, &mut report)?;
            return Ok((message, report));
        }
        Settings::Vectors { frequency } => (frequency, None),
        Settings::Time { frequency, cycles } => {
            if cycles.is_some_and(|n| !(1..=100).contains(&n)) {
                return Err(diagnostic("Choose 1 to 100 complete cycles."));
            }
            (frequency, Some(cycles.unwrap_or(2)))
        }
    };
    let Some(text) = frequency else {
        return Ok(("Choose the AC test frequency.".into(), report));
    };
    let frequency = ac_nodal_frequency(text).map_err(diagnostic)?;
    let vectors: Vec<Vector> = program
        .ac_nodal_voltages(frequency)?
        .into_iter()
        .map(Vector::from)
        .collect();
    let message = format!("{} node voltages at {frequency} Hz.", vectors.len());
    report.result = Some(match cycles {
        Some(count) => waveforms(frequency, &vectors, count)?,
        None => ResultData::Phasors { frequency, vectors },
    });
    Ok((message, report))
}

// Use the schematic time-function convention: 128 samples per period,
// including the final endpoint. AC phase is relative to cosine.
fn waveforms(frequency: f64, vectors: &[Vector], cycles: u32) -> Result<ResultData, Diagnostic> {
    const SAMPLES: u32 = 128;
    let count = cycles * SAMPLES;
    if (vectors.len() + 1).saturating_mul(count as usize + 1) > 2_000_000 {
        return Err(diagnostic("Too many AC time samples. Choose fewer cycles."));
    }
    let period = frequency.recip();
    if !(period * f64::from(cycles)).is_finite() || period / f64::from(SAMPLES) == 0. {
        return Err(diagnostic("AC period is outside the supported time range."));
    }
    let mut columns = vec!["Time [s]".into()];
    columns.extend(vectors.iter().map(|v| format!("{} [V]", v.name)));
    let mut rows = Vec::with_capacity(count as usize + 1);
    for i in 0..=count {
        let turns = f64::from(i) / f64::from(SAMPLES);
        let (sin, cos) = (std::f64::consts::TAU * turns.fract()).sin_cos();
        let mut row = Vec::with_capacity(columns.len());
        row.push(period * turns);
        row.extend(
            vectors
                .iter()
                .map(|v| v.real.mul_add(cos, -v.imaginary * sin)),
        );
        if !row.iter().all(|v| v.is_finite()) {
            return Err(diagnostic("AC time value is outside the supported range."));
        }
        rows.push(row);
    }
    Ok(ResultData::Waveforms {
        frequency,
        columns,
        rows,
    })
}

#[cfg(test)]
mod tests;
