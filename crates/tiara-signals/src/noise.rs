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
    /// Reads the quantity displayed by this Noise Analysis curve.
    #[must_use]
    pub fn value(self, sample: NoiseSample, signal_amplitude: f64) -> Option<f64> {
        match self {
            Self::Output => Some(sample.output_density),
            Self::Input => sample.input_density,
            Self::Total => Some(sample.total_rms),
            Self::SignalToNoise => Some(signal_to_noise(signal_amplitude, sample.total_rms)),
        }
    }
}

fn signal_to_noise(signal: f64, rms: f64) -> f64 {
    // FUN_01CCA8E0 reads the cumulative output field. Subtract logarithms
    // to avoid overflowing the amplitude ratio for finite positive values.
    if rms <= 0.0 {
        -100.0
    } else if signal <= 0.0 {
        100.0
    } else {
        20.0 * (signal.log10() - rms.log10())
    }
}
