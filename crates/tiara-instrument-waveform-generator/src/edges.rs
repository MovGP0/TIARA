//! Substeps for analog corners and table holds, independent of display pixels.
use crate::{Channel, Generator, LAST_TICK, Mode, ModulationKind, Run, Shape, SweepKind, Trigger};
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
            if let Some(clock) = self.sync_clock(i) {
                window.sync(clock)?;
            }
            // A discontinuity in a modulator or added source can fall between
            // two integration steps, even when the carrier is smooth.
            if wave.mode == Mode::Modulation
                && let Some(rate) = wave.modulation.stop_rate_hz()
            {
                window.points(rate, 0.)?;
            }
            if wave.sum.enabled
                && wave.sum.ratio_percent > 0.
                && matches!(wave.sum.source, Shape::Square | Shape::Noise)
            {
                window.points(2. * wave.sum.frequency_hz, 0.)?;
            }
            if wave.mode == Mode::Burst {
                window.bursts(wave, self.runs[i])?;
            } else if wave.mode == Mode::Sweep {
                window.scans(wave, self.runs[i])?;
            } else if let Some(rate) = wave.point_rate() {
                window.points(rate, wave.phase_degrees / 360.0 * wave.point_count())?;
            } else if wave.shape == Shape::Pulse {
                window.train(wave, 0., window.elapsed(start), window.elapsed(end))?;
            }
        }
        Ok(ticks.into_iter().collect())
    }
}

