use super::{Channel, Integral, ModWave, Modulation, ModulationKind, Source, clock::held_index};
use crate::{Shape, synthesis::noise, waveform::fractional_cycle};
use std::f64::consts::TAU;

impl Modulation {
    fn high(&self, elapsed: f64) -> bool {
        let high = match self.source {
            Source::Internal => held_index(elapsed * (2. * self.rate_hz), 2) == 1,
            Source::External => {
                self.bits[held_index(elapsed * self.external_rate_hz, self.bits.len())]
            }
        };
        high ^ self.inverted
    }

    pub(crate) fn value(&self, carrier: &Channel, elapsed: f64) -> f64 {
        if self.source == Source::External {
            return self.external_volts
                [held_index(elapsed * self.external_rate_hz, self.external_volts.len())]
                / 5.;
        }
        let cycles = elapsed * self.rate_hz;
        let phase = fractional_cycle(cycles);
        match self.waveform {
            ModWave::Sine => (phase * TAU).sin(),
            ModWave::Square => {
                if phase < 0.5 {
                    1.
                } else {
                    -1.
                }
            }
            ModWave::Triangle => (phase - 0.5).abs().mul_add(-4., 1.),
            ModWave::UpRamp => phase.mul_add(2., -1.),
            ModWave::DownRamp => phase.mul_add(-2., 1.),
            ModWave::Noise => noise(carrier.noise_seed, held_index(cycles * 32., 32) as u64),
            ModWave::Arbitrary => carrier.interpolate(phase * carrier.point_count()),
        }
    }

    pub(crate) fn highest_carrier(&self, hz: f64) -> f64 {
        match self.kind {
            ModulationKind::Fm => hz + self.deviation_hz,
            ModulationKind::Fsk => hz.max(self.hop_hz),
            _ => hz,
        }
    }

    pub(crate) fn sample_interval(&self, carrier: &Channel) -> f64 {
        // PWM reads the modulator once per pulse. Its pulse corners already
        // have explicit integration stops, even for a fast arbitrary table.
        if self.kind == ModulationKind::Pwm {
            return f64::INFINITY;
        }
        let rate = self.active_rate_hz();
        let factor = if self.source == Source::External {
            1.
        } else if self.is_keyed() {
            2.
        } else {
            match self.waveform {
                ModWave::Noise => 32.,
                ModWave::Arbitrary => (2. * carrier.point_count()).max(64.),
                _ => 64.,
            }
        };
        (factor * rate).recip()
    }

    pub(crate) fn amplitude_bound(&self, carrier: f64) -> f64 {
        match self.kind {
            ModulationKind::Am => carrier * self.envelope(1.),
            ModulationKind::Ask => carrier.max(self.alternate_vpp),
            _ => carrier,
        }
    }

    fn envelope(&self, m: f64) -> f64 {
        let depth = self.depth_percent / 100.;
        // The DG1000Z specifies half the carrier amplitude at zero depth.
        if self.suppressed {
            depth * m
        } else {
            depth.mul_add(m, 1.) / 2.
        }
    }
}

impl Channel {
    /// Return the signal's AC contribution at the open-circuit terminals.
    pub(crate) fn modulated(&self, elapsed: f64, gain: f64, integral: &Integral) -> f64 {
        let m = &self.modulation;
        let mut cycles = elapsed * self.frequency_hz;
        let mut phase = self.phase_degrees;
        let mut amplitude = self.amplitude_vpp;
        match m.kind {
            ModulationKind::Am => amplitude *= m.envelope(m.value(self, elapsed)),
            ModulationKind::Fm => {
                cycles = m.deviation_hz.mul_add(integral.fm(self, elapsed), cycles);
            }
            ModulationKind::Pm => {
                phase = m.deviation_degrees.mul_add(m.value(self, elapsed), phase);
            }
            ModulationKind::Ask => {
                amplitude = if m.high(elapsed) {
                    amplitude.max(m.alternate_vpp)
                } else {
                    amplitude.min(m.alternate_vpp)
                }
            }
            ModulationKind::Fsk => {
                let high = integral.high_seconds(self, elapsed);
                cycles = (m.hop_hz - self.frequency_hz).mul_add(high, cycles);
            }
            ModulationKind::Psk => {
                if m.high(elapsed) {
                    phase = m.alternate_degrees;
                }
            }
            ModulationKind::Pwm => (),
        }
        let position = fractional_cycle(cycles + phase / 360.);
        let limit = self.modulated_limit(gain);
        let peak = (amplitude * gain / 2.).clamp(-limit, limit);
        self.carrier(elapsed, position) * peak
    }

    pub(crate) fn modulated_limit(&self, gain: f64) -> f64 {
        if self.shape == Shape::Sine
            && self.modulation.kind == ModulationKind::Fm
            && self.max_hz() > self.shape.limit_hz()
        {
            // The final 1 kHz of permitted FM overrun limits sine to 2 Vpp.
            self.max_peak().min(gain)
        } else {
            self.max_peak()
        }
    }
}
