//! Four consecutive completed readings, independent of status polling.

use super::{Meter, Reading};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Tolerance {
    #[serde(rename = "0.01%")]
    Hundredth,
    #[default]
    #[serde(rename = "0.1%")]
    Tenth,
    #[serde(rename = "1%")]
    One,
    #[serde(rename = "10%")]
    Ten,
}

impl Tolerance {
    const fn fraction(self) -> f64 {
        match self {
            Self::Hundredth => 0.0001,
            Self::Tenth => 0.001,
            Self::One => 0.01,
            Self::Ten => 0.1,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Window {
    prior: [f64; 3],
    count: u8,
}

impl Window {
    pub(super) const fn reset(&mut self) {
        self.count = 0;
    }

    fn accepts(&mut self, value: f64, tolerance: Tolerance) -> bool {
        let stable = self.count == 3 && {
            let min = self.prior.iter().copied().fold(value, f64::min);
            let max = self.prior.iter().copied().fold(value, f64::max);
            // Negative inputs use the magnitude of the newest reading.
            // At zero only four zeros pass. Allow final-bit roundoff at equality.
            max - min <= value.abs() * 2.0f64.mul_add(f64::EPSILON, tolerance.fraction())
        };
        self.prior.rotate_left(1);
        self.prior[2] = value;
        self.count = (self.count + 1).min(3);
        stable
    }
}

impl Meter {
    pub(super) fn check_stability(&mut self) {
        if let Some(tolerance) = self.settings.reading_hold {
            if let Reading::Value { value, .. } = self.latest {
                if self.held.is_none() && self.window.accepts(value, tolerance) {
                    self.set_hold(true);
                }
            } else {
                self.window.reset();
            }
        }
    }
}
