use crate::{
    Channel, Integral, Mode, NOISE_RATE_HZ, OUTPUT_OHMS, Run, Shape, State, Trigger,
    synthesis::noise,
};
use serde::Serialize;
use std::f64::consts::TAU;

/// Predicted waveform at the selected load, independent of the output switch.
/// Live circuit voltages are obtained by solving the drives instead.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub volts: Vec<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub times_seconds: Option<Vec<f64>>,
    pub duration_seconds: f64,
    pub clipped: bool,
}

impl Channel {
    pub(crate) fn preview(&self, integral: &Integral) -> Preview {
        // Limit the span to a few cycles to avoid aliasing long sweeps or bursts.
        let duration_seconds = match self.mode {
            Mode::Continuous | Mode::Burst if self.shape == Shape::Noise => 256. / NOISE_RATE_HZ,
            Mode::Continuous if self.sum.enabled && self.sum.ratio_percent > 0. => {
                (2. / self.frequency_hz).min(64. / self.sum.frequency_hz)
            }
            Mode::Continuous => self.point_rate().map_or(2.0 / self.frequency_hz, |rate| {
                (2. * self.point_count()).min(128.) / rate
            }),
            Mode::Sweep => self.sweep_period().min(4.0 / self.max_hz()),
            Mode::Burst if self.burst.trigger == Trigger::Internal => {
                self.burst_period_seconds.min(4.0 / self.frequency_hz)
            }
            Mode::Burst => 4.0 / self.frequency_hz,
            Mode::Modulation => {
                let rate = self.modulation.repetition_hz();
                let period = self.frequency_hz.recip();
                let span = (2. / rate).clamp(2. * period, 16. * period);
                if self.shape == Shape::Pulse {
                    // PWM has one width per pulse, even for a fast modulator.
                    span
                } else {
                    span.min(64. / self.max_hz().max(rate))
                }
            }
        };
        let gain = self.compensation();
        let mut clipped = self.exceeds_limits(gain);
        let mut times = Vec::new();
        let mut volts = Vec::new();
        let delay = if self.mode == Mode::Burst {
            self.burst.delay_seconds
        } else {
            0.
        };
        if delay > 0. {
            let idle = self.open_circuit(0., integral, Run::PREVIEW) / gain;
            times.extend([0., delay]);
            volts.extend([idle, idle]);
        }
        for local in self.preview_times(duration_seconds) {
            let time = delay + local;
            // Draw the left limit and the new point at the same time so a
            // held sample is never mistaken for a linear interpolation.
            if self.point_rate().is_some()
                && let Some(previous) = volts.last().copied()
            {
                times.push(time);
                volts.push(previous);
            }
            let open = self.signal(time, gain, integral, Run::PREVIEW);
            clipped |= open.abs() > 10.;
            times.push(time);
            volts.push(open.clamp(-10., 10.) / gain);
        }
        Preview {
            volts,
            times_seconds: (self.shape == Shape::Pulse
                || self.point_rate().is_some()
                || self.mode == Mode::Burst)
                .then_some(times),
            duration_seconds: duration_seconds + delay,
            clipped,
        }
    }

    fn preview_times(&self, duration: f64) -> Vec<f64> {
        if let Some(rate) = self.point_rate() {
            let shift = (self.phase_degrees / 360. * self.point_count()).rem_euclid(1.);
            return std::iter::once(0.)
                .chain(
                    (1..=128)
                        .map(|i| (f64::from(i) - shift) / rate)
                        .take_while(|&t| t < duration),
                )
                .chain(std::iter::once(duration))
                .collect();
        }
        let intervals =
            if self.mode == Mode::Modulation || self.sum.enabled && self.sum.ratio_percent > 0. {
                1024
            } else {
                256
            };
        let mut times = (0..=intervals)
            .map(|i| duration * f64::from(i) / f64::from(intervals))
            .collect();
        if self.shape == Shape::Pulse {
            self.insert_pulse_edges(&mut times, duration);
        }
        if self.mode == Mode::Burst
            && let Some(stop) = self.burst_end(Run::PREVIEW)
            && stop < duration
        {
            // Sample the left limit a clock tick before the idle transition.
            times.extend([stop - 1e-12, stop]);
            times.sort_by(f64::total_cmp);
            times.dedup();
        }
        times
    }

