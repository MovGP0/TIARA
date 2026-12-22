use crate::{Channel, Mode, OUTPUT_OHMS, Shape};
use serde::Serialize;
use std::f64::consts::TAU;

/// Predicted waveform at the selected load, independent of the output switch.
/// Live circuit voltages are obtained by solving the drives instead.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub volts: Vec<f64>,
    pub duration_seconds: f64,
    pub clipped: bool,
}

impl Channel {
    pub(crate) fn preview(&self) -> Preview {
        // Limit the span to a few cycles to avoid aliasing long sweeps or bursts.
        let duration_seconds = match self.mode {
            Mode::Continuous => 2.0 / self.frequency_hz,
            Mode::Sweep => self.sweep_seconds.min(4.0 / self.max_hz()),
            Mode::Burst => self.burst_period_seconds.min(4.0 / self.frequency_hz),
        };
        let gain = self.compensation();
        let volts = (0..=256)
            .map(|i| self.open_circuit(duration_seconds * f64::from(i) / 256.0) / gain)
            .collect();
        let (min, max) = match self.shape {
            Shape::Dc => (0.0, 0.0),
            Shape::Arbitrary => {
                let initial = if self.mode == Mode::Burst {
                    0.0
                } else {
                    self.samples[0]
                };
                self.samples
                    .iter()
                    .fold((initial, initial), |(lo, hi), &v| (lo.min(v), hi.max(v)))
            }
            _ => (-1.0, 1.0),
        };
        let peak = self.amplitude_vpp * gain / 2.0;
        let offset = self.offset_volts * gain;
        let clipped = (self.shape != Shape::Dc && peak > self.max_peak())
            || min.mul_add(peak, offset) < -10.0
            || max.mul_add(peak, offset) > 10.0;
        Preview {
            volts,
            duration_seconds,
            clipped,
        }
    }

    fn max_peak(&self) -> f64 {
        if self.max_hz() > 10e6 { 5.0 } else { 10.0 }
    }

    fn compensation(&self) -> f64 {
        self.load_ohms.map_or(1.0, |r| 1.0 + OUTPUT_OHMS / r)
    }

    /// The programmed load compensates both offset and amplitude. It never
    /// inserts a second load into the device under test.
    pub(crate) fn open_circuit(&self, elapsed: f64) -> f64 {
        let gain = self.compensation();
        let peak = (self.amplitude_vpp * gain / 2.0).min(self.max_peak());
        self.normalized(elapsed)
            .mul_add(peak, self.offset_volts * gain)
            .clamp(-10.0, 10.0)
    }

    fn normalized(&self, elapsed: f64) -> f64 {
        let cycles = match self.mode {
            Mode::Continuous => elapsed * self.frequency_hz,
            Mode::Sweep => {
                // Integrate a repeated linear frequency ramp. Completed sweeps
                // contribute their full phase even for a non-integral cycle count.
                let local = elapsed % self.sweep_seconds;
                let average = self.frequency_hz.midpoint(self.stop_hz);
                let current = ((self.stop_hz - self.frequency_hz) * 0.5)
                    .mul_add(local / self.sweep_seconds, self.frequency_hz);
                (elapsed - local).mul_add(average, local * current)
            }
            Mode::Burst => {
                let local = fractional_cycle(elapsed / self.burst_period_seconds)
                    * self.burst_period_seconds;
                let active = local * self.frequency_hz;
                if active >= f64::from(self.burst_cycles) {
                    return 0.0;
                }
                active
            }
        };
        let phase = fractional_cycle(cycles + self.phase_degrees / 360.0);
        let duty = self.duty_percent / 100.0;
        match self.shape {
            Shape::Sine => (phase * TAU).sin(),
            Shape::Square => {
                if phase < duty {
                    1.0
                } else {
                    -1.0
                }
            }
            Shape::Pulse => {
                // 10 ns linear transitions beginning at phase zero and duty.
                let edge = 10e-9 * self.frequency_hz;
                if phase < duty {
                    (phase / edge).min(1.0).mul_add(2.0, -1.0)
                } else {
                    ((phase - duty) / edge).min(1.0).mul_add(-2.0, 1.0)
                }
            }
            Shape::Ramp => {
                let height = if phase < duty {
                    phase / duty
                } else {
                    (1.0 - phase) / (1.0 - duty)
                };
                height.mul_add(2.0, -1.0)
            }
            Shape::Arbitrary => interpolate(&self.samples, phase),
            Shape::Dc => 0.0,
        }
    }

    /// Bound the solver's hold interval by the period and shortest feature.
    pub(crate) fn sample_interval(&self) -> Option<f64> {
        if self.shape == Shape::Dc {
            return None;
        }
        let feature = match self.shape {
            Shape::Square | Shape::Pulse => {
                self.duty_percent.min(100.0 - self.duty_percent) / 400.0
            }
            Shape::Arbitrary => 0.5 / point_count(&self.samples),
            _ => 1.0,
        };
        Some(feature.min(1.0 / 64.0) / self.max_hz())
    }
}

// Resist a one-ulp rounding error at a wrap (e.g. 30 ms / 10 ms).
fn fractional_cycle(cycles: f64) -> f64 {
    let phase = cycles.rem_euclid(1.0);
    if 1.0 - phase <= f64::EPSILON * cycles.abs().max(1.0) {
        0.0
    } else {
        phase
    }
}

#[allow(clippy::cast_precision_loss)]
const fn point_count(samples: &[f64]) -> f64 {
    // All tables have between 8 and 4096 samples.
    samples.len() as f64
}

fn interpolate(samples: &[f64], phase: f64) -> f64 {
    let point = phase * point_count(samples);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let i = point as usize % samples.len();
    let next = samples[(i + 1) % samples.len()];
    (next - samples[i]).mul_add(point.fract(), samples[i])
}
