//! Shared Fourier transforms consume only a complete editor transient table.
use super::{Series, Spectrum, Trace};
use tiara_core::{
    expression,
    fourier::{self, CoefficientFormat, SpectrumMode, SpectrumOptions},
    simulator::Table,
};

fn field(text: &str, name: &str, fallback: f64) -> Result<f64, String> {
    if text.trim().is_empty() {
        return Ok(fallback);
    }
    if text.len() <= 256
        && let Ok(value) = expression::evaluate(text)
        && value.is_finite()
    {
        return Ok(value);
    }
    Err(format!("{name} must be a finite number."))
}

fn input(
    table: &Table,
    output: &mut String,
    samples: u32,
    start: &str,
) -> Result<(f64, f64, &'static str), String> {
    if !(128..=65_536).contains(&samples) || !samples.is_power_of_two() {
        return Err("Select a power of two from 128 through 65536 samples.".into());
    }
    if output.is_empty() {
        output.clone_from(table.columns.get(1).ok_or("Select a transient output.")?);
    }
    let unit = if output.trim_start_matches("Excitation ").starts_with("V(") {
        "V"
    } else {
        "A"
    };
    let first = table
        .rows
        .first()
        .and_then(|r| r.first())
        .ok_or("No transient samples.")?;
    let last = table
        .rows
        .last()
        .and_then(|r| r.first())
        .ok_or("No transient samples.")?;
    Ok((field(start, "Start time", *first)?, *last, unit))
}

fn labels(format: CoefficientFormat, unit: &str) -> Vec<String> {
    let (a, b) = match format {
        CoefficientFormat::CosinePhase => ("Amplitude", None),
        CoefficientFormat::ComplexPhase => ("Complex magnitude", None),
        CoefficientFormat::SineCosine => ("Cosine", Some("Sine")),
        CoefficientFormat::RmsPhase => ("RMS amplitude", None),
        CoefficientFormat::EffectiveComponents => ("RMS cosine", Some("RMS sine")),
    };
    vec![
        "Frequency [Hz]".into(),
        format!("{a} [{unit}]"),
        b.map_or_else(|| "Phase [deg]".into(), |label| format!("{label} [{unit}]")),
    ]
}

impl Series {
    pub(super) fn calculate(&mut self, table: &Table) -> Result<Trace, String> {
        let (start, end, unit) = input(table, &mut self.output, self.samples, &self.start)?;
        let stop = if self.base_frequency.trim().is_empty() {
            end
        } else {
            let hz = field(&self.base_frequency, "Base frequency", 0.)?;
            if hz <= 0. {
                return Err("Base frequency must be positive.".into());
            }
            start + hz.recip()
        };
        let transform = fourier::from_table(
            table,
            &self.output,
            start,
            stop,
            self.samples as usize,
            false,
        )?;
        let last = self.harmonics.unwrap_or(self.samples / 2);
        let thd_percent = transform.thd_percent(last)?;
        let rows = transform
            .harmonics
            .iter()
            .take(last as usize + 1)
            .map(|bin| {
                let [a, b] = bin.representation(self.format);
                vec![Some(bin.frequency), a, b]
            })
            .collect();
        Ok(Trace {
            columns: labels(self.format, unit),
            rows,
            start,
            stop,
            thd_percent,
        })
    }
}

impl Spectrum {
    pub(super) fn calculate(&mut self, table: &Table) -> Result<Trace, String> {
        let (start, end, unit) = input(table, &mut self.output, self.samples, &self.start)?;
        let stop = field(&self.stop, "End time", end)?;
        let options = SpectrumOptions {
            start,
            stop,
            samples: self.samples,
            window: self.window,
            mode: self.mode,
            endpoint_correction: self.phase_correction,
        };
        let mut transform = options.transform_table(table, &self.output)?;
        fourier::unwrap_spectrum_phase(&mut transform.bins);
        let suffix = if self.mode == SpectrumMode::SpectralDensity {
            "/Hz"
        } else {
            ""
        };
        let columns = vec![
            "Frequency [Hz]".into(),
            format!("Complex magnitude [{unit}{suffix}]"),
            "Phase [deg]".into(),
            format!("Real [{unit}{suffix}]"),
            format!("Imaginary [{unit}{suffix}]"),
            format!("Amplitude [{unit}{suffix}]"),
        ];
        let rows = transform
            .bins
            .iter()
            .map(|bin| {
                let amplitude = if bin.frequency > transform.doubling_threshold {
                    bin.magnitude * 2.
                } else {
                    bin.magnitude
                };
                vec![
                    Some(bin.frequency),
                    Some(bin.magnitude),
                    Some(bin.phase_radians.to_degrees()),
                    Some(bin.real),
                    Some(bin.imaginary),
                    amplitude.is_finite().then_some(amplitude),
                ]
            })
            .collect();
        Ok(Trace {
            columns,
            rows,
            start,
            stop,
            thd_percent: None,
        })
    }
}