    fn exceeds_limits(&self, gain: f64) -> bool {
        if self.mode == Mode::Modulation {
            return self.modulation.amplitude_bound(self.amplitude_vpp) * gain / 2.
                > self.modulated_limit(gain);
        }
        if self.sum.enabled && self.sum.peak(self.amplitude_vpp * gain / 2.) > self.sum.max_peak() {
            return true;
        }
        let (min, max) = match self.shape {
            Shape::Dc => (0.0, 0.0),
            Shape::Harmonic => {
                return self.amplitude_vpp * gain / 2. > self.max_peak()
                    || self.harmonics.active().any(|(order, h)| {
                        let limit = if order * self.frequency_hz > 10e6 {
                            5.
                        } else {
                            10.
                        };
                        h.amplitude_vpp * gain / 2. > limit
                    });
            }
            Shape::Arbitrary => {
                let initial = if self.mode == Mode::Burst {
                    self.idle_value()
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
        (self.shape != Shape::Dc && peak > self.max_peak())
            || min.mul_add(peak, offset) < -10.0
            || max.mul_add(peak, offset) > 10.0
    }

    pub(crate) fn max_peak(&self) -> f64 {
        if self.max_hz() > 10e6 { 5.0 } else { 10.0 }
    }

    fn compensation(&self) -> f64 {
        self.load_ohms.map_or(1.0, |r| 1.0 + OUTPUT_OHMS / r)
    }

    /// The programmed load compensates both offset and amplitude. It never
    /// inserts a second load into the device under test.
    pub(crate) fn open_circuit(&self, elapsed: f64, integral: &Integral, run: Run) -> f64 {
        self.signal(elapsed, self.compensation(), integral, run)
            .clamp(-10., 10.)
    }

    fn signal(&self, elapsed: f64, gain: f64, integral: &Integral, run: Run) -> f64 {
        let offset = self.offset_volts * gain;
        if self.mode == Mode::Modulation {
            return self.modulated(elapsed, gain, integral) + offset;
        }
        let requested = self.amplitude_vpp * gain / 2.;
        let peak = requested.min(self.max_peak());
        let combined = if self.sum.enabled {
            let added = self.sum.peak(requested).min(self.sum.max_peak());
            self.sum.signal(self, elapsed).mul_add(added, offset)
        } else {
            offset
        };
        if self.shape == Shape::Harmonic {
            let phase =
                fractional_cycle(elapsed.mul_add(self.frequency_hz, self.phase_degrees / 360.));
            let extra = self.harmonics.signal(phase, self.frequency_hz, gain);
            return (phase * TAU).sin().mul_add(peak, extra + combined);
        }
        self.normalized(elapsed, run).mul_add(peak, combined)
    }

    fn normalized(&self, elapsed: f64, run: Run) -> f64 {
        let (elapsed, cycles) = match self.mode {
            Mode::Continuous | Mode::Modulation => (elapsed, elapsed * self.frequency_hz),
            Mode::Sweep => (elapsed, self.scan(elapsed, run).cycles),
            Mode::Burst => {
                let (state, local) = self.burst_at(elapsed, run);
                if matches!(state, State::Delay | State::Waiting) {
                    return self.idle_value();
                }
                (local, local * self.frequency_hz)
            }
        };
        let phase = fractional_cycle(cycles + self.phase_degrees / 360.0);
        self.carrier(elapsed, phase)
    }

    pub(crate) fn carrier(&self, elapsed: f64, phase: f64) -> f64 {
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
            Shape::Pulse => self.pulse(elapsed, phase),
            Shape::Ramp => {
                let height = if phase < duty {
                    phase / duty
                } else {
                    (1.0 - phase) / (1.0 - duty)
                };
                height.mul_add(2.0, -1.0)
            }
            Shape::Arbitrary => self.arbitrary(elapsed, phase),
            Shape::Noise => {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let index = whole_points(elapsed * NOISE_RATE_HZ) as u64;
                noise(self.noise_seed, index)
            }
            Shape::Dc | Shape::Harmonic => 0.0,
        }
    }

    fn arbitrary(&self, elapsed: f64, phase: f64) -> f64 {
        let n = self.point_count();
        let point = self.point_rate().map_or(phase * n, |rate| {
            let shift = self.phase_degrees / 360. * n;
            whole_points(elapsed.mul_add(rate, shift)).rem_euclid(n)
        });
        self.interpolate(point)
    }

    pub(crate) fn interpolate(&self, point: f64) -> f64 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let i = point as usize % self.samples.len();
        let next = self.samples[(i + 1) % self.samples.len()];
        (next - self.samples[i]).mul_add(point.fract(), self.samples[i])
    }

    /// Bound the solver's hold interval by the period and shortest feature.
    pub(crate) fn sample_interval(&self) -> Option<f64> {
        let base = self.carrier_interval()?;
        if self.mode == Mode::Modulation {
            Some(base.min(self.modulation.sample_interval(self)))
        } else if self.sum.enabled && self.sum.ratio_percent > 0. {
            Some(base.min(self.sum.sample_interval(self)))
        } else {
            Some(base)
        }
    }

    fn carrier_interval(&self) -> Option<f64> {
        if self.shape == Shape::Dc {
            return None;
        }
        let feature = match self.shape {
            Shape::Square | Shape::Pulse => {
                self.duty_percent.min(100.0 - self.duty_percent) / 400.0
            }
            Shape::Arbitrary => {
                if let Some(rate) = self.point_rate() {
                    return Some(rate.recip());
                }
                0.5 / self.point_count()
            }
            Shape::Noise => return Some(NOISE_RATE_HZ.recip()),
            Shape::Harmonic => {
                let highest = self
                    .harmonics
                    .active()
                    .map(|(order, _)| order)
                    .fold(1., f64::max);
                return Some((64. * highest * self.frequency_hz).recip());
            }
            _ => 1.0,
        };
        Some(feature.min(1.0 / 64.0) / self.max_hz())
    }
}

// Resist a one-ulp rounding error at a wrap (e.g. 30 ms / 10 ms).
pub fn fractional_cycle(cycles: f64) -> f64 {
    let phase = cycles.rem_euclid(1.0);
    if 1.0 - phase <= f64::EPSILON * cycles.abs().max(1.0) {
        0.0
    } else {
        phase
    }
}

pub fn whole_points(value: f64) -> f64 {
    let nearest = value.round();
    if (value - nearest).abs() <= 2. * f64::EPSILON * value.abs().max(1.) {
        nearest
    } else {
        value.floor()
    }
}
