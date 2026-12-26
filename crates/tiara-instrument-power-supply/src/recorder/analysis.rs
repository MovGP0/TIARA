use super::Sample;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Quantity {
    Voltage,
    Current,
    Power,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Window {
    /// Front-panel channel number (1–3).
    pub channel: u8,
    pub quantity: Quantity,
    pub start_seconds: u32,
    pub end_seconds: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Analysis {
    #[serde(flatten)]
    pub window: Window,
    pub count: u32,
    pub mean: f64,
    /// Population variance of the recorded values in the inclusive window.
    pub variance: f64,
    pub minimum: f64,
    pub maximum: f64,
    pub range: f64,
}

impl Window {
    pub(super) fn analyze(self, samples: &[Sample]) -> Result<Analysis, String> {
        if !(1..=3).contains(&self.channel) {
            return Err("Choose supply channel 1, 2 or 3.".into());
        }
        if self.start_seconds > self.end_seconds
            || samples
                .first()
                .is_none_or(|s| self.start_seconds < s.seconds)
            || samples.last().is_none_or(|s| self.end_seconds > s.seconds)
        {
            return Err("Choose a time window within the recorded samples.".into());
        }
        let index = usize::from(self.channel - 1);
        let mut count = 0_u32;
        let mut mean = 0.0;
        let mut square_sum = 0.0;
        let mut minimum = f64::INFINITY;
        let mut maximum = f64::NEG_INFINITY;
        for row in samples {
            if !(self.start_seconds..=self.end_seconds).contains(&row.seconds) {
                continue;
            }
            let point = row.channels[index];
            let value = match self.quantity {
                Quantity::Voltage => point.volts,
                Quantity::Current => point.amperes,
                Quantity::Power => point.watts,
            };
            // Welford's update avoids subtracting two nearly equal squares.
            count += 1;
            let delta = value - mean;
            mean += delta / f64::from(count);
            square_sum = delta.mul_add(value - mean, square_sum);
            minimum = minimum.min(value);
            maximum = maximum.max(value);
        }
        if count == 0 {
            return Err("The selected time window contains no recorded samples.".into());
        }
        let variance = square_sum / f64::from(count);
        let range = maximum - minimum;
        if !variance.is_finite() || !range.is_finite() || !mean.is_finite() {
            return Err("Supply recorder statistics exceed the numeric range.".into());
        }
        Ok(Analysis {
            window: self,
            count,
            mean,
            variance,
            minimum,
            maximum,
            range,
        })
    }
}
