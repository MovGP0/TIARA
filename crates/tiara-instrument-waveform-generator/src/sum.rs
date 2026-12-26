//! DG1000Z Programming Guide pp. 2-160–2-162, SOURce:SUM.
use crate::{
    Channel, Mode, Shape,
    synthesis::noise,
    waveform::{fractional_cycle, whole_points},
};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sum {
    pub enabled: bool,
    pub source: Shape,
    pub frequency_hz: f64,
    pub ratio_percent: f64,
}

impl Default for Sum {
    fn default() -> Self {
        Self {
            enabled: false,
            source: Shape::Sine,
            frequency_hz: 1000.,
            ratio_percent: 10.,
        }
    }
}

impl Sum {
    pub(crate) fn validate(self, carrier: &Channel) -> Result<(), &'static str> {
        if !matches!(
            self.source,
            Shape::Sine | Shape::Square | Shape::Ramp | Shape::Noise | Shape::Arbitrary
        ) || !(1e-6..=self.source.limit_hz()).contains(&self.frequency_hz)
            || !(0.0..=100.).contains(&self.ratio_percent)
        {
            return Err(
                "Choose a supported sum source and frequency with a 0–100% amplitude ratio",
            );
        }
        if self.enabled
            && (carrier.mode != Mode::Continuous
                || carrier.point_rate().is_some()
                || matches!(carrier.shape, Shape::Noise | Shape::Dc))
        {
            return Err(
                "Summing requires continuous frequency playback and excludes noise and DC carriers",
            );
        }
        Ok(())
    }

    pub(crate) fn sample_interval(self, carrier: &Channel) -> f64 {
        let n = match self.source {
            Shape::Noise => 2.,
            Shape::Arbitrary => (2. * carrier.point_count()).max(64.),
            _ => 64.,
        };
        (n * self.frequency_hz).recip()
    }

    pub(crate) fn peak(self, carrier_peak: f64) -> f64 {
        carrier_peak * (self.ratio_percent / 100.)
    }

    pub(crate) fn max_peak(self) -> f64 {
        if self.frequency_hz > 10e6 { 5. } else { 10. }
    }

    pub(crate) fn signal(self, carrier: &Channel, elapsed: f64) -> f64 {
        let cycles = elapsed * self.frequency_hz;
        let phase = fractional_cycle(cycles);
        match self.source {
            Shape::Sine => (phase * TAU).sin(),
            Shape::Square => {
                if phase < 0.5 {
                    1.
                } else {
                    -1.
                }
            }
            Shape::Ramp => (phase - 0.5).abs().mul_add(-4., 1.),
            Shape::Arbitrary => carrier.interpolate(phase * carrier.point_count()),
            Shape::Noise => {
                #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
                let index = whole_points(2. * cycles) as u64;
                noise(carrier.noise_seed, index)
            }
            _ => unreachable!("unsupported sum source rejected at configuration"),
        }
    }
}
