//! Periodic Spectrum windows and their recovered provider factors.
//!
//! `FUN_010BF130`, `FUN_010BF1F0`, `FUN_010BF2B0`, `FUN_010BF370` and
//! `FUN_010BF470` establish the five non-uniform weights. `FUN_0114D810`
//! supplies Uniform. `FUN_0114D430` uses the two factors separately: it multiplies FFT magnitude
//! by the amplitude correction and stores the second factor times 1/duration
//! as the provider's low-frequency threshold. These are not PSD/RMS weights.

use serde::{Deserialize, Serialize};

use super::{Transform, count, transform};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowFunction {
    Uniform,
    Hanning,
    Flattop,
    Blackman,
    Hamming,
    Bartlet,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowFactors {
    /// Multiplier for raw FFT magnitude before density or spectrum conversion.
    pub amplitude_correction: f64,
    /// Provider threshold in bins. Its frequency is this value / duration.
    /// The original amplitude/power readers double only above this threshold.
    pub doubling_threshold_bins: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowedTransform {
    pub window: WindowFunction,
    /// Raw DFT/N of the tapered samples. No window gain is folded into it.
    pub transform: Transform,
}

impl WindowFunction {
    /// Returns the recovered gain and threshold constants, without renormalizing
    /// them to an unrelated coherent-gain or noise-bandwidth convention.
    #[must_use]
    pub const fn factors(self) -> WindowFactors {
        let (amplitude_correction, doubling_threshold_bins) = match self {
            Self::Uniform => (1.0, 1.0),
            Self::Hanning | Self::Bartlet => (2.0, 2.0),
            Self::Flattop => (4.6402, 3.56),
            Self::Blackman => (2.38095, 2.27),
            Self::Hamming => (1.85185, 1.81),
        };
        WindowFactors {
            amplitude_correction,
            doubling_threshold_bins,
        }
    }

    fn weight(self, index: u32, samples: u32) -> f64 {
        let position = f64::from(index) / f64::from(samples);
        let angle = std::f64::consts::TAU * position;
        match self {
            Self::Uniform => 1.0,
            Self::Hanning => (-0.5_f64).mul_add(angle.cos(), 0.5),
            Self::Flattop => {
                let first = (-1.93_f64).mul_add(angle.cos(), 1.0);
                let second = 1.29_f64.mul_add((2.0 * angle).cos(), first);
                let third = (-0.388_f64).mul_add((3.0 * angle).cos(), second);
                0.0322_f64.mul_add((4.0 * angle).cos(), third) / 4.6402
            }
            Self::Blackman => {
                0.08_f64.mul_add((2.0 * angle).cos(), (-0.5_f64).mul_add(angle.cos(), 0.42))
            }
            Self::Hamming => (-0.46_f64).mul_add(angle.cos(), 0.54),
            Self::Bartlet => 1.0 - 2.0_f64.mul_add(position, -1.0).abs(),
        }
    }

    /// Applies the original periodic weights (denominator N, not N-1), then
    /// transforms the finite samples. Absolute-time phase uses the same origin
    /// as the uniform transform. This is separate from the original Spectrum
    /// dialog's endpoint/interpolation correction. Energy refers to the tapered
    /// sample sequence.
    /// # Errors
    /// Refuses invalid sample counts, non-finite data and invalid time limits.
    pub fn transform(
        self,
        samples: &[f64],
        start: f64,
        stop: f64,
        phase_correction: bool,
    ) -> Result<WindowedTransform, String> {
        let number = count(samples.len())?;
        let values: Vec<_> = (0..number)
            .zip(samples)
            .map(|(index, sample)| sample * self.weight(index, number))
            .collect();
        Ok(WindowedTransform {
            window: self,
            transform: transform(&values, start, stop, phase_correction)?,
        })
    }
}

#[cfg(test)]
#[path = "taper_tests.rs"]
mod tests;
