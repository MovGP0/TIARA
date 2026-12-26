//! Analytic phase integration. For sampled modulators, compute one prefix
//! table at configuration and keep only the current partial interval to
//! integrate at the solver tick. Repeated and out-of-order reads are pure.
use super::{Channel, ModWave, Mode, ModulationKind, Source};
use crate::{
    synthesis::noise,
    waveform::{fractional_cycle, whole_points},
};
use std::{f64::consts::PI, sync::Arc};

#[derive(Debug, Clone, Default)]
pub struct Integral(Arc<[f64]>);

impl Integral {
    pub(crate) fn new(channel: &Channel) -> Self {
        let m = &channel.modulation;
        if channel.mode != Mode::Modulation {
            return Self::default();
        }
        let mut prefix = vec![0.];
        let mut total = 0.;
        let mut add = |area: f64| {
            total += area;
            prefix.push(total);
        };
        match (m.kind, m.source, m.waveform) {
            (ModulationKind::Fsk, Source::External, _) => {
                for &bit in &m.bits {
                    add(f64::from(bit ^ m.inverted));
                }
            }
            (ModulationKind::Fm, Source::External, _) => {
                for v in &m.external_volts {
                    add(v / 5.);
                }
            }
            (ModulationKind::Fm, Source::Internal, ModWave::Noise) => {
                for i in 0..32 {
                    add(noise(channel.noise_seed, i));
                }
            }
            (ModulationKind::Fm, Source::Internal, ModWave::Arbitrary) => {
                let samples = &channel.samples;
                for (i, &value) in samples.iter().enumerate() {
                    add(value.midpoint(samples[(i + 1) % samples.len()]));
                }
            }
            _ => return Self::default(),
        }
        Self(prefix.into())
    }

    fn table(&self, elapsed: f64, rate: f64, linear: Option<&[f64]>) -> f64 {
        // Prefix i stores the area through the start of interval i, in
        // samples. Each full traversal contributes the final prefix again.
        let total = self.0.len() - 1;
        #[allow(clippy::cast_precision_loss)] // up to 16384 points
        let n = total as f64;
        let points = elapsed * rate;
        let done = whole_points(points);
        let fraction = (points - done).max(0.);
        let cycles = (done / n).floor();
        let i = held_index(points, total);
        let before = cycles.mul_add(self.0[total], self.0[i]);
        let mean = linear.map_or_else(
            || self.0[i + 1] - self.0[i],
            |samples| {
                let delta = samples[(i + 1) % total] - samples[i];
                (0.5 * delta).mul_add(fraction, samples[i])
            },
        );
        mean.mul_add(fraction, before) / rate
    }

    pub(crate) fn fm(&self, channel: &Channel, elapsed: f64) -> f64 {
        let m = &channel.modulation;
        if m.source == Source::External {
            return self.table(elapsed, m.external_rate_hz, None);
        }
        let rate = m.rate_hz;
        let p = fractional_cycle(elapsed * rate);
        let area = match m.waveform {
            ModWave::Sine => (PI * p).sin().powi(2) / PI,
            ModWave::Square => p.min(1. - p),
            ModWave::Triangle => p.min(1. - p) * p.mul_add(2., -1.),
            ModWave::UpRamp => p * (p - 1.),
            ModWave::DownRamp => p * (1. - p),
            ModWave::Noise => return self.table(elapsed, rate * 32., None),
            ModWave::Arbitrary => {
                return self.table(
                    elapsed,
                    rate * channel.point_count(),
                    Some(&channel.samples),
                );
            }
        };
        area / rate
    }

    pub(crate) fn high_seconds(&self, channel: &Channel, elapsed: f64) -> f64 {
        let m = &channel.modulation;
        if m.source == Source::External {
            return self.table(elapsed, m.external_rate_hz, None);
        }
        let cycles = elapsed * m.rate_hz;
        let full = whole_points(cycles);
        let high = full.mul_add(0.5, (cycles - full - 0.5).max(0.)) / m.rate_hz;
        if m.inverted { elapsed - high } else { high }
    }
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
pub(super) fn held_index(points: f64, len: usize) -> usize {
    // All tables contain 1..=16384 points. Reduce before converting to
    // usize, including for a short table played many billions of times.
    whole_points(points).rem_euclid(len as f64) as usize
}
