//! Math established by the recovered Spectrum worker and provider builder.
//!
//! `FUN_0113EAC0` retains untapered endpoint samples before windowing.
//! `FUN_0113E930` applies sinc-squared and endpoint terms after the raw FFT.
//! `FUN_0114D430` scales that FFT by dt for Spectral density or by 1/N for
//! Spectrum, with the recovered window gain. This is not the ordinary PSD API.

use serde::{Deserialize, Serialize};

use super::{WindowFunction, table_samples};
use crate::simulator::Table;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SpectrumMode {
    /// Original mode 0: complex Fourier integral coefficients, in signal * s.
    SpectralDensity,
    /// Original mode 1: complex DFT/N coefficients, in signal units.
    Spectrum,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpectrumOptions {
    pub start: f64,
    pub stop: f64,
    pub samples: u32,
    pub window: WindowFunction,
    pub mode: SpectrumMode,
    /// The Spectrum dialog's Phase correction checkbox. No absolute-time rotation.
    pub endpoint_correction: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpectrumBin {
    pub order: u32,
    pub frequency: f64,
    pub real: f64,
    pub imaginary: f64,
    pub magnitude: f64,
    /// Spectrum phase in radians. A raw transform returns the principal angle.
    pub phase_radians: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpectrumTransform {
    pub options: SpectrumOptions,
    /// The original provider stores the window's threshold factor / duration.
    /// Reader-specific doubling is deliberately not folded into these bins.
    pub doubling_threshold: f64,
    /// Every nonnegative raw transform bin, including Nyquist. Requested-band
    /// selection and the original provider's row-count limit belong to the caller.
    pub bins: Vec<SpectrumBin>,
}

impl SpectrumOptions {
    /// Resamples an actual time-domain output, then applies Spectrum math.
    /// # Errors
    /// Refuses malformed source tables, unsupported counts and invalid ranges.
    pub fn transform_table(self, table: &Table, output: &str) -> Result<SpectrumTransform, String> {
        let count = usize::try_from(self.samples).map_err(|error| error.to_string())?;
        let values = table_samples(table, output, self.start, self.stop, count)?;
        self.transform_samples(&values)
    }

    /// Transforms [start, stop) samples with the recovered provider normalization.
    /// # Errors
    /// Refuses count mismatches, non-finite inputs and unrepresentable outputs.
    pub fn transform_samples(self, samples: &[f64]) -> Result<SpectrumTransform, String> {
        if self.start < 0.0 {
            return Err("Spectrum sampling start must be non-negative.".into());
        }
        if usize::try_from(self.samples).ok() != Some(samples.len()) {
            return Err("Spectrum sample count does not match the supplied samples.".into());
        }
        // The general Fourier flag means absolute-time phase. Spectrum's flag
        // has a different meaning and must not be passed to that transform.
        let raw = self
            .window
            .transform(samples, self.start, self.stop, false)?;
        let number = f64::from(self.samples);
        let duration = self.stop - self.start;
        let factors = self.window.factors();
        let doubling_threshold = factors.doubling_threshold_bins / duration;
        let mode_scale = match self.mode {
            SpectrumMode::SpectralDensity => duration,
            SpectrumMode::Spectrum => 1.0,
        };
        // Validation above guarantees at least two finite input samples.
        let first = samples[0] / number;
        let last = samples[samples.len() - 1] / number;
        let mut bins = Vec::with_capacity(raw.transform.harmonics.len());
        for harmonic in raw.transform.harmonics {
            let (mut real, mut imaginary) = (harmonic.real, harmonic.imaginary);
            if self.endpoint_correction && harmonic.order != 0 {
                (real, imaginary) =
                    corrected(real, imaginary, first, last, harmonic.order, self.samples);
            }
            let magnitude = scale(
                real.hypot(imaginary),
                factors.amplitude_correction,
                mode_scale,
            );
            let phase_radians = phase(real, imaginary);
            let real = scale(real, factors.amplitude_correction, mode_scale);
            let imaginary = scale(imaginary, factors.amplitude_correction, mode_scale);
            if [
                real,
                imaginary,
                magnitude,
                harmonic.frequency,
                doubling_threshold,
            ]
            .iter()
            .any(|value| !value.is_finite())
            {
                return Err("Spectrum coefficients exceed the finite number range.".into());
            }
            bins.push(SpectrumBin {
                order: harmonic.order,
                frequency: harmonic.frequency,
                real,
                imaginary,
                magnitude,
                phase_radians,
            });
        }
        Ok(SpectrumTransform {
            options: self,
            doubling_threshold,
            bins,
        })
    }
}

/// Apply the native phase recurrence to one output's selected bins in order.
///
/// The first bin keeps its principal angle and starts a fresh phase offset.
/// The resulting radians are the angles used by the native Spectrum provider
/// and its phase plot.
pub fn unwrap_spectrum_phase(bins: &mut [SpectrumBin]) {
    // FUN_01CC52F0 uses a comparison distance slightly larger than a turn,
    // but applies an exact turn when it accepts the correction.
    const COMPARISON_TURN: f64 = 6.284_930_636_431_580_5;
    let Some((first, rest)) = bins.split_first_mut() else {
        return;
    };
    let mut previous = first.phase_radians;
    let mut offset = 0.0;
    for bin in rest {
        let mut phase = bin.phase_radians + offset;
        let jump = phase - previous;
        let adjusted_jump = (jump + COMPARISON_TURN)
            .abs()
            .min((jump - COMPARISON_TURN).abs());
        if adjusted_jump <= jump.abs() {
            let turn = std::f64::consts::TAU.copysign(jump);
            offset -= turn;
            phase -= turn;
        }
        bin.phase_radians = phase;
        previous = phase;
    }
}

fn corrected(
    real: f64,
    imaginary: f64,
    first: f64,
    last: f64,
    order: u32,
    samples: u32,
) -> (f64, f64) {
    let angle = std::f64::consts::TAU * f64::from(order) / f64::from(samples);
    let (sin, cos) = angle.sin_cos();
    let half = angle / 2.0;
    let sinc = half.sin() / half;
    let weight = sinc * sinc;
    let edge = (1.0 - sin / angle) / angle;
    // Endpoint values were divided by N to match the core's DFT/N coefficients.
    (
        weight.mul_add(real, -edge * last * sin),
        weight.mul_add(imaginary, -edge * last.mul_add(-cos, first)),
    )
}

fn scale(value: f64, gain: f64, mode_scale: f64) -> f64 {
    // A small duration can keep an otherwise overflowing window-gain product
    // representable. The recovered gains are all >= 1.
    if mode_scale < 1.0 {
        value * mode_scale * gain
    } else {
        value * gain * mode_scale
    }
}

fn phase(real: f64, imaginary: f64) -> f64 {
    // FUN_00C445D0 chooses +pi on the negative real axis, including -0 imag.
    if imaginary == 0.0 {
        if real < 0.0 {
            std::f64::consts::PI
        } else {
            0.0
        }
    } else {
        imaginary.atan2(real)
    }
}

#[cfg(test)]
#[path = "spectrum_tests.rs"]
mod tests;