impl Generator {
    /// Reciprocal of the suggested 128-sample bench meter window for one
    /// output (zero-based). Capture whole periods of both signals when
    /// possible. Otherwise use a rolling window with at least eight samples
    /// per cycle at the highest carrier, hop or secondary frequency.
    #[must_use]
    pub fn meter_window_hz(&self, index: usize) -> Option<f64> {
        let wave = self.settings.channels.get(index)?;
        let carrier = wave.fundamental_hz()?;
        let longest = tiara_simulation::instrument::METER_SAMPLES / 8;
        if wave.mode == Mode::Sweep {
            return Some(carrier.max(wave.max_hz() / f64::from(longest)));
        }
        let other = if wave.mode == Mode::Modulation {
            wave.modulation.repetition_hz()
        } else if wave.sum.enabled && wave.sum.ratio_percent > 0. {
            wave.sum.frequency_hz
        } else {
            return Some(carrier);
        };
        let minimum = wave.max_hz().max(other) / f64::from(longest);
        if other < minimum {
            return Some(minimum);
        }
        // FM with a biased input and FSK can advance a fractional number
        // of carrier cycles per repeat, even for integer rate ratios.
        let m = &wave.modulation;
        let cycles = match (wave.mode, m.kind) {
            (Mode::Modulation, ModulationKind::Fm) => m.deviation_hz.mul_add(
                self.integrals[index].fm(wave, other.recip()),
                carrier / other,
            ),
            (Mode::Modulation, ModulationKind::Fsk) => (m.hop_hz - carrier).mul_add(
                self.integrals[index].high_seconds(wave, other.recip()),
                carrier / other,
            ),
            _ => carrier / other,
        };
        let repeats = (1..=longest).find(|&n| {
            let count = f64::from(n) * cycles;
            count >= 0.5 && (count - count.round()).abs() < 1e-10
        });
        Some(repeats.map_or(minimum, |n| minimum.max(other / f64::from(n))))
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

    fn sync(&mut self, clock: crate::sync_output::SyncClock) -> Result<(), String> {
        let start = self.elapsed(self.start);
        let end = self.elapsed(self.end);
        if clock.width <= 0. || clock.start > end + 1e-12 {
            return Ok(());
        }
        if clock.high(clock.start) {
            self.insert(clock.start, true)?;
        }
        if let Some(period) = clock.period {
            if clock.width >= period {
                return Ok(());
            }
            let first = ((start - clock.rise) / period).max(-1.);
            let last = (end - clock.rise) / period;
            for index in ordinals(first, last) {
                let rise = index.mul_add(period, clock.rise);
                for t in [rise, rise + clock.width] {
                    if t >= clock.start {
                        self.insert(t, true)?;
                    }
                }
            }
        } else {
            self.insert(clock.rise, true)?;
            self.insert(clock.rise + clock.width, true)?;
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

    fn bursts(&mut self, wave: &Channel, run: Run) -> Result<(), String> {
        if !run.started(wave) {
            return Ok(());
        }
        let start = self.elapsed(self.start);
        let end = self.elapsed(self.end);
        let delay = wave.burst.delay_seconds;
        if end < delay {
            return Ok(());
        }
        let period = wave.burst_period_seconds;
        let duration = wave.burst_end(run).unwrap_or(f64::INFINITY);
        let (first, last) = if wave.burst.trigger == Trigger::Internal {
            ((start - delay).max(0.) / period, (end - delay) / period)
        } else {
            (0., 0.)
        };
        for n in ordinals(first, last) {
            let at = n.mul_add(period, delay);
            if at > end + 1e-12 || at + duration < start {
                continue;
            }
            self.insert(at, true)?;
            self.insert(at + duration, true)?;
            if wave.shape == Shape::Pulse {
                self.train(wave, at, start.max(at), end.min(at + duration))?;
            }
        }
        Ok(())
    }

    fn scans(&mut self, wave: &Channel, run: Run) -> Result<(), String> {
        if !run.started(wave) {
            return Ok(());
        }
        let period = wave.sweep_period();
        let start = self.elapsed(self.start);
        let end = self.elapsed(self.end);
        let (first, last) = if wave.sweep.trigger == Trigger::Internal {
            (start / period, end / period)
        } else {
            (0., 0.)
        };
        for n in ordinals(first, last) {
            let at = n * period;
            let scan = at + wave.sweep.start_hold_seconds;
            let stop = scan + wave.sweep_seconds;
            self.insert(scan, false)?;
            self.insert(stop, false)?;
            self.insert(stop + wave.sweep.stop_hold_seconds, false)?;
            self.insert(at + period, false)?;
            if wave.sweep.kind == SweepKind::Step && start < stop && end > scan {
                let count = f64::from(wave.sweep.points);
                for i in 1..wave.sweep.points {
                    self.insert(
                        (f64::from(i) / count).mul_add(wave.sweep_seconds, scan),
                        false,
                    )?;
                }
            }
        }
        Ok(())
    }

    fn train(&mut self, wave: &Channel, at: f64, start: f64, end: f64) -> Result<(), String> {
        let phase = wave.phase_degrees / 360.0;
        let first = (start - at).mul_add(wave.frequency_hz, phase);
        let last = (end - at).mul_add(wave.frequency_hz, phase);
        for cycle in ordinals(first, last) {
            let base = at + (cycle - phase) / wave.frequency_hz;
            // PWM latches the deviation on the carrier edge. A phased
            // waveform can begin partway through its first pulse.
            for offset in wave.pulse_offsets_at(base.max(0.)) {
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

    #[test]
    fn keyed_and_summed_edges_follow_independent_clocks() -> Result<(), String> {
        let mut device = generator(3)?;
        let mut setup = Settings::default();
        let key = &mut setup.channels[0];
        key.mode = Mode::Modulation;
        key.modulation.kind = crate::ModulationKind::Ask;
        key.modulation.rate_hz = 2000.;
        let mix = &mut setup.channels[1];
        mix.sum.enabled = true;
        mix.sum.source = Shape::Square;
        mix.sum.frequency_hz = 1500.;
        device.configure(setup, 0)?;
        assert_eq!(device.meter_window_hz(1), Some(500.));
        device.set_enabled(0, true, 0)?;
        device.set_enabled(1, true, 1000)?;
        let ticks = device.integration_ticks(1000, 500_000_000)?;
        assert_eq!(
            ticks,
            [
                249_999_999,
                250_000_000,
                333_334_333,
                333_334_334,
                499_999_999,
                500_000_000,
            ]
        );
        device.set_enabled(1, false, 500_000_000)?;
        assert_eq!(
            device.integration_ticks(500_000_000, 800_000_000)?,
            [749_999_999, 750_000_000]
        );
        Ok(())
    }

    #[test]
    fn frequency_changes_require_whole_cycles_of_accumulated_phase() -> Result<(), String> {
        let mut device = generator(5)?;
        let mut setup = Settings::default();
        for ch in &mut setup.channels {
            ch.mode = Mode::Modulation;
            ch.modulation.rate_hz = 1000.;
        }
        let key = &mut setup.channels[0].modulation;
        key.kind = ModulationKind::Fsk;
        key.hop_hz = 2000.;
        let fm = &mut setup.channels[1].modulation;
        fm.kind = ModulationKind::Fm;
        fm.source = crate::Source::External;
        fm.external_volts = vec![2.5];
        fm.deviation_hz = 500.;
        device.configure(setup, 0)?;
        // 1.5 cycles per key period, 1.25 cycles per held FM input.
        assert_eq!(device.meter_window_hz(0), Some(500.));
        assert_eq!(device.meter_window_hz(1), Some(250.));
        Ok(())
    }

    #[test]
    fn external_pwm_uses_the_latched_width_in_split_integration_windows() -> Result<(), String> {
        let mut device = generator(4)?;
        let mut setup = Settings::default();
        let ch = &mut setup.channels[0];
        ch.shape = Shape::Pulse;
        ch.rise_seconds = 80e-9;
        ch.fall_seconds = 80e-9;
        ch.mode = Mode::Modulation;
        ch.modulation.kind = crate::ModulationKind::Pwm;
        ch.modulation.source = crate::Source::External;
        ch.modulation.width_deviation_seconds = 100e-6;
        ch.modulation.external_volts = vec![5., -5.];
        device.configure(setup, 0)?;
        assert_eq!(device.meter_window_hz(0), Some(500.));
        device.set_enabled(0, true, 0)?;
        // The 50% points include half of the full 0–100% ramp (50 ns).
        for midpoint in [600_050_000, 1_400_050_000] {
            let ticks = device.integration_ticks(midpoint - 1, midpoint + 1)?;
            assert_eq!(ticks, [midpoint]);
        }
        Ok(())
    }
}
