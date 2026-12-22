//! Real-sample Fourier calculations shared by desktop adapters.
//!
//! Coefficients are DFT/N. Samples cover [start, stop); the stop sample is not
//! repeated. Positive interior bins have two conjugate partners. DC and Nyquist
//! each have one. Ordinary power/energy density stays separate from the
//! recovered Spectrum provider's time-step scaling and endpoint correction.

use crate::simulator::Table;
use serde::{Deserialize, Serialize};

mod taper;
pub use taper::{WindowFactors, WindowFunction, WindowedTransform};
mod spectrum;
pub use spectrum::{
    SpectrumBin, SpectrumMode, SpectrumOptions, SpectrumTransform, unwrap_spectrum_phase,
};

pub const MAX_SAMPLES: usize = 65_536;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CoefficientFormat {
    CosinePhase,
    ComplexPhase,
    SineCosine,
    RmsPhase,
    EffectiveComponents,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Harmonic {
    pub order: u32,
    pub frequency: f64,
    pub real: f64,
    pub imaginary: f64,
    pub amplitude: f64,
    pub cosine: f64,
    pub sine: f64,
    pub phase_degrees: Option<f64>,
    /// RMS over the discrete samples. Nyquist is a unique bin, like DC.
    pub rms: f64,
    pub effective_cosine: f64,
    pub effective_sine: f64,
}

impl Harmonic {
    /// Returns the two series-table values without another transform.
    /// Follows `FUN_011418c0`: all non-DC rows, including Nyquist, use the
    /// recovered D/RMS factors. This differs from unique-bin spectrum scaling.
    #[must_use]
    pub fn representation(self, format: CoefficientFormat) -> [Option<f64>; 2] {
        let magnitude = self.real.hypot(self.imaginary);
        let amplitude_factor = if self.order == 0 { 1.0 } else { 2.0 };
        let rms_factor = if self.order == 0 {
            1.0
        } else {
            std::f64::consts::SQRT_2
        };
        match format {
            CoefficientFormat::CosinePhase => {
                [finite(amplitude_factor * magnitude), self.phase_degrees]
            }
            CoefficientFormat::ComplexPhase => {
                [Some(self.real.hypot(self.imaginary)), self.phase_degrees]
            }
            CoefficientFormat::SineCosine => [
                finite(amplitude_factor * self.real),
                finite(-2.0 * self.imaginary),
            ],
            CoefficientFormat::RmsPhase => [finite(rms_factor * magnitude), self.phase_degrees],
            CoefficientFormat::EffectiveComponents => [
                finite(rms_factor * self.real),
                finite(-std::f64::consts::SQRT_2 * self.imaginary),
            ],
        }
    }
}

fn finite(value: f64) -> Option<f64> {
    value.is_finite().then_some(value)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Transform {
    pub sample_count: u32,
    pub start: f64,
    pub stop: f64,
    pub harmonics: Vec<Harmonic>,
    /// None means that a positive value cannot be represented as finite f64.
    pub mean_square: Option<f64>,
    pub energy: Option<f64>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct SpectralDensity {
    pub frequency: f64,
    /// One-sided power per Hz, including the conjugate partner of interior bins.
    pub power: Option<f64>,
    /// One-sided energy per Hz. This is power density times the window duration.
    pub energy: Option<f64>,
}

/// Samples one output from an actual transient solver table and transforms it.
/// # Errors
/// Refuses non-time tables, ambiguous outputs, malformed rows and invalid windows.
pub fn from_table(
    table: &Table,
    output: &str,
    start: f64,
    stop: f64,
    samples: usize,
    phase_correction: bool,
) -> Result<Transform, String> {
    from_table_windowed(
        table,
        output,
        start,
        stop,
        samples,
        phase_correction,
        WindowFunction::Uniform,
    )
    .map(|result| result.transform)
}

/// Samples a real transient output before applying a periodic Spectrum window.
/// The result retains raw DFT/N coefficients and separate window factors.
/// # Errors
/// Refuses invalid source data, sampling limits and non-finite coefficients.
pub fn from_table_windowed(
    table: &Table,
    output: &str,
    start: f64,
    stop: f64,
    samples: usize,
    phase_correction: bool,
    function: WindowFunction,
) -> Result<WindowedTransform, String> {
    let values = table_samples(table, output, start, stop, samples)?;
    function.transform(&values, start, stop, phase_correction)
}

fn table_samples(
    table: &Table,
    output: &str,
    start: f64,
    stop: f64,
    samples: usize,
) -> Result<Vec<f64>, String> {
    if table
        .columns
        .first()
        .is_none_or(|name| !name.eq_ignore_ascii_case("time"))
    {
        return Err("Fourier analysis requires a time-domain source table".into());
    }
    let outputs: Vec<_> = table
        .columns
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(_, name)| *name == output)
        .map(|(index, _)| index)
        .collect();
    if outputs.len() != 1 {
        return Err(format!(
            "Fourier output must name one available signal: {output}"
        ));
    }
    if table
        .rows
        .iter()
        .any(|row| row.len() != table.columns.len() || row.iter().any(|value| !value.is_finite()))
    {
        return Err("The Fourier source table is incomplete or non-finite".into());
    }
    let points: Vec<_> = table
        .rows
        .iter()
        .map(|row| [row[0], row[outputs[0]]])
        .collect();
    resample(&points, start, stop, samples)
}

fn count(samples: usize) -> Result<u32, String> {
    if !(2..=MAX_SAMPLES).contains(&samples) || !samples.is_power_of_two() {
        return Err(format!(
            "Fourier sample count must be a power of two between 2 and {MAX_SAMPLES}"
        ));
    }
    u32::try_from(samples).map_err(|_| "Too many Fourier samples".into())
}

fn window(start: f64, stop: f64, samples: usize) -> Result<(u32, f64), String> {
    let number = count(samples)?;
    let duration = stop - start;
    let interval = duration / f64::from(number);
    if !start.is_finite()
        || !stop.is_finite()
        || !duration.is_finite()
        || duration <= 0.0
        || !interval.is_finite()
        || interval <= 0.0
    {
        return Err(
            "Fourier sampling limits must have a finite, positive, representable interval".into(),
        );
    }
    let mut previous = start;
    for sample in 1..number {
        let at = interval.mul_add(f64::from(sample), start);
        if at <= previous || at >= stop {
            return Err("The Fourier interval cannot represent distinct sample times".into());
        }
        previous = at;
    }
    Ok((number, duration))
}

/// Linearly samples an increasing finite provider, without extrapolation.
/// # Errors
/// Refuses incomplete coverage, invalid points and unrepresentable sampling.
pub fn resample(
    points: &[[f64; 2]],
    start: f64,
    stop: f64,
    samples: usize,
) -> Result<Vec<f64>, String> {
    let (number, duration) = window(start, stop, samples)?;
    if points.len() < 2
        || points.iter().flatten().any(|value| !value.is_finite())
        || points
            .windows(2)
            .any(|pair| pair[0][0] >= pair[1][0] || !(pair[1][0] - pair[0][0]).is_finite())
    {
        return Err("Fourier source points must be finite and strictly increasing in time".into());
    }
    if points[0][0] > start || points[points.len() - 1][0] < stop {
        return Err("The source curve does not cover the Fourier sampling interval".into());
    }
    let mut result = Vec::with_capacity(samples);
    let mut index = 0;
    for sample in 0..number {
        let at = (duration / f64::from(number)).mul_add(f64::from(sample), start);
        while index + 1 < points.len() - 1 && points[index + 1][0] < at {
            index += 1;
        }
        let left = points[index];
        let right = points[index + 1];
        let fraction = (at - left[0]) / (right[0] - left[0]);
        // A convex combination avoids overflowing the difference of opposite Y values.
        let value = (1.0 - fraction).mul_add(left[1], fraction * right[1]);
        if !value.is_finite() {
            return Err("The interpolated Fourier value exceeds the finite number range".into());
        }
        result.push(value);
    }
    Ok(result)
}

/// Computes every non-negative bin with a radix-two FFT. No drawing is done.
/// # Errors
/// Refuses invalid inputs and coefficients outside the finite numeric range.
pub fn transform(
    samples: &[f64],
    start: f64,
    stop: f64,
    phase_correction: bool,
) -> Result<Transform, String> {
    let (number, duration) = window(start, stop, samples.len())?;
    if samples.iter().any(|value| !value.is_finite()) {
        return Err("Fourier samples must be finite".into());
    }
    let scale = samples
        .iter()
        .fold(0.0_f64, |maximum, sample| maximum.max(sample.abs()));
    let mut real: Vec<_> = samples
        .iter()
        .map(|sample| {
            if scale > 0.0 {
                sample / scale / f64::from(number)
            } else {
                0.0
            }
        })
        .collect();
    let mut imaginary = vec![0.0; samples.len()];
    fft(&mut real, &mut imaginary);
    let origin = if phase_correction {
        start.rem_euclid(duration) / duration
    } else {
        0.0
    };
    let noise = 64.0 * f64::EPSILON;
    let mut harmonics = Vec::with_capacity(samples.len() / 2 + 1);
    let mut normalized_power = 0.0;
    for order in 0..=number / 2 {
        let index = order as usize;
        let frequency = f64::from(order) / duration;
        let angle = -std::f64::consts::TAU * origin * f64::from(order);
        let (sin, cos) = angle.sin_cos();
        let normalized_real = real[index].mul_add(cos, -imaginary[index] * sin);
        let normalized_imaginary = real[index].mul_add(sin, imaginary[index] * cos);
        let unique = order == 0 || order == number / 2;
        let weight: f64 = if unique { 1.0 } else { 2.0 };
        let magnitude = normalized_real.hypot(normalized_imaginary);
        normalized_power = (weight * magnitude).mul_add(magnitude, normalized_power);
        let cosine = normalized_real * weight * scale;
        let sine = -normalized_imaginary * weight * scale;
        let rms_weight = weight.sqrt();
        let harmonic = Harmonic {
            order,
            frequency,
            real: normalized_real * scale,
            imaginary: normalized_imaginary * scale,
            amplitude: magnitude * weight * scale,
            cosine,
            sine,
            phase_degrees: (magnitude > noise)
                .then(|| normalized_imaginary.atan2(normalized_real).to_degrees()),
            rms: magnitude * rms_weight * scale,
            effective_cosine: normalized_real * rms_weight * scale,
            effective_sine: -normalized_imaginary * rms_weight * scale,
        };
        if [
            frequency,
            harmonic.real,
            harmonic.imaginary,
            harmonic.amplitude,
            cosine,
            sine,
            harmonic.rms,
        ]
        .iter()
        .any(|value| !value.is_finite())
        {
            return Err("Fourier coefficients exceed the finite number range".into());
        }
        harmonics.push(harmonic);
    }
    let rms = normalized_power.sqrt() * scale;
    let mean_square = represented_positive(rms * rms, scale);
    let energy = represented_positive((rms * duration.sqrt()).powi(2), scale);
    Ok(Transform {
        sample_count: number,
        start,
        stop,
        harmonics,
        mean_square,
        energy,
    })
}

fn represented_positive(value: f64, scale: f64) -> Option<f64> {
    (value.is_finite() && (value > 0.0 || scale <= 0.0)).then_some(value)
}

impl Transform {
    /// Converts one bin to explicit one-sided power and energy densities.
    /// # Errors
    /// Refuses an invalid bin or malformed transform interval.
    pub fn density(&self, order: u32) -> Result<SpectralDensity, String> {
        let duration = self.stop - self.start;
        let harmonic = self
            .harmonics
            .get(order as usize)
            .ok_or("The Fourier bin is not available")?;
        if !duration.is_finite()
            || duration <= 0.0
            || !harmonic.rms.is_finite()
            || harmonic.rms < 0.0
        {
            return Err("The Fourier density requires a finite interval and RMS value".into());
        }
        Ok(SpectralDensity {
            frequency: harmonic.frequency,
            power: represented_positive((harmonic.rms * duration.sqrt()).powi(2), harmonic.rms),
            energy: represented_positive((harmonic.rms * duration).powi(2), harmonic.rms),
        })
    }

    /// Recovered THD across orders 2 through the inclusive last harmonic.
    /// Uses normalized complex magnitudes as in `FUN_011423a0`, without the
    /// one-sided RMS weights used for spectral density at DC and Nyquist.
    /// # Errors
    /// Refuses a range beyond Nyquist or a non-finite distortion ratio.
    pub fn thd_percent(&self, last: u32) -> Result<Option<f64>, String> {
        if last == 0 || last > self.sample_count / 2 {
            return Err("The last harmonic must be between 1 and Nyquist".into());
        }
        let fundamental = *self
            .harmonics
            .get(1)
            .ok_or("The Fourier transform is incomplete")?;
        let reference = fundamental.real.hypot(fundamental.imaginary);
        if fundamental.phase_degrees.is_none() || reference <= 0.0 {
            return Ok(None);
        }
        // hypot avoids overflowing the sum of squared high-amplitude harmonics.
        let distortion = self
            .harmonics
            .get(2..last as usize + 1)
            .ok_or("The Fourier transform is incomplete")?
            .iter()
            .fold(0.0_f64, |sum, harmonic| {
                sum.hypot(harmonic.real.hypot(harmonic.imaginary))
            });
        let value = distortion / reference * 100.0;
        if !value.is_finite() {
            return Err("Harmonic distortion exceeds the finite number range".into());
        }
        Ok(Some(value))
    }
}

fn fft(real: &mut [f64], imaginary: &mut [f64]) {
    let length = real.len();
    let mut reversed = 0;
    for index in 1..length {
        let mut bit = length >> 1;
        while reversed & bit != 0 {
            reversed ^= bit;
            bit >>= 1;
        }
        reversed ^= bit;
        if index < reversed {
            real.swap(index, reversed);
            imaginary.swap(index, reversed);
        }
    }
    let mut width = 2;
    while width <= length {
        let angle = -std::f64::consts::TAU / f64::from(u32::try_from(width).unwrap_or(u32::MAX));
        let (step_imaginary, step_real) = angle.sin_cos();
        for base in (0..length).step_by(width) {
            let mut twiddle_real = 1.0;
            let mut twiddle_imaginary = 0.0;
            for offset in 0..width / 2 {
                let left = base + offset;
                let right = left + width / 2;
                let other_real =
                    real[right].mul_add(twiddle_real, -imaginary[right] * twiddle_imaginary);
                let other_imaginary =
                    real[right].mul_add(twiddle_imaginary, imaginary[right] * twiddle_real);
                real[right] = real[left] - other_real;
                imaginary[right] = imaginary[left] - other_imaginary;
                real[left] += other_real;
                imaginary[left] += other_imaginary;
                let next_real =
                    twiddle_real.mul_add(step_real, -twiddle_imaginary * step_imaginary);
                twiddle_imaginary =
                    twiddle_real.mul_add(step_imaginary, twiddle_imaginary * step_real);
                twiddle_real = next_real;
            }
        }
        width *= 2;
    }
}

#[cfg(test)]
#[path = "fourier_tests.rs"]
mod fourier_tests;
