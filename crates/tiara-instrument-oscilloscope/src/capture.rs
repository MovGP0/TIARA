use crate::{AcquisitionMode, Decoded, Mode, Row, Scope, Settings, Slope};
use serde::Serialize;
use tiara_simulation::instrument::picoseconds;

/// The first sample is at `start_seconds`. Each trace uses the same grid.
/// The interpolated edge time is absent for a free-running capture.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capture {
    pub start_seconds: f64,
    pub step_seconds: f64,
    pub trigger_seconds: Option<f64>,
    pub channels: [Option<Trace>; 4],
    pub source_ranges: [Option<[f64; 2]>; 4],
    pub forced: bool,
    pub decoded: Vec<Decoded>,
    pub averaged: u32,
    pub source_step_seconds: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub times_seconds: Option<Vec<f64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Trace {
    pub volts: Vec<f64>,
    pub raw: Vec<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub peaks: Option<Vec<Option<[f64; 2]>>>,
    pub measurements: Measurements,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Measurements {
    pub min_volts: f64,
    pub max_volts: f64,
    pub peak_to_peak_volts: f64,
    pub mean_volts: f64,
    pub rms_volts: f64,
    pub frequency_hz: Option<f64>,
}

// The simulation clock only accepts integers exactly representable in binary64.
#[allow(clippy::cast_precision_loss)]
pub const fn seconds(ps: u64) -> f64 {
    ps as f64 * 1e-12
}

impl Settings {
    pub(crate) fn interval(&self, step: Option<u64>) -> Result<Option<u64>, String> {
        let span = picoseconds(self.seconds_per_div * 10.0)?;
        let limit = u64::from(self.acquisition.max_intervals());
        // At the requested rate avoid halving the depth due to 1 ps rounding.
        let target = if self.acquisition.depth == 0 {
            span.div_ceil(limit)
        } else {
            (span + limit / 2) / limit
        };
        Ok(step.map(|dt| dt * target.max(1).div_ceil(dt)))
    }
}

impl Scope {
    pub(crate) fn sweep(&mut self, active: [bool; 4], step: u64) -> Result<(), String> {
        let settings = self.settings;
        let span = picoseconds(settings.seconds_per_div * 10.0)?;
        let count = usize::try_from(span.div_ceil(step))
            .map_err(|_| "Invalid waveform length")?
            .min(settings.acquisition.max_intervals() as usize);
        if self.history.len() <= count {
            return Ok(());
        }
        let index = usize::try_from(
            picoseconds((5.0 + settings.position_div) * settings.seconds_per_div)?.div_ceil(step),
        )
        .unwrap_or(count)
        .clamp(1, count);
        let rows: Vec<_> = self.history.iter().map(|r| r.value).collect();
        let last = self.history[self.history.len() - 1].tick;
        let events = self.trigger_state.find_all(
            &settings.trigger,
            &rows,
            active,
            last,
            step,
            (index, count),
        )?;
        let auto = settings.trigger.auto
            && self.mode != Mode::Single
            && !matches!(
                settings.acquisition.mode,
                AcquisitionMode::Segments | AcquisitionMode::Average
            );
        let latest = self.history.len() - count - 1;
        let mut windows = Vec::new();
        if self.force_pending {
            windows.push((latest, Some(1.0)));
        } else if events.is_empty() && auto {
            windows.push((latest, None));
        } else if self.mode == Mode::Single {
            windows.extend(events.first().map(|&(i, f)| (i, Some(f))));
        } else if self.archive.running || settings.acquisition.mode == AcquisitionMode::Average {
            windows.extend(events.into_iter().map(|(i, f)| (i, Some(f))));
        } else {
            windows.extend(events.last().map(|&(i, f)| (i, Some(f))));
        }
        for (start, fraction) in windows {
            let time = fraction
                .map(|f| f.mul_add(seconds(step), seconds(self.history[start + index - 1].tick)));
            let mut capture = self.make_capture(
                &self.history[start..=start + count],
                active,
                seconds(step),
                time,
            )?;
            capture.decoded = self.trigger_state.decode(
                &settings.trigger,
                &rows[start..=start + count],
                active,
                self.history[start].tick,
                step,
            )?;
            self.force_pending = false;
            if settings.acquisition.mode == AcquisitionMode::Average {
                capture = self.accumulate(capture)?;
            }
            self.accept(capture);
            if self.mode == Mode::Stop {
                return Ok(());
            }
        }
        self.history.drain(..self.history.len() - count);
        Ok(())
    }

    fn accept(&mut self, capture: Capture) {
        let stop = self.archive.accept(&self.settings, &capture);
        self.capture = Some(capture);
        if stop || self.mode == Mode::Single {
            self.stop();
        }
    }

    pub(crate) fn roll(&mut self, active: [bool; 4]) -> Result<(), String> {
        let Some(last) = self.history.last().map(|r| r.tick) else {
            return Ok(());
        };
        let span = picoseconds(self.settings.seconds_per_div * 10.0)?;
        let start = last.saturating_sub(span);
        let keep = self.settings.acquisition.max_intervals() as usize + 1;
        let remove = self
            .history
            .partition_point(|r| r.tick < start)
            .max(self.history.len().saturating_sub(keep));
        self.history.drain(..remove);
        if self.history.len() < 2 {
            return Ok(());
        }
        let dt = seconds(last - self.history[0].tick)
            / f64::from(u32::try_from(self.history.len() - 1).map_err(|_| "Invalid roll length")?);
        let mut capture = self.make_capture(&self.history, active, dt, None)?;
        capture.times_seconds = Some(self.history.iter().map(|r| seconds(r.tick)).collect());
        capture.start_seconds = seconds(last) - seconds(span);
        self.accept(capture);
        Ok(())
    }

    fn make_capture(
        &self,
        rows: &[Row],
        active: [bool; 4],
        step: f64,
        trigger: Option<f64>,
    ) -> Result<Capture, String> {
        let mut channels = [None, None, None, None];
        let mut source_ranges = [None; 4];
        for (i, c) in self.settings.channels.iter().enumerate() {
            if !active[i] {
                continue;
            }
            let volts: Vec<_> = rows.iter().map(|r| r.value[i]).collect();
            let ticks = (self.settings.acquisition.mode == AcquisitionMode::Roll).then_some(rows);
            let measurements = Measurements::from_samples(&volts, step, ticks)?;
            source_ranges[i] = Some([measurements.min_volts, measurements.max_volts]);
            if c.enabled {
                let peaks = (self.settings.acquisition.mode == AcquisitionMode::Peak).then(|| {
                    // Keep empty display intervals explicitly empty on a sparse
                    // shared clock. A peak is never interpolated into a gap.
                    let bins = self.settings.acquisition.requested_intervals() as usize;
                    let mut envelope = vec![None; bins + 1];
                    let last = rows.len().saturating_sub(1).max(1);
                    for (j, r) in rows.iter().enumerate() {
                        let index = (j * bins + last / 2) / last;
                        envelope[index] = Some([r.min[i], r.max[i]]);
                    }
                    envelope
                });
                channels[i] = Some(Trace {
                    volts,
                    measurements,
                    raw: rows.iter().map(|r| r.raw[i]).collect(),
                    peaks,
                });
            }
        }
        Ok(Capture {
            start_seconds: seconds(rows[0].tick),
            step_seconds: step,
            trigger_seconds: trigger,
            channels,
            source_ranges,
            forced: self.force_pending,
            decoded: Vec::new(),
            averaged: 1,
            times_seconds: None,
            source_step_seconds: self.step_ps.map_or(step, seconds),
        })
    }

    fn accumulate(&mut self, mut next: Capture) -> Result<Capture, String> {
        if let Some(previous) = &self.average
            && previous.averaged < self.settings.acquisition.averages
        {
            next.averaged = previous.averaged + 1;
            for (prior, current) in previous.channels.iter().zip(&mut next.channels) {
                if let (Some(a), Some(b)) = (prior, current) {
                    for (avg, sample) in a.volts.iter().zip(&mut b.volts) {
                        *sample = (*sample - avg) / f64::from(next.averaged) + avg;
                    }
                    b.measurements = Measurements::from_samples(&b.volts, next.step_seconds, None)?;
                }
            }
        }
        self.average = Some(next.clone());
        Ok(next)
    }
}

impl Measurements {
    fn from_samples(volts: &[f64], step: f64, timed: Option<&[Row]>) -> Result<Self, String> {
        let min_volts = volts.iter().copied().fold(f64::INFINITY, f64::min);
        let max_volts = volts.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let peak_to_peak_volts = max_volts - min_volts;
        if !peak_to_peak_volts.is_finite() {
            return Err("Oscilloscope peak-to-peak voltage exceeds numerical range".into());
        }

        // Integrate over intervals, so a repeated endpoint on a periodic
        // signal has half weight at each end. Normalize before squaring.
        let scale = min_volts.abs().max(max_volts.abs());
        let mut mean: f64 = 0.0;
        let mut square: f64 = 0.0;
        if scale > 0.0 {
            let mut duration = 0.0;
            for (i, pair) in volts.windows(2).enumerate() {
                let (a, b) = (pair[0] / scale, pair[1] / scale);
                let width = timed.map_or(1.0, |r| seconds(r[i + 1].tick - r[i].tick));
                duration += width;
                let weight = width / duration;
                mean = (a.midpoint(b) - mean).mul_add(weight, mean);
                square = ((a * a).midpoint(b * b) - square).mul_add(weight, square);
            }
        }
        let level = min_volts.midpoint(max_volts);
        let frequency_hz = frequency(volts, level, step, timed, Slope::Rising)
            .or_else(|| frequency(volts, level, step, timed, Slope::Falling));
        Ok(Self {
            min_volts,
            max_volts,
            peak_to_peak_volts,
            mean_volts: scale * mean,
            rms_volts: scale * square.sqrt(),
            frequency_hz,
        })
    }
}

/// Average complete periods between like-slope interpolated mid-level crossings.
fn frequency(
    volts: &[f64],
    level: f64,
    step: f64,
    timed: Option<&[Row]>,
    slope: Slope,
) -> Option<f64> {
    let mut crossings = volts.windows(2).zip(0_u32..).filter_map(|(pair, i)| {
        slope.crossing(pair[0], pair[1], level).map(|ratio| {
            timed.map_or_else(
                || (f64::from(i) + ratio) * step,
                |r| {
                    let j = i as usize;
                    ratio.mul_add(
                        seconds(r[j + 1].tick - r[j].tick),
                        seconds(r[j].tick - r[0].tick),
                    )
                },
            )
        })
    });
    let first = crossings.next()?;
    let (last, periods) = crossings.zip(1_u32..).last()?;
    Some(f64::from(periods) / (last - first))
}
