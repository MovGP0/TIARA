//! Real-valued baseband FFT. RBW is the noise-equivalent bandwidth of
//! the actual discrete weights, not a nominal hardware bandwidth table.
use super::{Row, Settings};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;
use tiara_simulation::{fourier::transform, instrument::picoseconds};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Window {
    #[default]
    Rectangular,
    Hann,
    BlackmanHarris,
    Gaussian,
    Kaiser,
    FlatTop,
}

// Modified Bessel function by its power series on [0, 12].
fn i0(x: f64) -> f64 {
    let mut term = 1.0;
    let mut sum = term;
    for k in 1..=32 {
        term *= (x / (2.0 * f64::from(k))).powi(2);
        sum += term;
    }
    sum
}

impl Window {
    fn weight(self, fraction: f64) -> f64 {
        // Periodic windows omit the duplicated right-hand endpoint.
        let angle = TAU * fraction;
        let x = fraction.mul_add(2.0, -1.0);
        let cosine_sum = |coefficients: &[f64]| {
            coefficients
                .iter()
                .zip(0_u32..)
                .map(|(c, n)| c * (f64::from(n) * angle).cos())
                .sum()
        };
        match self {
            Self::Rectangular => 1.0,
            Self::Hann => (1.0 - angle.cos()) / 2.0,
            Self::BlackmanHarris => cosine_sum(&[0.35875, -0.48829, 0.14128, -0.01168]),
            Self::FlatTop => cosine_sum(&[
                0.215_578_95,
                -0.416_631_58,
                0.277_263_158,
                -0.083_578_947,
                0.006_947_368,
            ]),
            Self::Gaussian => (-0.5 * (x / 0.25).powi(2)).exp(),
            Self::Kaiser => i0(12.0 * x.mul_add(-x, 1.0).sqrt()) / i0(12.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Band {
    pub fft_size: u32,
    pub bin_hz: f64,
    pub rbw_hz: f64,
    pub first_hz: f64,
    pub last_hz: f64,
    pub nyquist_hz: f64,
}

pub struct Plan {
    pub band: Band,
    pub step: u64,
    weights: Vec<f64>,
    first: usize,
    last: usize,
    gain: f64,
}

impl Plan {
    pub fn new(settings: &Settings) -> Result<Self, String> {
        let step = picoseconds(settings.sample_rate_hz.recip())?;
        #[allow(clippy::cast_precision_loss)]
        let rate = 1e12 / step as f64;
        let size = match settings.rbw {
            None => settings.fft_size,
            Some(i @ 1..=6) if i == 1 || settings.window != Window::Rectangular => {
                let maximum = 1 << settings.samples.ilog2();
                maximum >> (i - 1)
            }
            _ => return Err("Rectangular accepts only RBW1. Other windows accept RBW1–6.".into()),
        };
        if size < 16 {
            return Err("Increase record length for this RBW setting.".into());
        }
        let bin_hz = rate / f64::from(size);
        let nyquist_hz = rate / 2.0;
        let center = settings.center_hz.unwrap_or(nyquist_hz / 2.0);
        let span = settings.span_hz.unwrap_or(nyquist_hz);
        let (low, high) = (center - span / 2.0, center + span / 2.0);
        if !low.is_finite() || !high.is_finite() || low < 0.0 || high > nyquist_hz || span <= 0.0 {
            return Err(format!(
                "Choose a positive span between DC and Nyquist ({nyquist_hz} Hz)."
            ));
        }
        let mut bins = (0..=size / 2).filter(|i| (low..=high).contains(&(f64::from(*i) * bin_hz)));
        let first = bins
            .next()
            .ok_or("The selected span contains no FFT bins.")?;
        let last = bins.next_back().unwrap_or(first);
        let weights: Vec<_> = (0..size)
            .map(|i| settings.window.weight(f64::from(i) / f64::from(size)))
            .collect();
        let sum: f64 = weights.iter().sum();
        let power: f64 = weights.iter().map(|w| w * w).sum();
        let band = Band {
            fft_size: size,
            bin_hz,
            rbw_hz: rate * power / sum.powi(2),
            first_hz: f64::from(first) * bin_hz,
            last_hz: f64::from(last) * bin_hz,
            nyquist_hz,
        };
        Ok(Self {
            band,
            step,
            weights,
            first: first as usize,
            last: last as usize,
            gain: sum / f64::from(size),
        })
    }

    pub fn row(&self, block: &[f64], at_ps: u64) -> Result<Row, String> {
        let weighted: Vec<_> = block
            .iter()
            .zip(&self.weights)
            .map(|(v, w)| v * w)
            .collect();
        let spectrum = transform(&weighted, 0.0, self.band.bin_hz.recip(), false)?;
        let rms_volts: Vec<_> = spectrum.harmonics[self.first..=self.last]
            .iter()
            .map(|h| h.rms / self.gain)
            .collect();
        if rms_volts.iter().any(|v| !v.is_finite()) {
            return Err("Windowed spectrum exceeds numerical limits".into());
        }
        let scale = f64::from(self.band.fft_size).sqrt();
        let window_rms_volts = block.iter().fold(0.0_f64, |norm, v| norm.hypot(v / scale));
        if !window_rms_volts.is_finite() {
            return Err("Window RMS exceeds numerical limits".into());
        }
        Ok(Row {
            at_ps,
            rms_volts,
            window_rms_volts,
            duration_ps: u64::from(self.band.fft_size) * self.step,
        })
    }
}
