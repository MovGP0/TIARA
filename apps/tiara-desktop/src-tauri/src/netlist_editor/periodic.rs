//! Analysis of the exact immutable editor snapshot. A setup request compiles the
//! draft too. Neither the schematic nor a previous run can supply a waveform.
use crate::SteadyStateDraft;
use serde::{Deserialize, Serialize};
use tiara_core::{
    analysis_request::TransientSettings,
    editable_netlist::{Diagnostic, Program, TransientRun},
    fourier::{CoefficientFormat, SpectrumMode, WindowFunction},
    netlist_editor::{AnalysisCommand, AnalysisRun},
};
use tiara_simulation::dc_solver::steady;

#[cfg(test)]
mod tests;
mod transform;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Settings {
    FourierSeries {
        transient: Option<Box<TransientSettings>>,
        #[serde(default)]
        series: Series,
    },
    FourierSpectrum {
        transient: Option<Box<TransientSettings>>,
        #[serde(default)]
        spectrum: Spectrum,
    },
    SteadyState {
        steady: Option<Box<SteadyStateDraft>>,
    },
}

impl Settings {
    pub(super) const fn command(&self) -> AnalysisCommand {
        match self {
            Self::FourierSeries { .. } => AnalysisCommand::FourierSeries,
            Self::FourierSpectrum { .. } => AnalysisCommand::FourierSpectrum,
            Self::SteadyState { .. } => AnalysisCommand::SteadyState,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Series {
    output: String,
    start: String,
    base_frequency: String,
    samples: u32,
    harmonics: Option<u32>,
    format: CoefficientFormat,
}

impl Default for Series {
    fn default() -> Self {
        Self {
            output: String::new(),
            start: String::new(),
            base_frequency: String::new(),
            samples: 128,
            harmonics: None,
            format: CoefficientFormat::CosinePhase,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Spectrum {
    output: String,
    start: String,
    stop: String,
    samples: u32,
    window: WindowFunction,
    mode: SpectrumMode,
    phase_correction: bool,
}

impl Default for Spectrum {
    fn default() -> Self {
        Self {
            output: String::new(),
            start: String::new(),
            stop: String::new(),
            samples: 4096,
            window: WindowFunction::Uniform,
            mode: SpectrumMode::SpectralDensity,
            phase_correction: true,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    #[serde(flatten)]
    settings: Settings,
    outputs: Vec<String>,
    result: Option<Trace>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Trace {
    columns: Vec<String>,
    rows: Vec<Vec<Option<f64>>>,
    start: f64,
    stop: f64,
    thd_percent: Option<f64>,
}

const fn error(message: String) -> Diagnostic {
    Diagnostic {
        bytes: 0..0,
        message,
    }
}

fn converge(program: &Program, draft: &SteadyStateDraft) -> Result<Trace, String> {
    if super::unsupported_overrides(program) {
        return Err("Steady State Solver cannot apply these .OPTIONS overrides.".into());
    }
    if !program.models.is_empty() {
        return Err("Steady State Solver cannot bind .MODEL declarations.".into());
    }
    let controls = draft.request()?;
    let table = steady::Prepared::new(&program.netlist, controls)?.solve()?;
    Ok(Trace {
        columns: table.columns,
        rows: table
            .rows
            .into_iter()
            .map(|row| row.into_iter().map(Some).collect())
            .collect(),
        start: controls.display_start,
        stop: controls.check_until,
        thd_percent: None,
    })
}

pub(super) fn solve(
    run: &AnalysisRun,
    settings: &Settings,
) -> Result<(String, Report), Diagnostic> {
    if run.request().command != settings.command() {
        return Err(error(
            "Expected the captured periodic analysis command.".into(),
        ));
    }
    let program = run.compile()?;
    let mut report = Report {
        settings: settings.clone(),
        outputs: Vec::new(),
        result: None,
    };
    let message = match &mut report.settings {
        Settings::SteadyState { steady } => {
            if let Some(draft) = steady {
                report.result = Some(converge(&program, draft).map_err(error)?);
                "Steady-state convergence verified."
            } else {
                "Set the steady-state search and checking times."
            }
        }
        Settings::FourierSeries { transient, .. } | Settings::FourierSpectrum { transient, .. } => {
            let (response, omitted) = program.transient_with_omissions(transient.as_deref())?;
            if !omitted.is_empty() {
                return Err(error("Cannot interpolate across an unbounded line response. Use finite rise and fall times.".into()));
            }
            if let TransientRun::Results(table) = response {
                report.outputs.extend(table.columns.iter().skip(1).cloned());
                report.result = Some(
                    match &mut report.settings {
                        Settings::FourierSeries { series, .. } => series.calculate(&table),
                        Settings::FourierSpectrum { spectrum, .. } => spectrum.calculate(&table),
                        Settings::SteadyState { .. } => unreachable!(),
                    }
                    .map_err(error)?,
                );
                "Fourier analysis completed."
            } else {
                "Set the transient interval or add a .TRAN directive."
            }
        }
    };
    Ok((message.into(), report))
}
