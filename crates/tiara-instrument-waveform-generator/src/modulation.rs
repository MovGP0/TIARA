//! DG1000Z User's Guide pp. 2-35–2-56 and default settings pp. 2-95–2-96.
//! External sources are repeating, simulated connector samples on the same
//! clock as the carrier. Analog samples use the ±5 V input range.
use crate::{Channel, Mode, Shape};
use serde::{Deserialize, Serialize};
mod clock;
mod evaluate;
pub use clock::Integral;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModulationKind {
    Am,
    Fm,
    Pm,
    Pwm,
    Ask,
    Fsk,
    Psk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Internal,
    External,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModWave {
    Sine,
    Square,
    Triangle,
    UpRamp,
    DownRamp,
    Noise,
    Arbitrary,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Modulation {
    pub kind: ModulationKind,
    pub source: Source,
    pub waveform: ModWave,
    pub rate_hz: f64,
    pub depth_percent: f64,
    pub suppressed: bool,
    pub deviation_hz: f64,
    pub deviation_degrees: f64,
    pub width_deviation_seconds: f64,
    pub alternate_vpp: f64,
    pub hop_hz: f64,
    pub alternate_degrees: f64,
    pub inverted: bool,
    pub external_rate_hz: f64,
    pub external_volts: Vec<f64>,
    pub bits: Vec<bool>,
}

impl Default for Modulation {
    fn default() -> Self {
        Self {
            kind: ModulationKind::Am,
            source: Source::Internal,
            waveform: ModWave::Sine,
            rate_hz: 100.,
            depth_percent: 100.,
            suppressed: false,
            deviation_hz: 1000.,
            deviation_degrees: 90.,
            width_deviation_seconds: 200e-6,
            alternate_vpp: 2.,
            hop_hz: 10000.,
            alternate_degrees: 180.,
            inverted: false,
            external_rate_hz: 1000.,
            external_volts: vec![-5., 0., 5., 0.],
            bits: vec![false, true],
        }
    }
}

impl Modulation {
    pub(crate) fn timing_changed(&self, old: &Self) -> bool {
        self.kind != old.kind
            || self.source != old.source
            || self.active_rate_hz().to_bits() != old.active_rate_hz().to_bits()
            || self.source == Source::Internal && !self.is_keyed() && self.waveform != old.waveform
            || self.source == Source::External
                && if self.is_keyed() {
                    self.bits != old.bits
                } else {
                    self.external_volts.len() != old.external_volts.len()
                        || self.kind == ModulationKind::Fm
                            && self.external_volts != old.external_volts
                }
            || self.kind == ModulationKind::Fm
                && self.deviation_hz.to_bits() != old.deviation_hz.to_bits()
            || self.kind == ModulationKind::Fsk
                && (self.hop_hz.to_bits() != old.hop_hz.to_bits() || self.inverted != old.inverted)
    }

    #[must_use]
    pub const fn is_keyed(&self) -> bool {
        matches!(
            self.kind,
            ModulationKind::Ask | ModulationKind::Fsk | ModulationKind::Psk
        )
    }

    /// Internal cycle rate or external sample rate.
    #[must_use]
    pub const fn active_rate_hz(&self) -> f64 {
        match self.source {
            Source::Internal => self.rate_hz,
            Source::External => self.external_rate_hz,
        }
    }

    /// Repetition of the complete modulation signal, including every bit.
    #[must_use]
    pub fn repetition_hz(&self) -> f64 {
        match self.source {
            Source::Internal => self.rate_hz,
            Source::External => {
                let samples = if self.is_keyed() {
                    self.bits.len()
                } else {
                    self.external_volts.len()
                };
                #[allow(clippy::cast_precision_loss)] // bounded to 8192 samples
                let length = samples as f64;
                self.external_rate_hz / length
            }
        }
    }

    pub(crate) const fn stop_rate_hz(&self) -> Option<f64> {
        if matches!(self.kind, ModulationKind::Pwm) {
            // PWM samples only at pulse starts, which have their own stops.
            return None;
        }
        if matches!(self.source, Source::External) {
            return Some(self.external_rate_hz);
        }
        if self.is_keyed() {
            return Some(2. * self.rate_hz);
        }
        match self.waveform {
            ModWave::Square => Some(2. * self.rate_hz),
            ModWave::UpRamp | ModWave::DownRamp => Some(self.rate_hz),
            ModWave::Noise => Some(32. * self.rate_hz),
            _ => None,
        }
    }

    pub(crate) fn validate(&self, carrier: &Channel) -> Result<(), &'static str> {
        if !(0.002..=1e6).contains(&self.rate_hz) || !(0.002..=1e6).contains(&self.external_rate_hz)
        {
            return Err("Use a modulation rate from 2 mHz to 1 MHz");
        }
        if !(1..=8192).contains(&self.external_volts.len())
            || !(1..=8192).contains(&self.bits.len())
            || !self.external_volts.iter().all(|v| (-5.0..=5.).contains(v))
        {
            return Err("Use 1–8192 external samples within ±5 V and 1–8192 key bits");
        }
        if !(0.0..=120.).contains(&self.depth_percent)
            || !(0.0..=360.).contains(&self.deviation_degrees)
            || !(0.0..=25e6).contains(&self.deviation_hz)
            || !(0.0..=1e6).contains(&self.width_deviation_seconds)
        {
            return Err("Invalid modulation depth, frequency, phase or pulse width deviation");
        }
        if !(0.0..=10.).contains(&self.alternate_vpp)
            || !(1e-6..=25e6).contains(&self.hop_hz)
            || !(0.0..=360.).contains(&self.alternate_degrees)
        {
            return Err("Use 0–10 Vpp, a valid hop frequency and 0–360° key phase");
        }
        if carrier.mode != Mode::Modulation {
            return Ok(());
        }
        if self.kind == ModulationKind::Pwm {
            if carrier.shape != Shape::Pulse {
                return Err("PWM requires a pulse carrier");
            }
            for width in [
                carrier.width_seconds() - self.width_deviation_seconds,
                carrier.width_seconds() + self.width_deviation_seconds,
            ] {
                carrier
                    .validate_width(width)
                    .map_err(|_| "PWM deviation must preserve pulse width, duty and edge limits")?;
            }
            return Ok(());
        }
        if !matches!(
            carrier.shape,
            Shape::Sine | Shape::Square | Shape::Ramp | Shape::Arbitrary
        ) {
            return Err("Use a sine, square, ramp or arbitrary carrier. Pulses support PWM only");
        }
        let limit = carrier.shape.limit_hz();
        if self.kind == ModulationKind::Fm
            && (self.deviation_hz > carrier.frequency_hz
                || self.deviation_hz + carrier.frequency_hz > limit + 1000.)
        {
            return Err(
                "FM deviation cannot exceed the carrier or put it more than 1 kHz above the waveform limit",
            );
        }
        if self.kind == ModulationKind::Fsk && self.hop_hz > limit {
            return Err("Hop frequency exceeds the waveform limit");
        }
        Ok(())
    }
}
