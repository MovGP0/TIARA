//! Frequency and recording state shared by the two quick meters.

use super::{ChannelId, Frame, Quantity, sample_window};
use serde::{Deserialize, Serialize};

/// A control applies to just one meter and never changes its circuit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QuickControl {
    Cycle,
    Clear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Statistic {
    Maximum,
    Minimum,
    Average,
    Present,
}

/// SI results from completed conversions, excluding any acquired during Hold.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct QuickStatistics {
    pub selected: Statistic,
    pub count: u32,
    pub maximum: f64,
    pub minimum: f64,
    pub average: f64,
}

impl QuickStatistics {
    /// Begin with the displayed value. Cycling never counts the same value again.
    ///
    /// # Errors
    /// Starting a recording requires a completed, finite reading.
    pub fn control(
        state: &mut Option<Self>,
        control: QuickControl,
        displayed: Option<f64>,
    ) -> Result<(), String> {
        if control == QuickControl::Clear {
            *state = None;
        } else if let Some(record) = state {
            record.selected = match record.selected {
                Statistic::Maximum => Statistic::Minimum,
                Statistic::Minimum => Statistic::Average,
                Statistic::Average => Statistic::Present,
                Statistic::Present => Statistic::Maximum,
            };
        } else {
            let value = displayed
                .filter(|v| v.is_finite())
                .ok_or("Wait for a meter reading before recording")?;
            *state = Some(Self {
                selected: Statistic::Maximum,
                count: 1,
                maximum: value,
                minimum: value,
                average: value,
            });
        }
        Ok(())
    }

    /// One call per new conversion. Weight opposite signs separately to avoid
    /// overflowing the difference between two large finite readings.
    pub fn record(&mut self, value: f64) {
        if !value.is_finite() || self.count == u32::MAX {
            return;
        }
        self.count += 1;
        self.maximum = self.maximum.max(value);
        self.minimum = self.minimum.min(value);
        let weight = f64::from(self.count).recip();
        self.average = if self.average.is_sign_positive() == value.is_sign_positive() {
            (value - self.average).mul_add(weight, self.average)
        } else {
            self.average.mul_add(1. - weight, value * weight)
        };
    }
}

/// An acquisition can span several short meter windows. Keep at most
/// 65,536 contiguous samples, clearing history if the sample clock changes.
#[derive(Debug, Clone, Default)]
pub struct FrequencyCounter {
    samples: Vec<f64>,
    step_ps: u64,
    last_ps: Option<u64>,
}

impl FrequencyCounter {
    /// Count like-direction crossings of zero on the measured input.
    /// Voltage is mean removed, whereas current keeps its DC component.
    ///
    /// # Errors
    /// Rejects missing or nonuniform data. Insufficient crossings or fewer
    /// than four samples per period produce no frequency reading.
    pub fn measure(
        &mut self,
        frames: &[Frame],
        channel: ChannelId,
        quantity: Quantity,
    ) -> Result<Option<f64>, String> {
        const LIMIT: usize = 65_536;
        let window = sample_window(frames, channel, quantity)?;
        let Some(next) = frames.get(1) else {
            self.samples.clear();
            return Ok(None);
        };
        let step = next.at_ps() - window.first_ps();
        if step != self.step_ps
            || self
                .last_ps
                .is_none_or(|t| t.checked_add(step) != Some(window.first_ps()))
        {
            self.samples.clear();
        }
        self.step_ps = step;
        self.last_ps = Some(window.last_ps());
        let frames = &frames[frames.len().saturating_sub(LIMIT)..];
        let drop_count = (self.samples.len() + frames.len()).saturating_sub(LIMIT);
        self.samples.drain(..drop_count);
        for frame in frames {
            self.samples.push(quantity.read(frame, channel)?);
        }
        let level = match quantity {
            Quantity::Amperes => 0.,
            Quantity::Volts => {
                let mut mean = 0.;
                for (n, value) in (1_u32..).zip(&self.samples) {
                    mean += (value - mean) / f64::from(n);
                }
                mean
            }
        };
        let Some(period) = crossing_interval(&self.samples, level) else {
            return Ok(None);
        };
        // Two periods retain a full pair of crossings at any starting phase.
        // Discard older cycles so a changed signal does not report a stale rate.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let keep = (2. * period).ceil() as usize + 2;
        self.samples
            .drain(..self.samples.len().saturating_sub(keep));
        #[allow(clippy::cast_precision_loss)]
        let hertz = 1e12 / (step as f64 * period);
        Ok((period >= 4. - 1e-8 && hertz.is_finite()).then_some(hertz))
    }
}

fn crossing_interval(samples: &[f64], level: f64) -> Option<f64> {
    let mut last_side: Option<(u32, f64)> = None;
    let mut crossings = [(None, 0., 0_u32); 2];
    for (i, &v) in (0_u32..).zip(samples) {
        let offset = v - level;
        if offset == 0. {
            continue;
        }
        if let Some((before, prior)) = last_side
            && (prior > 0.) != (offset > 0.)
        {
            let at = (prior / (prior - offset)).mul_add(f64::from(i - before), f64::from(before));
            let (first, last, count) = &mut crossings[usize::from(offset > 0.)];
            first.get_or_insert(at);
            *last = at;
            *count += 1;
        }
        last_side = Some((i, offset));
    }
    let (first, last, count) = crossings.into_iter().max_by_key(|(_, _, n)| *n)?;
    if count < 2 {
        return None;
    }
    let period = (last - first?) / f64::from(count - 1);
    let end = f64::from(u32::try_from(samples.len()).ok()? - 1);
    (end - last <= period * 1.5).then_some(period)
}
