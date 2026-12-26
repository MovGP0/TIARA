//! Device-owned running statistics for accepted measurements.

use super::{Meter, Reading};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StatisticsControl {
    Pause,
    Resume,
    Clear,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Statistics {
    pub paused: bool,
    pub count: u32,
    pub minimum: f64,
    pub maximum: f64,
    pub average: f64,
}

impl Meter {
    #[must_use]
    pub const fn statistics(&self) -> Statistics {
        self.statistics
    }

    /// Clearing keeps a paused register paused. Hold freezes this register too.
    pub fn control_statistics(&mut self, control: StatisticsControl) {
        match control {
            StatisticsControl::Pause => self.statistics.paused = true,
            StatisticsControl::Resume => self.statistics.paused = self.statistics.count == u32::MAX,
            StatisticsControl::Clear => {
                self.statistics = Statistics {
                    paused: self.statistics.paused,
                    ..Statistics::default()
                };
            }
        }
    }

    pub(super) fn completed_reading(&mut self) -> Reading {
        if let Reading::Value { value, .. } = self.latest
            && self.held.is_none()
        {
            self.statistics.add(value);
        }
        self.check_stability();
        self.reading()
    }
}

impl Statistics {
    pub(super) const EMPTY: Self = Self {
        paused: false,
        count: 0,
        minimum: 0.0,
        maximum: 0.0,
        average: 0.0,
    };

    fn add(&mut self, value: f64) {
        if self.paused || self.count == u32::MAX || !value.is_finite() {
            return;
        }
        if self.count == 0 {
            self.minimum = value;
            self.maximum = value;
            self.average = value;
        } else {
            self.minimum = self.minimum.min(value);
            self.maximum = self.maximum.max(value);
            let next = f64::from(self.count) + 1.0;
            // Opposite signs could overflow a subtraction before the division.
            if value.is_sign_positive() == self.average.is_sign_positive() {
                self.average += (value - self.average) / next;
            } else {
                self.average += value / next - self.average / next;
            }
        }
        self.count += 1;
        if self.count == u32::MAX {
            self.paused = true;
        }
    }
}
