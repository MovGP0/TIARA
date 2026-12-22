use crate::{Mode, Settings, Slope};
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
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Trace {
    pub volts: Vec<f64>,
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
const fn seconds(ps: u64) -> f64 {
    ps as f64 * 1e-12
}

impl Slope {
    /// Fraction of a sample interval at which the signal meets the level.
    fn crossing(self, before: f64, after: f64, level: f64) -> Option<f64> {
        let crosses = match self {
            Self::Rising => before < level && level <= after,
            Self::Falling => before > level && level >= after,
        };
        crosses.then(|| (level - before) / (after - before))
    }
}

impl Settings {
    /// Scan complete windows only. The last width-1 samples are enough to
    /// discover a trigger whose post-trigger data arrives in the next batch.
    pub(crate) fn sweep(
        &self,
        rows: &[[f64; 4]],
        active: [bool; 4],
        last: u64,
        step: u64,
        mode: Mode,
    ) -> Result<(usize, Option<Capture>), String> {
        let intervals = picoseconds(self.seconds_per_div * 10.0)?.div_ceil(step);
        let count = usize::try_from(intervals).map_err(|_| "Invalid waveform length")?;
        if rows.len() <= count {
            return Ok((count, None));
        }
        // Keep both samples bracketing the crossing, even at either screen edge.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = (picoseconds((5.0 + self.position_div) * self.seconds_per_div)?.div_ceil(step)
            as usize)
            .clamp(1, count);
        let trigger = self.trigger;
        let edge = |(offset, window): (usize, &[[f64; 4]])| {
            trigger
                .slope
                .crossing(
                    window[index - 1][trigger.source],
                    window[index][trigger.source],
                    trigger.level_volts,
                )
                .map(|fraction| (offset, Some(fraction)))
        };
        let mut windows = rows.windows(count + 1).enumerate();
        let event = if mode == Mode::Single {
            windows.find_map(edge)
        } else {
            windows
                .rev()
                .find_map(edge)
                .or_else(|| trigger.auto.then_some((rows.len() - count - 1, None)))
        };
        let Some((start, fraction)) = event else {
            return Ok((count, None));
        };
        let start_ps = last - (rows.len() - start - 1) as u64 * step;
        let step_seconds = seconds(step);
        let trigger_seconds = fraction
            .map(|f| f.mul_add(step_seconds, seconds(start_ps + (index - 1) as u64 * step)));
        let mut channels = [None, None, None, None];
        for (i, channel) in channels.iter_mut().enumerate() {
            if active[i] {
                let volts: Vec<_> = rows[start..=start + count]
                    .iter()
                    .map(|row| row[i])
                    .collect();
                let measurements = Measurements::from_samples(&volts, step_seconds)?;
                *channel = Some(Trace {
                    volts,
                    measurements,
                });
            }
        }
        Ok((
            count,
            Some(Capture {
                start_seconds: seconds(start_ps),
                step_seconds,
                trigger_seconds,
                channels,
            }),
        ))
    }
}

impl Measurements {
    fn from_samples(volts: &[f64], step: f64) -> Result<Self, String> {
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
            let mut n = 0.0;
            for pair in volts.windows(2) {
                let (a, b) = (pair[0] / scale, pair[1] / scale);
                n += 1.0;
                mean += (a.midpoint(b) - mean) / n;
                square += ((a * a).midpoint(b * b) - square) / n;
            }
        }
        let level = min_volts.midpoint(max_volts);
        let frequency_hz = frequency(volts, level, step, Slope::Rising)
            .or_else(|| frequency(volts, level, step, Slope::Falling));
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
fn frequency(volts: &[f64], level: f64, step: f64, slope: Slope) -> Option<f64> {
    let mut crossings = volts.windows(2).zip(0_u32..).filter_map(|(pair, i)| {
        slope
            .crossing(pair[0], pair[1], level)
            .map(|ratio| f64::from(i) + ratio)
    });
    let first = crossings.next()?;
    let (last, periods) = crossings.zip(1_u32..).last()?;
    Some(f64::from(periods) / ((last - first) * step))
}
