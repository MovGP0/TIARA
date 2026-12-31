//! Frequency Spectrum settings, transient source and result publication.

use std::ops::Range;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tiara_core::{
    ac_response::{Curve, Plot},
    analysis_request::StartingPoint,
    fourier::{SpectrumBin, SpectrumMode, SpectrumOptions, WindowFunction, unwrap_spectrum_phase},
    simulator::Table,
};

use crate::analysis_options::DEFAULT_NUMERIC_PRECISION;

use super::{
    AnalysisRun, Editor, PreparedAnalysis, RunTable, SeriesSource, sample_count, schematic_value,
    token, transient_source,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Scale {
    Linear,
    LinearDb,
    Logarithmic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Diagram {
    ComplexAmplitude,
    Phase,
    Real,
    Imaginary,
    Energy,
    Amplitude,
}

impl Diagram {
    const fn title(self) -> &'static str {
        match self {
            Self::ComplexAmplitude => "Complex Amplitude",
            Self::Phase => "Phase",
            Self::Real => "Real part",
            Self::Imaginary => "Imaginary part",
            Self::Energy => "Energy spectrum",
            Self::Amplitude => "Amplitude",
        }
    }

    const fn y_label(self, scale: Scale, mode: SpectrumMode, unit: Unit) -> &'static str {
        if matches!(self, Self::Phase) {
            return "Phase [deg]";
        }
        if matches!(scale, Scale::LinearDb) {
            return "Level [dB]";
        }
        match (self, mode, unit) {
            (Self::Energy, SpectrumMode::SpectralDensity, Unit::Voltage) => "Energy [V²·s²]",
            (Self::Energy, SpectrumMode::SpectralDensity, Unit::Current) => "Energy [A²·s²]",
            (Self::Energy, SpectrumMode::Spectrum, Unit::Voltage) => "Energy [V²]",
            (Self::Energy, SpectrumMode::Spectrum, Unit::Current) => "Energy [A²]",
            (Self::Energy, _, Unit::Mixed) => "Energy spectrum",
            (_, SpectrumMode::SpectralDensity, Unit::Voltage) => "Spectral density [V/Hz]",
            (_, SpectrumMode::SpectralDensity, Unit::Current) => "Spectral density [A/Hz]",
            (_, SpectrumMode::Spectrum, Unit::Voltage) => "Amplitude [V]",
            (_, SpectrumMode::Spectrum, Unit::Current) => "Amplitude [A]",
            (_, SpectrumMode::SpectralDensity, Unit::Mixed) => "Spectral density",
            (_, SpectrumMode::Spectrum, Unit::Mixed) => "Amplitude",
        }
    }

    fn value(self, bin: SpectrumBin, threshold: f64, scale: Scale, reference: f64) -> Option<f64> {
        let amplitude = if bin.frequency > threshold {
            bin.magnitude * 2.0
        } else {
            bin.magnitude
        };
        let value = match self {
            Self::Phase => return Some(bin.phase_radians.to_degrees()),
            Self::Real => bin.real,
            Self::Imaginary => bin.imaginary,
            // FUN_01CCB6D0 squares the doubled magnitude only above the threshold.
            Self::Energy if bin.frequency > threshold => amplitude * amplitude,
            Self::ComplexAmplitude | Self::Energy => bin.magnitude,
            Self::Amplitude => amplitude,
        };
        let value = match scale {
            // FUN_00C44470 with the reference and fallback used by the spectrum readers.
            Scale::LinearDb if value > 0.0 => 20.0 * (value.log10() - reference.log10()),
            Scale::LinearDb => -100.0,
            Scale::Logarithmic if value <= 0.0 => return None,
            Scale::Linear | Scale::Logarithmic => value,
        };
        value.is_finite().then_some(value)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpectrumSettings {
    start_time: String,
    end_time: String,
    minimum_frequency: String,
    maximum_frequency: String,
    samples: String,
    window: WindowFunction,
    mode: SpectrumMode,
    scale: Scale,
    reference_voltage: String,
    phase_correction: bool,
    diagrams: Vec<Diagram>,
    output: String,
    starting_point: StartingPoint,
}

impl Default for SpectrumSettings {
    fn default() -> Self {
        Self {
            start_time: "0".into(),
            end_time: "1u".into(),
            minimum_frequency: "0".into(),
            maximum_frequency: String::new(),
            samples: "4096".into(),
            window: WindowFunction::Uniform,
            mode: SpectrumMode::SpectralDensity,
            scale: Scale::Linear,
            reference_voltage: "1".into(),
            phase_correction: true,
            diagrams: vec![Diagram::ComplexAmplitude],
            output: String::new(),
            starting_point: StartingPoint::CalculateOperatingPoint,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpectrumDialog {
    id: String,
    settings: SpectrumSettings,
    outputs: Vec<String>,
    source_name: Option<String>,
}

#[derive(Debug, Default)]
pub struct SpectrumState {
    defaults: SpectrumSettings,
    curve_defaults: Option<SpectrumSettings>,
    session: Option<SpectrumSession>,
    pub repeat: bool,
}

#[derive(Debug)]
struct SpectrumSession {
    id: String,
    request: Option<String>,
    curve: Option<ResultCurve>,
}

#[derive(Debug, Clone)]
struct ResultCurve {
    page: Arc<AnalysisRun>,
    column: usize,
}

impl ResultCurve {
    fn output(&self) -> &str {
        &self.page.table.columns[self.column]
    }

    fn bounds(&self) -> Result<(f64, f64), String> {
        let rows = &self.page.table.rows;
        let first = rows.first().and_then(|row| row.first()).copied();
        let last = rows.last().and_then(|row| row.first()).copied();
        match (first, last) {
            (Some(start), Some(stop))
                if start.is_finite() && stop.is_finite() && stop > start.max(0.0) =>
            {
                Ok((start.max(0.0), stop))
            }
            _ => Err("The Spectrum source curve has no usable time interval".into()),
        }
    }

    fn validate(&self, editor: &Editor) -> Result<(), String> {
        if editor
            .result_pages
            .snapshot(&self.page.id)
            .is_some_and(|page| Arc::ptr_eq(page, &self.page))
        {
            Ok(())
        } else {
            Err("The Spectrum source curve changed or was removed".into())
        }
    }

    fn table(&self) -> Result<Table, String> {
        let rows = self
            .page
            .table
            .rows
            .iter()
            .map(|row| {
                let time = row
                    .first()
                    .ok_or("The Spectrum source curve has a missing time sample")?;
                let value = row
                    .get(self.column)
                    .ok_or("The Spectrum source curve has a missing signal sample")?;
                Ok(vec![*time, *value])
            })
            .collect::<Result<_, String>>()?;
        Ok(Table {
            columns: vec!["time".into(), self.output().into()],
            rows,
        })
    }
}

enum Source {
    Circuit(Box<PreparedAnalysis>),
    Curve(ResultCurve),
}

#[derive(Debug, Clone, Copy)]
struct Band {
    minimum: f64,
    maximum: f64,
    reference: f64,
    precision: u8,
}

impl SpectrumSettings {
    fn fit_to_curve(&mut self, start: f64, stop: f64, native: bool) {
        let lower = schematic_value("Sampling start time", &self.start_time, native)
            .unwrap_or(start)
            .max(start);
        let upper = schematic_value("Sampling end time", &self.end_time, native)
            .unwrap_or(stop)
            .min(stop);
        let (lower, upper) = if lower < upper {
            (lower, upper)
        } else {
            (start, stop)
        };
        self.start_time = lower.to_string();
        self.end_time = upper.to_string();
        if self.sampling(DEFAULT_NUMERIC_PRECISION, native).is_err() {
            self.minimum_frequency = "0".into();
            self.maximum_frequency.clear();
        }
    }

    fn sampling(&self, precision: u8, native: bool) -> Result<(SpectrumOptions, Band), String> {
        let number = |name, text: &str| schematic_value(name, text, native);
        let start = number("Sampling start time", &self.start_time)?;
        let stop = number("Sampling end time", &self.end_time)?;
        let samples = sample_count(&self.samples)?;
        let nyquist = (f64::from(samples) / 2.0) / (stop - start);
        if start < 0.0 || stop <= start || !nyquist.is_finite() || nyquist <= 0.0 {
            return Err(
                "Sampling end time must follow a nonnegative start time with a finite sample rate"
                    .into(),
            );
        }
        let minimum = number("Minimum frequency", &self.minimum_frequency)?;
        let maximum = if self.maximum_frequency.trim().is_empty() {
            nyquist
        } else {
            number("Maximum frequency", &self.maximum_frequency)?
        };
        if minimum < 0.0
            || maximum <= minimum
            || maximum / nyquist > 8.0_f64.mul_add(f64::EPSILON, 1.0)
        {
            return Err(format!(
                "Frequency range must increase from a nonnegative minimum to at most the Nyquist frequency ({nyquist:.6e} Hz)"
            ));
        }
        let reference = number("Reference voltage", &self.reference_voltage)?;
        if reference <= 0.0 {
            return Err("Reference voltage must be positive".into());
        }
        Ok((
            SpectrumOptions {
                start,
                stop,
                samples,
                window: self.window,
                mode: self.mode,
                endpoint_correction: self.phase_correction,
            },
            Band {
                minimum,
                maximum: maximum.min(nyquist),
                reference,
                precision,
            },
        ))
    }
}

pub struct PreparedSpectrum {
    request: String,
    session: String,
    settings: SpectrumSettings,
    options: SpectrumOptions,
    band: Band,
    outputs: Vec<String>,
    source: Source,
}

pub struct CompletedSpectrum {
    request: String,
    session: String,
    settings: SpectrumSettings,
    source: Source,
    transient: Option<AnalysisRun>,
    result: Option<AnalysisRun>,
}

impl Editor {
    /// # Errors
    /// Refuses sources without available transient outputs.
    pub fn open_spectrum(
        &mut self,
        source: Option<SeriesSource>,
    ) -> Result<SpectrumDialog, String> {
        let mut settings = self.spectrum.defaults.clone();
        let (outputs, source_name, curve) = if let Some(source) = source {
            if let Some(defaults) = &self.spectrum.curve_defaults {
                settings = defaults.clone();
            }
            let page = self
                .result_pages
                .snapshot(&source.page_id)
                .ok_or("The Spectrum source page no longer exists")?;
            let column = source
                .curve
                .checked_add(1)
                .filter(|&column| column < page.table.columns.len())
                .ok_or("Fourier Spectrum requires a selected time-domain curve")?;
            if page.domain != "time"
                || page.plots.is_some()
                || !page
                    .table
                    .columns
                    .first()
                    .is_some_and(|name| name.eq_ignore_ascii_case("time"))
            {
                return Err("Fourier Spectrum requires a selected time-domain curve".into());
            }
            let curve = ResultCurve {
                page: Arc::clone(page),
                column,
            };
            let (start, stop) = curve.bounds()?;
            if self.spectrum.curve_defaults.is_none() {
                settings.start_time = start.to_string();
                settings.end_time = stop.to_string();
            }
            settings.fit_to_curve(start, stop, self.native_file);
            settings.output = curve.output().into();
            let name = format!("{} · {}", page.title, settings.output);
            (vec![settings.output.clone()], Some(name), Some(curve))
        } else {
            let outputs = self.fourier_outputs()?;
            if outputs.is_empty() {
                return Err("There are no transient outputs available for Fourier Spectrum".into());
            }
            if !outputs.contains(&settings.output) {
                settings.output.clear();
            }
            (outputs, None, None)
        };
        let id = token("spectrum-session");
        self.spectrum.session = Some(SpectrumSession {
            id: id.clone(),
            request: None,
            curve,
        });
        Ok(SpectrumDialog {
            id,
            settings,
            outputs,
            source_name,
        })
    }

    /// # Errors
    /// Refuses expired dialogs, invalid settings and incompatible circuit sources.
    pub fn prepare_spectrum(
        &mut self,
        session: &str,
        settings: SpectrumSettings,
        precision: u8,
    ) -> Result<PreparedSpectrum, String> {
        let active = self
            .spectrum
            .session
            .as_ref()
            .filter(|active| active.id == session)
            .ok_or("The Spectrum dialog session has expired")?;
        let (options, band) = settings.sampling(precision, self.native_file)?;
        let (source, outputs) = if let Some(curve) = &active.curve {
            curve.validate(self)?;
            if settings.output != curve.output() {
                return Err("The selected Spectrum output cannot be changed".into());
            }
            let (start, stop) = curve.bounds()?;
            if options.start < start || options.stop > stop {
                return Err("The source curve does not cover the Fourier sampling interval".into());
            }
            (Source::Curve(curve.clone()), vec![settings.output.clone()])
        } else {
            self.prepare_circuit_spectrum(&settings, options)?
        };
        let request = token("spectrum-work");
        if let Some(active) = &mut self.spectrum.session {
            active.request = Some(request.clone());
        }
        Ok(PreparedSpectrum {
            request,
            session: session.into(),
            settings,
            options,
            band,
            outputs,
            source,
        })
    }

    fn prepare_circuit_spectrum(
        &self,
        settings: &SpectrumSettings,
        options: SpectrumOptions,
    ) -> Result<(Source, Vec<String>), String> {
        let mut outputs = self.fourier_outputs()?;
        if !settings.output.is_empty() {
            outputs.retain(|name| name == &settings.output);
        }
        if outputs.is_empty() {
            return Err("Spectrum output must name an available transient signal".into());
        }
        let count = outputs
            .len()
            .saturating_mul(usize::try_from(options.samples).map_err(|error| error.to_string())?);
        if count > 1_000_000 {
            return Err("Select fewer Spectrum outputs or samples".into());
        }
        let source = self.prepare_fourier_transient(transient_source(
            options.start,
            options.stop,
            options.samples,
            settings.starting_point,
        )?)?;
        Ok((Source::Circuit(Box::new(source)), outputs))
    }

    /// # Errors
    /// Refuses stale calculations and changed source circuits before publishing.
    pub fn finish_spectrum(
        &mut self,
        completed: CompletedSpectrum,
        width: u8,
    ) -> Result<super::super::AnalysisStatus, String> {
        if !self.spectrum.session.as_ref().is_some_and(|active| {
            active.id == completed.session && active.request.as_deref() == Some(&completed.request)
        }) {
            return Err("The Spectrum calculation has expired".into());
        }
        match &completed.source {
            Source::Circuit(source) if !source.source_is_current(self) => {
                return Err("The Spectrum source circuit changed during calculation".into());
            }
            Source::Circuit(_) => {}
            Source::Curve(curve) => curve.validate(self)?,
        }
        if let Some(mut transient) = completed.transient {
            transient.curve_width = width;
            self.result_pages.publish(transient)?;
            self.spectrum.repeat = true;
            self.symbolic.repeat = None;
            self.series.repeat = None;
        }
        if let Some(mut result) = completed.result {
            result.curve_width = width;
            self.result_pages.publish(result)?;
        }
        if matches!(completed.source, Source::Circuit(_)) {
            self.spectrum.defaults = completed.settings;
        } else {
            self.spectrum.curve_defaults = Some(completed.settings);
        }
        self.cancel_spectrum(&completed.session);
        Ok(self.analysis_status())
    }

    pub fn cancel_spectrum(&mut self, session: &str) {
        if self
            .spectrum
            .session
            .as_ref()
            .is_some_and(|active| active.id == session)
        {
            self.spectrum.session = None;
        }
    }
}

impl PreparedSpectrum {
    /// # Errors
    /// Reports transient-source, Fourier transform and result errors.
    pub fn execute(self) -> Result<CompletedSpectrum, String> {
        let (transient, result) = match &self.source {
            Source::Circuit(source) => {
                let transient = source.execute()?;
                let result = if self.settings.diagrams.is_empty() {
                    None
                } else {
                    let table = Table {
                        columns: transient.table.columns.clone(),
                        rows: transient.table.rows.clone(),
                    };
                    Some(self.transform(&table, transient.engine)?)
                };
                (Some(transient), result)
            }
            Source::Curve(curve) => {
                let result = self.transform(&curve.table()?, curve.page.engine)?;
                (None, (!self.settings.diagrams.is_empty()).then_some(result))
            }
        };
        Ok(CompletedSpectrum {
            request: self.request,
            session: self.session,
            settings: self.settings,
            source: self.source,
            transient,
            result,
        })
    }

    fn transform(&self, table: &Table, engine: &'static str) -> Result<AnalysisRun, String> {
        build_result(
            table,
            &self.outputs,
            &self.settings,
            self.options,
            self.band,
            engine,
        )
    }
}

#[derive(Clone, Copy)]
enum Unit {
    Voltage,
    Current,
    Mixed,
}

fn build_result(
    table: &Table,
    outputs: &[String],
    settings: &SpectrumSettings,
    options: SpectrumOptions,
    band: Band,
    engine: &'static str,
) -> Result<AnalysisRun, String> {
    let unit = if outputs.iter().all(|name| name.starts_with("V(")) {
        Unit::Voltage
    } else if outputs.iter().all(|name| name.starts_with("I(")) {
        Unit::Current
    } else {
        Unit::Mixed
    };
    let mut plots: Vec<_> = [
        Diagram::ComplexAmplitude,
        Diagram::Phase,
        Diagram::Real,
        Diagram::Imaginary,
        Diagram::Energy,
        Diagram::Amplitude,
    ]
    .into_iter()
    .filter(|kind| settings.diagrams.contains(kind))
    .map(|kind| {
        (
            kind,
            Plot {
                title: kind.title(),
                x_label: "Frequency [Hz]".into(),
                y_label: kind.y_label(settings.scale, settings.mode, unit).into(),
                logarithmic: false,
                logarithmic_y: settings.scale == Scale::Logarithmic && kind != Diagram::Phase,
                curves: Vec::new(),
            },
        )
    })
    .collect();
    let mut columns = vec!["Frequency [Hz]".into()];
    let mut rows = Vec::new();
    for (index, output) in outputs.iter().enumerate() {
        let mut transform = options.transform_table(table, output)?;
        let range = provider_band(&transform.bins, band, options);
        let bins = &mut transform.bins[range];
        unwrap_spectrum_phase(bins);
        if index == 0 {
            rows = bins.iter().map(|bin| vec![bin.frequency]).collect();
        }
        columns.extend([format!("{output} real"), format!("{output} imaginary")]);
        for (row, bin) in rows.iter_mut().zip(bins.iter()) {
            row.extend([bin.real, bin.imaginary]);
        }
        for (kind, plot) in &mut plots {
            plot.curves.push(Curve {
                name: output.clone(),
                points: bins
                    .iter()
                    .map(|&bin| {
                        kind.value(
                            bin,
                            transform.doubling_threshold,
                            settings.scale,
                            band.reference,
                        )
                        .map(|value| [bin.frequency, value])
                    })
                    .collect(),
            });
        }
    }
    Ok(AnalysisRun {
        curve_groups: Vec::new(),
        output_groups: Vec::new(),
        processing: crate::editor::post_processor::Page::default(),
        sample_revision: None,
        speaker_audio: None,
        archive: None,
        fourier_series: None,
        phasor_diagram: None,
        noise: None,
        nodal: crate::editor::analysis::NodalSamples::default(),
        id: token("spectrum-result"),
        curve_width: 0,
        title: "Fourier Spectrum".into(),
        engine,
        summary: format!("{} samples · {} outputs", options.samples, outputs.len()),
        domain: "frequency",
        table: RunTable { columns, rows },
        plots: Some(plots.into_iter().map(|(_, plot)| plot).collect()),
    })
}

fn provider_band(bins: &[SpectrumBin], band: Band, options: SpectrumOptions) -> Range<usize> {
    // FUN_0114D430 rounds in bin-index space. The Default Precision byte
    // tolerates an upper bound just above an integer bin before adding a row.
    let duration = options.stop - options.start;
    let tolerance = 10.0_f64.powi(-i32::from(band.precision));
    let first = (band.minimum * duration).trunc();
    let upper_bin = band.maximum * duration;
    let last = ((upper_bin - tolerance) + 1.0).trunc();
    let start = bins.partition_point(|bin| f64::from(bin.order) < first);
    let end = bins.partition_point(|bin| f64::from(bin.order) <= last);
    let maximum_rows = usize::try_from(options.samples / 2).unwrap_or(usize::MAX);
    start..end.min(start.saturating_add(maximum_rows))
}

#[cfg(test)]
mod tests;
