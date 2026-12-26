//! Substeps for analog corners and table holds, independent of display pixels.
use crate::{Channel, Generator, LAST_TICK, Mode, Shape};
use std::collections::BTreeSet;
use tiara_simulation::instrument::MAX_SOURCE_STEPS;

const TOO_MANY: &str = "Too many generator transitions. Reduce the observation window";

impl Generator {
    /// Integration stops in (start, end] for enabled channels only. Schedule
    /// relative to the channel origin, including when a batch begins mid-cycle.
    ///
    /// # Errors
    /// Refuses stale times and windows beyond the solver's work budget.
    pub fn integration_ticks(&self, start: u64, end: u64) -> Result<Vec<u64>, String> {
        self.check_time(start)?;
        if end < start || end > LAST_TICK {
            return Err("Invalid generator integration window".into());
        }
        let mut ticks = BTreeSet::new();
        for (i, wave) in self.settings.channels.iter().enumerate() {
            if !self.enabled[i] {
                continue;
            }
            let mut window = Window {
                origin: self.origins[i],
                start,
                end,
                ticks: &mut ticks,
            };
            if let Some(rate) = wave.point_rate() {
                window.points(rate, wave.phase_degrees / 360.0 * wave.point_count())?;
            } else if wave.shape == Shape::Pulse {
                window.pulses(wave)?;
            }
        }
        Ok(ticks.into_iter().collect())
    }
}

// Even the fastest point clock over LAST_TICK uses fewer than 2^40
// ordinals. Negative ordinals cover a negative phase at the first sample.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn ordinals(first: f64, last: f64) -> impl Iterator<Item = f64> {
    (first.floor() as i64..=last.ceil() as i64).map(|i| i as f64)
}

struct Window<'a> {
    origin: u64,
    start: u64,
    end: u64,
    ticks: &'a mut BTreeSet<u64>,
}

impl Window<'_> {
    // All timestamps are bounded by LAST_TICK, the binary64 integer limit.
    #[allow(clippy::cast_precision_loss)]
    fn elapsed(&self, at: u64) -> f64 {
        (at - self.origin) as f64 / 1e12
    }

    fn insert(&mut self, time: f64, jump: bool) -> Result<(), String> {
        if time < 0.0 || time > self.elapsed(self.end) + 1e-12 {
            return Ok(());
        }
        let ps = time * 1e12;
        // An abrupt change takes effect at the first tick at or after the
        // change. Preserve the last held value through the preceding tick.
        let nearest = ps.round();
        let boundary = if jump && (nearest - ps).abs() > 2.0 * f64::EPSILON * ps {
            ps.ceil()
        } else {
            nearest
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let tick = self.origin + boundary as u64;
        if tick > self.start && tick <= self.end {
            if jump && tick > self.start + 1 {
                self.ticks.insert(tick - 1);
            }
            self.ticks.insert(tick);
            if self.ticks.len() as u64 > MAX_SOURCE_STEPS {
                return Err(TOO_MANY.into());
            }
        }
        Ok(())
    }

    fn points(&mut self, rate: f64, phase: f64) -> Result<(), String> {
        // Compute each edge from the point number, never by adding a rounded
        // period. At 60 MSa/s, for example, three points take exactly 50 ns.
        let first = self.elapsed(self.start).mul_add(rate, phase);
        let last = self.elapsed(self.end).mul_add(rate, phase);
        for point in ordinals(first, last) {
            self.insert((point - phase) / rate, true)?;
        }
        Ok(())
    }

    fn pulses(&mut self, wave: &Channel) -> Result<(), String> {
        let start = self.elapsed(self.start);
        let end = self.elapsed(self.end);
        if wave.mode != Mode::Burst {
            return self.train(wave, 0.0, start, end);
        }
        let period = wave.burst_period_seconds;
        let duration = f64::from(wave.burst_cycles) / wave.frequency_hz;
        for n in ordinals(start / period, end / period) {
            let at = n * period;
            self.insert(at, true)?;
            self.insert(at + duration, true)?;
            self.train(wave, at, start.max(at), end.min(at + duration))?;
        }
        Ok(())
    }

    fn train(&mut self, wave: &Channel, at: f64, start: f64, end: f64) -> Result<(), String> {
        let phase = wave.phase_degrees / 360.0;
        let offsets = wave.pulse_offsets();
        let first = (start - at).mul_add(wave.frequency_hz, phase);
        let last = (end - at).mul_add(wave.frequency_hz, phase);
        for cycle in ordinals(first, last) {
            let base = at + (cycle - phase) / wave.frequency_hz;
            for offset in offsets {
                let t = base + offset;
                if t >= at && t <= end + 1e-12 {
                    self.insert(t, false)?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Settings, tests::generator};

    #[test]
    fn held_points_use_absolute_ordinals_and_keep_the_preceding_tick() -> Result<(), String> {
        let mut device = generator(1)?;
        let mut setup = Settings::default();
        setup.channels[0].shape = Shape::Arbitrary;
        setup.channels[0].sample_rate_hz = Some(60e6);
        device.configure(setup, 0)?;
        assert!(device.integration_ticks(0, 100_000)?.is_empty());
        device.set_enabled(0, true, 1000)?;
        let ticks = device.integration_ticks(1000, 51_000)?;
        assert_eq!(ticks, [17_666, 17_667, 34_333, 34_334, 50_999, 51_000]);
        assert_eq!(device.integration_ticks(34_333, 51_000)?, &ticks[3..]);
        assert!(device.integration_ticks(0, 1_000).is_err());
        assert!(device.integration_ticks(1000, LAST_TICK).is_err());
        Ok(())
    }

    #[test]
    fn pulse_burst_gaps_and_phase_survive_a_split_window() -> Result<(), String> {
        let mut device = generator(2)?;
        let mut setup = Settings::default();
        let ch = &mut setup.channels[1];
        ch.shape = Shape::Pulse;
        ch.frequency_hz = 1e6;
        ch.rise_seconds = 40e-9;
        ch.fall_seconds = 80e-9;
        ch.phase_degrees = -90.;
        ch.mode = Mode::Burst;
        ch.burst_period_seconds = 5e-6;
        device.configure(setup, 0)?;
        device.set_enabled(1, true, 0)?;
        let ticks = device.integration_ticks(0, 6_000_000)?;
        // First rising midpoint is one quarter-cycle plus 0.625 of 40 ns.
        for tick in [
            275_000, 775_000, 999_999, 1_000_000, 4_999_999, 5_000_000, 5_275_000, 5_775_000,
        ] {
            assert!(ticks.contains(&tick), "missing {tick} in {ticks:?}");
        }
        assert!(device.integration_ticks(1_000_000, 4_999_998)?.is_empty());
        let mut split = device.integration_ticks(0, 5_200_000)?;
        split.extend(device.integration_ticks(5_200_000, 6_000_000)?);
        assert_eq!(ticks, split);
        Ok(())
    }
}
