//! Reciprocal counter on the measured differential input. The source clock
//! determines only the spacing of samples, never the number of cycles.

use super::{Frame, Meter, Mode, Reading};
use std::collections::VecDeque;
use tiara_simulation::instrument::{Sample, SampleWindow};

const HISTORY: usize = 4096;
const MIN_SAMPLES: f64 = 8.0;

#[derive(Debug, Clone)]
pub struct Counter {
    samples: VecDeque<f64>,
    step: u64,
}

impl Counter {
    pub(super) const fn new() -> Self {
        Self {
            samples: VecDeque::new(),
            step: 0,
        }
    }

    fn period(&self) -> Option<f64> {
        let (&first, &last) = (self.samples.front()?, self.samples.back()?);
        let (min, max) = self
            .samples
            .iter()
            .fold((first, last), |(lo, hi), &v| (v.min(lo), hi.max(v)));
        let swing = max - min;
        if !swing.is_finite() || swing <= 1e-10 * max.abs().max(min.abs()) {
            return None;
        }
        let level = min.midpoint(max);
        let rearm = (-0.1_f64).mul_add(swing, level);
        let mut prior = first;
        let mut armed = false;
        let mut start = None;
        let mut end = None;
        let mut count = 0_u32;
        let mut index = 0.0;
        for &v in &self.samples {
            if prior <= rearm {
                armed = true;
            }
            if armed && prior < level && v >= level {
                let crossing = index - 1.0 + (level - prior) / (v - prior);
                if let Some(previous) = end {
                    if crossing - previous < MIN_SAMPLES {
                        return None;
                    }
                    count += 1;
                }
                start.get_or_insert(crossing);
                end = Some(crossing);
                armed = false;
            }
            index += 1.0;
            prior = v;
        }
        if count == 0 {
            return None;
        }
        let samples = (end? - start?) / f64::from(count);
        if index - 1.0 - end? > 1.5 * samples {
            return None;
        }
        // LAST_TICK is 2^53 - 1, so a difference is exactly representable.
        #[allow(clippy::cast_precision_loss)]
        let seconds = self.step as f64 * 1e-12;
        Some(samples * seconds)
    }
}

impl Meter {
    pub(super) fn count_periods(
        &mut self,
        frames: &[Frame],
        window: SampleWindow,
    ) -> Result<Reading, String> {
        let mut previous = self.last_ps;
        for frame in frames {
            let sample = match frame.sample(self.active_input().channel()) {
                Some(Sample::Volts(v) | Sample::Amperes(v)) => v,
                Some(Sample::Terminal(pair)) => pair.volts,
                _ => return Err("Missing input for frequency measurement".into()),
            };
            if let Some(last) = previous {
                let step = frame.at_ps() - last;
                if self.counter.step != 0 && step != self.counter.step {
                    self.counter.samples.clear();
                }
                self.counter.step = step;
            }
            if self.counter.samples.len() == HISTORY {
                self.counter.samples.pop_front();
            }
            self.counter.samples.push_back(sample);
            previous = Some(frame.at_ps());
        }
        if let Some(period) = self.counter.period() {
            let value = if self.active_mode() == Mode::Frequency {
                period.recip()
            } else {
                period
            };
            self.publish(window.last_ps(), value)
        } else {
            self.last_ps = Some(window.last_ps());
            if self.alternate {
                self.secondary = Reading::Waiting;
                return Ok(self.reading());
            }
            self.latest = Reading::Waiting;
            Ok(self.completed_reading())
        }
    }
}
