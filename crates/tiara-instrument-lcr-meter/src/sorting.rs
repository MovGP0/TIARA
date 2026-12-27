//! Count-based comparison per U1733C user's guide tables 2-6 and 3-4.

use super::{Meter, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    pub low: u16,
    pub high: u16,
}

impl Limits {
    pub(super) const fn validate(self) -> Result<(), &'static str> {
        if self.low > self.high || self.high > 19_999 {
            return Err("Invalid low or high count");
        }
        Ok(())
    }
}

const fn factory() -> [Limits; 16] {
    let high = [
        1000, 1200, 1500, 1800, 2200, 2700, 3300, 3900, 4700, 5600, 6800, 8200, 10_000, 12_000,
        15_000, 18_000,
    ];
    let mut result = [Limits { low: 0, high: 0 }; 16];
    let mut i = 0;
    while i < high.len() {
        result[i] = Limits {
            low: high[i] / 10 * 9,
            high: high[i],
        };
        i += 1;
    }
    result
}
pub const FACTORY: [Limits; 16] = factory();

/// Set numbers follow the front panel, 1 through 16 in each bank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "camelCase",
    deny_unknown_fields
)]
pub enum LimitSet {
    Factory(u8),
    User(u8),
}

impl Default for LimitSet {
    fn default() -> Self {
        Self::Factory(1)
    }
}

impl LimitSet {
    pub(super) fn index(self) -> Result<usize, &'static str> {
        let (Self::Factory(number) | Self::User(number)) = self;
        index(number)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Tolerance {
    One = 1,
    Five = 5,
    Ten = 10,
    Twenty = 20,
}

impl Tolerance {
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::One => Self::Five,
            Self::Five => Self::Ten,
            Self::Ten => Self::Twenty,
            Self::Twenty => Self::One,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum Comparison {
    Limits(LimitSet),
    Tolerance { reference: u16, percent: Tolerance },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    Low,
    Go,
    High,
}

fn index(number: u8) -> Result<usize, &'static str> {
    if !(1..=16).contains(&number) {
        return Err("Limit set must be 1 through 16");
    }
    Ok(usize::from(number - 1))
}

impl Meter {
    /// # Errors
    /// Refuses nonexistent set numbers.
    pub fn limits(&self, set: LimitSet) -> Result<Limits, &'static str> {
        let slot = set.index()?;
        Ok(match set {
            LimitSet::Factory(_) => FACTORY[slot],
            LimitSet::User(_) => self.limits[slot],
        })
    }

    /// # Errors
    /// Requires ordered display counts in a user slot from 1 through 16.
    pub fn set_user_limits(&mut self, number: u8, limits: Limits) -> Result<(), &'static str> {
        limits.validate()?;
        self.limits[index(number)?] = limits;
        Ok(())
    }

    #[must_use]
    pub const fn comparison(&self) -> Option<Comparison> {
        self.comparison
    }

    /// # Errors
    /// Requires a valid set and a resolved measurement range.
    pub fn start_limits(&mut self, set: LimitSet) -> Result<(), &'static str> {
        self.limits(set)?;
        self.lock_display(self.display().ok_or("No reading for limit comparison")?)?;
        self.preferred_limit = set;
        self.comparison = Some(Comparison::Limits(set));
        Ok(())
    }

    /// Capture the displayed reference once, then cycle its tolerance.
    ///
    /// # Errors
    /// Requires a nonzero reference. Capacitance needs at least 50 counts.
    pub fn press_tolerance(&mut self) -> Result<(), &'static str> {
        let (reference, percent) =
            if let Some(Comparison::Tolerance { reference, percent }) = self.comparison {
                (reference, percent.next())
            } else {
                let display = self
                    .display()
                    .ok_or("No tolerance reference")?
                    .with_reference();
                let reference = display
                    .reference_counts()
                    .filter(|n| *n != 0)
                    .ok_or("Invalid tolerance reference")?;
                self.lock_display(display)?;
                (reference, Tolerance::One)
            };
        self.comparison = Some(Comparison::Tolerance { reference, percent });
        Ok(())
    }

    pub const fn stop_comparison(&mut self) {
        self.comparison = None;
    }

    /// Compare integer display counts, including both exact limits.
    #[must_use]
    pub fn verdict(&self) -> Option<Verdict> {
        let comparison = self.comparison?;
        let display = self.display()?;
        let count = match display.counts() {
            Some(count) => count,
            None if matches!(display.primary, Value::Number(_)) => return Some(Verdict::High),
            None => return None,
        };
        Some(match comparison {
            Comparison::Limits(set) => {
                let limits = self.limits(set).ok()?;
                if count < limits.low {
                    Verdict::Low
                } else if count > limits.high {
                    Verdict::High
                } else {
                    Verdict::Go
                }
            }
            Comparison::Tolerance { reference, percent } => {
                if u32::from(count.abs_diff(reference)) * 100
                    <= u32::from(reference) * percent as u32
                {
                    Verdict::Go
                } else if count < reference {
                    Verdict::Low
                } else {
                    Verdict::High
                }
            }
        })
    }
}
