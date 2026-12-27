//! Sample quantities used by noise calculations and archived curves.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NoiseDiagram {
    Output,
    Input,
    Total,
    SignalToNoise,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoiseSample {
    pub frequency_hz: f64,
    pub output_density: f64,
    /// Undefined at a transfer null, even when output noise also vanishes.
    pub input_density: Option<f64>,
    pub total_rms: f64,
}

impl NoiseDiagram {
    /// Reads the physical quantity. A one-sided S/N limit is signed infinity
    /// in dB. Zero signal and zero RMS together have no defined ratio.
    #[must_use]
    pub fn value(self, sample: NoiseSample, signal_amplitude: f64) -> Option<f64> {
        match self {
            Self::Output => Some(sample.output_density),
            Self::Input => sample.input_density,
            Self::Total => Some(sample.total_rms),
            Self::SignalToNoise if signal_amplitude == 0.0 && sample.total_rms == 0.0 => None,
            Self::SignalToNoise => {
                // Subtract logarithms to avoid overflow in the ratio. log10(0)
                // is negative infinity, giving the correct one-sided limits.
                Some(20.0 * (signal_amplitude.abs().log10() - sample.total_rms.log10()))
            }
        }
    }
}
