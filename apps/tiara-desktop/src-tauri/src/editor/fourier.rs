//! Native sessions for the Fourier Series Calculate/Draw workflow.

use std::fmt::Write;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use serde::{Deserialize, Serialize};
use tiara_core::{
    ac_response::{Curve, Plot},
    analysis_request::StartingPoint,
    expression,
    fourier::{self, CoefficientFormat, Transform},
    simulator::Table,
    spice_netlist::{self, Analysis},
};

use super::analysis::RunTable;
use super::{AnalysisRun, Editor, PreparedAnalysis};

mod series_result;
mod spectrum;
pub(super) use series_result::{SeriesResult, polar_sample, series_points, series_title};
pub(super) use spectrum::SpectrumState;
pub use spectrum::{CompletedSpectrum, PreparedSpectrum, SpectrumDialog, SpectrumSettings};

static NEXT_TOKEN: AtomicU64 = AtomicU64::new(1);

fn token(kind: &str) -> String {
    format!(
        "{kind}-{}-{}",
        std::process::id(),
        NEXT_TOKEN.fetch_add(1, Ordering::Relaxed)
    )
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeriesSettings {
    pub start_time: String,
    pub base_frequency: String,
    pub samples: String,
    pub harmonics: String,
    pub format: CoefficientFormat,
    pub output: String,
    pub starting_point: StartingPoint,
}

impl Default for SeriesSettings {
    fn default() -> Self {
        Self {
            start_time: String::new(),
            base_frequency: String::new(),
            samples: "128".into(),
            harmonics: String::new(),
            format: CoefficientFormat::CosinePhase,
            output: String::new(),
            starting_point: StartingPoint::CalculateOperatingPoint,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeriesSource {
    pub page_id: String,
    pub curve: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct SeriesRepeat {
    pub source: Option<SeriesSource>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesDialog {
    pub id: String,
    pub settings: SeriesSettings,
    pub outputs: Vec<String>,
    pub source_name: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SeriesRow {
    pub harmonic: u32,
    pub frequency: f64,
    pub values: [Option<f64>; 2],
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesCalculation {
    pub id: String,
    pub columns: [&'static str; 2],
    pub rows: Vec<SeriesRow>,
    pub thd_percent: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
struct Sampling {
    start: f64,
    stop: f64,
    samples: u32,
    output: String,
    initial: StartingPoint,
}

fn number(label: &str, text: &str) -> Result<f64, String> {
    if text.len() > 256 {
        return Err(format!("{label} is too long"));
    }
    expression::evaluate(text)
        .ok()
        .filter(|value| value.is_finite())
        .ok_or_else(|| format!("{label} must be a finite number"))
}

fn sample_count(text: &str) -> Result<u32, String> {
    text.trim()
        .parse::<u32>()
        .ok()
        .filter(|count| (128..=65_536).contains(count) && count.is_power_of_two())
        .ok_or_else(|| "Number of samples must be one of 128 through 65536 powers of two".into())
}

fn transient_source(
    start: f64,
    stop: f64,
    samples: u32,
    initial: StartingPoint,
) -> Result<Analysis, String> {
    let interval = (stop - start) / f64::from(samples);
    if !interval.is_finite() || interval <= 0.0 || stop / interval > 1_000_000.0 {
        return Err("The sampling start requires too many transient integration steps".into());
    }
    Ok(Analysis::TransientConfigured {
        max_step: None,
        integration: None,
        start: "0".into(),
        stop: stop.to_string(),
        step: interval.to_string(),
        initial_state: initial.transient_initial_state(),
    })
}

impl SeriesSettings {
    fn sampling(&self) -> Result<(Sampling, u32), String> {
        let start = number("Sampling start time", &self.start_time)?;
        let frequency = number("Base frequency", &self.base_frequency)?;
        if start < 0.0 || frequency <= 0.0 {
            return Err(
                "Sampling start time must be non-negative and Base frequency must be positive"
                    .into(),
            );
        }
        let samples = sample_count(&self.samples)?;
        let harmonics = self
            .harmonics
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|count| (1..=(samples / 2).min(255)).contains(count))
            .ok_or("Number of harmonics must be between 1 and 255 and not exceed Nyquist")?;
        let stop = start + frequency.recip();
        if !stop.is_finite() || stop <= start {
            return Err("The Fourier sampling interval cannot be represented".into());
        }
        Ok((
            Sampling {
                start,
                stop,
                samples,
                output: self.output.clone(),
                initial: self.starting_point,
            },
            harmonics,
        ))
    }
}

#[derive(Debug, Clone)]
enum Origin {
    Circuit(Arc<PreparedAnalysis>),
    Page(String),
}

impl Origin {
    fn current(&self, editor: &Editor) -> bool {
        match self {
            Self::Circuit(prepared) => prepared.source_is_current(editor),
            Self::Page(id) => editor.result_pages.by_id(id).is_some(),
        }
    }
}

#[derive(Debug, Clone)]
struct Computed {
    transform: Arc<Transform>,
    sampling: Sampling,
    origin: Origin,
    engine: &'static str,
}

#[derive(Debug)]
struct Session {
    id: String,
    source: Option<SeriesSource>,
    cache: Option<Computed>,
    calculation: Option<(String, SeriesSettings)>,
    pending: Option<String>,
}

#[derive(Debug, Default)]
pub(super) struct SeriesState {
    pub(super) defaults: SeriesSettings,
    pub(super) repeat: Option<SeriesRepeat>,
    session: Option<Session>,
}

impl SeriesState {
    pub(super) fn reset(&mut self) {
        self.session = None;
    }
}

enum Work {
    Reuse(Computed),
    Circuit(Arc<PreparedAnalysis>),
    Existing(Table, String, &'static str),
}

pub struct PreparedSeries {
    session: String,
    settings: SeriesSettings,
    sampling: Sampling,
    work: Work,
    request: String,
}

pub struct CompletedSeries {
    session: String,
    request: String,
    settings: SeriesSettings,
    computed: Computed,
}

fn output_unit(output: &str) -> &'static str {
    if output.starts_with("I(") {
        "Current [A]"
    } else {
        "Voltage [V]"
    }
}

fn series_unit(format: CoefficientFormat, column: usize, output: &str) -> &'static str {
    if column == 1
        && !matches!(
            format,
            CoefficientFormat::SineCosine | CoefficientFormat::EffectiveComponents
        )
    {
        "Phase [deg]"
    } else {
        output_unit(output)
    }
}

const fn columns(format: CoefficientFormat) -> [&'static str; 2] {
    match format {
        CoefficientFormat::CosinePhase => ["Amplitude (D)", "Phase [deg]"],
        CoefficientFormat::ComplexPhase => ["Amplitude (C)", "Phase [deg]"],
        CoefficientFormat::SineCosine => ["Cosine component (A)", "Sine component (B)"],
        CoefficientFormat::RmsPhase => ["RMS amplitude", "Phase [deg]"],
        CoefficientFormat::EffectiveComponents => ["RMS cosine (Aeff)", "RMS sine (Beff)"],
    }
}

impl Editor {
    fn fourier_outputs(&self) -> Result<Vec<String>, String> {
        let document = self.sheet.document();
        let netlist = if self.native_file {
            spice_netlist::native_operating_point(document, "Fourier source")?
        } else {
            spice_netlist::of(document, "Fourier source")
        };
        let names = tiara_simulation::dc_solver::transient_output_columns(&netlist)
            .map_err(|error| error.to_string())?;
        Ok(names.into_iter().skip(1).collect())
    }

    pub(super) fn series_repeat_ready(&self) -> bool {
        self.series.repeat.as_ref().is_some_and(|repeat| {
            repeat
                .source
                .as_ref()
                .is_none_or(|source| self.series_source(source).is_ok())
        })
    }
    /// Opens a session with actual output choices. It does not run a simulation.
    /// # Errors
    /// Refuses unsupported circuits, missing pages and non-time source selections.
    pub fn open_series(&mut self, source: Option<SeriesSource>) -> Result<SeriesDialog, String> {
        let (outputs, source_name) = if let Some(source) = &source {
            let run = self.series_source(source)?;
            let output = run.table.columns[source.curve + 1].clone();
            (
                vec![output.clone()],
                Some(format!("{} · {output}", run.title)),
            )
        } else {
            (self.fourier_outputs()?, None)
        };
        let mut settings = self.series.defaults.clone();
        if !outputs.contains(&settings.output) || source.is_some() {
            settings.output = outputs.first().cloned().unwrap_or_default();
        }
        let id = token("series-session");
        self.series.session = Some(Session {
            id: id.clone(),
            source,
            cache: None,
            calculation: None,
            pending: None,
        });
        Ok(SeriesDialog {
            id,
            settings,
            outputs,
            source_name,
        })
    }

    fn series_source(&self, source: &SeriesSource) -> Result<&AnalysisRun, String> {
        let run = self
            .result_pages
            .by_id(&source.page_id)
            .ok_or("The Fourier source page no longer exists")?;
        if run.domain != "time"
            || source
                .curve
                .checked_add(1)
                .and_then(|column| run.table.columns.get(column))
                .is_none()
        {
            return Err("Fourier Series requires a selected time-domain curve".into());
        }
        Ok(run)
    }

    /// Prepares off-thread work and invalidates Draw for the previous calculation.
    /// # Errors
    /// Names invalid settings, expired sessions and unsupported source modes.
    pub fn prepare_series(
        &mut self,
        id: &str,
        settings: SeriesSettings,
    ) -> Result<PreparedSeries, String> {
        let session = self
            .series
            .session
            .as_ref()
            .filter(|session| session.id == id)
            .ok_or("The Fourier dialog session has expired")?;
        let (sampling, _) = settings.sampling()?;
        let reused = session
            .cache
            .as_ref()
            .filter(|cache| cache.sampling == sampling && cache.origin.current(self))
            .cloned();
        let work = if let Some(cache) = reused {
            Work::Reuse(cache)
        } else if let Some(source) = &session.source {
            let run = self.series_source(source)?;
            if settings.output != run.table.columns[source.curve + 1] {
                return Err("The existing Fourier source output cannot be changed".into());
            }
            Work::Existing(
                Table {
                    columns: run.table.columns.clone(),
                    rows: run.table.rows.clone(),
                },
                run.id.clone(),
                run.engine,
            )
        } else {
            let analysis = transient_source(
                sampling.start,
                sampling.stop,
                sampling.samples,
                sampling.initial,
            )?;
            let prepared = self.prepare_fourier_transient(analysis)?;
            if !self.fourier_outputs()?.contains(&settings.output) {
                return Err("Fourier Output must name an available transient signal".into());
            }
            Work::Circuit(Arc::new(prepared))
        };
        self.series.defaults = settings.clone();
        let request = token("series-work");
        if let Some(session) = &mut self.series.session {
            session.calculation = None;
            session.pending = Some(request.clone());
        }
        Ok(PreparedSeries {
            session: id.into(),
            request,
            settings,
            sampling,
            work,
        })
    }

    /// Commits a complete calculation only after source validation and clipboard output.
    /// # Errors
    /// Refuses late jobs, changed sources and clipboard failures without enabling Draw.
    pub fn accept_series(
        &mut self,
        completed: CompletedSeries,
        mut clipboard: impl FnMut(&str) -> Result<(), String>,
    ) -> Result<SeriesCalculation, String> {
        if !self.series.session.as_ref().is_some_and(|session| {
            session.id == completed.session && session.pending.as_ref() == Some(&completed.request)
        }) {
            return Err("The Fourier calculation has expired".into());
        }
        if !completed.computed.origin.current(self) {
            return Err("The Fourier source changed during calculation".into());
        }
        let (_, last) = completed.settings.sampling()?;
        let headings = columns(completed.settings.format);
        let rows: Vec<_> = completed
            .computed
            .transform
            .harmonics
            .iter()
            .take(last as usize + 1)
            .map(|bin| SeriesRow {
                harmonic: bin.order,
                frequency: bin.frequency,
                values: bin.representation(completed.settings.format),
            })
            .collect();
        let thd_percent = completed.computed.transform.thd_percent(last)?;
        let mut text = format!(
            "{}\r\nHarmonic\t{}\t{}\r\n",
            completed.settings.output, headings[0], headings[1]
        );
        for row in &rows {
            let _ = write!(
                text,
                "{}\t{}\t{}\r\n",
                row.harmonic,
                row.values[0].map_or_else(|| "—".into(), |value| value.to_string()),
                row.values[1].map_or_else(|| "—".into(), |value| value.to_string())
            );
        }
        let _ = write!(
            text,
            "Harmonic distortion\t{}\r\n",
            thd_percent.map_or_else(|| "—".into(), |value| format!("{value}%"))
        );
        clipboard(&text)?;
        let id = token("series-calculation");
        let session = self
            .series
            .session
            .as_mut()
            .ok_or("The Fourier dialog session has expired")?;
        session.cache = Some(completed.computed);
        session.calculation = Some((id.clone(), completed.settings));
        session.pending = None;
        Ok(SeriesCalculation {
            id,
            columns: headings,
            rows,
            thd_percent,
        })
    }

    /// Publishes the exact native calculation selected by Draw.
    /// # Errors
    /// Refuses stale tokens and changed or deleted source data.
    pub fn draw_series(
        &mut self,
        session_id: &str,
        calculation: &str,
        width: u8,
    ) -> Result<AnalysisRun, String> {
        let session = self
            .series
            .session
            .as_ref()
            .filter(|session| session.id == session_id)
            .ok_or("The Fourier dialog session has expired")?;
        let (_, settings) = session
            .calculation
            .as_ref()
            .filter(|(id, _)| id == calculation)
            .ok_or("Calculate the Fourier coefficients before Draw")?;
        let cache = session
            .cache
            .as_ref()
            .ok_or("Calculate the Fourier coefficients before Draw")?;
        if !cache.origin.current(self) {
            return Err("The Fourier source changed. Calculate the coefficients again.".into());
        }
        if width > 6 {
            return Err("Curve width must be between 0 and 6".into());
        }
        let (_, last) = settings.sampling()?;
        let bins = &cache.transform.harmonics[..=last as usize];
        let series = SeriesResult::new(
            settings.format,
            number("Base frequency", &settings.base_frequency)?,
        );
        let polar: Vec<_> = bins
            .iter()
            .map(|bin| polar_sample(f64::from(bin.order), bin.real, bin.imaginary))
            .collect();
        let headings = columns(settings.format);

        let plots = series
            .views()
            .into_iter()
            .enumerate()
            .map(|(column, view)| {
                Ok(Plot {
                    title: headings[column],
                    x_label: "Harmonic number".into(),
                    y_label: series_unit(settings.format, column, &settings.output).into(),
                    logarithmic: false,
                    logarithmic_y: false,
                    curves: vec![Curve {
                        name: settings.output.clone(),
                        points: series_points(view, 0.0, &polar)?,
                    }],
                })
            })
            .collect::<Result<_, String>>()?;
        let result = AnalysisRun {
            curve_groups: Vec::new(),
            output_groups: Vec::new(),
            processing: crate::editor::post_processor::Page::default(),
            sample_revision: None,
            speaker_audio: None,
            archive: None,
            fourier_series: Some(series),
            phasor_diagram: None,
            noise: None,
            nodal: crate::editor::analysis::NodalSamples::default(),
            id: token("fourier-result"),
            curve_width: width,
            title: "Fourier Series".into(),
            engine: cache.engine,
            summary: format!(
                "{} · {} samples · {last} harmonics",
                settings.output, cache.sampling.samples
            ),
            domain: "frequency",
            plots: Some(plots),
            table: RunTable {
                columns: vec![
                    "Harmonic".into(),
                    "Frequency [Hz]".into(),
                    "Real coefficient".into(),
                    "Imaginary coefficient".into(),
                ],
                rows: bins
                    .iter()
                    .map(|bin| vec![f64::from(bin.order), bin.frequency, bin.real, bin.imaginary])
                    .collect(),
            },
        };
        let source = session.source.clone();
        self.result_pages.publish(result.clone())?;
        self.series.reset();
        self.series.repeat = Some(SeriesRepeat { source });
        self.symbolic.repeat = None;
        self.spectrum.repeat = false;
        Ok(result)
    }

    /// Releases only the named session; late cancellation cannot close a newer one.
    pub fn cancel_series(&mut self, id: &str) {
        if self
            .series
            .session
            .as_ref()
            .is_some_and(|session| session.id == id)
        {
            self.series.reset();
        }
    }
}

impl PreparedSeries {
    /// Executes native solver/transform work without holding the editor lock.
    /// # Errors
    /// Returns named source, solver, sampling and transform failures.
    pub fn execute(self) -> Result<CompletedSeries, String> {
        let computed = match self.work {
            Work::Reuse(cache) => cache,
            Work::Circuit(prepared) => {
                let run = prepared.execute()?;
                let table = Table {
                    columns: run.table.columns,
                    rows: run.table.rows,
                };
                let transform = fourier::from_table(
                    &table,
                    &self.sampling.output,
                    self.sampling.start,
                    self.sampling.stop,
                    self.sampling.samples as usize,
                    false,
                )?;
                Computed {
                    transform: Arc::new(transform),
                    sampling: self.sampling,
                    origin: Origin::Circuit(prepared),
                    engine: run.engine,
                }
            }
            Work::Existing(table, id, engine) => {
                let transform = fourier::from_table(
                    &table,
                    &self.sampling.output,
                    self.sampling.start,
                    self.sampling.stop,
                    self.sampling.samples as usize,
                    false,
                )?;
                Computed {
                    transform: Arc::new(transform),
                    sampling: self.sampling,
                    origin: Origin::Page(id),
                    engine,
                }
            }
        };
        Ok(CompletedSeries {
            session: self.session,
            request: self.request,
            settings: self.settings,
            computed,
        })
    }
}

#[cfg(test)]
#[path = "fourier_tests.rs"]
mod fourier_tests;
