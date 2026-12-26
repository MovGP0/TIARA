//! Per-channel DP832 output monitors.
//!
//! The [DP800 monitor](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/dc-powers/DP800_UserGuide_EN.pdf#page=72)
//! can warn, beep and disconnect independently of the supply's protection.

use super::{Reading, Settings, State, Supply};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Comparison {
    Off,
    Above,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Condition {
    pub comparison: Comparison,
    pub value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Join {
    And,
    Or,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Response {
    pub output_off: bool,
    pub warning: bool,
    pub beeper: bool,
}

/// Each active comparison owns the connector to the next active comparison.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Monitor {
    pub enabled: bool,
    pub voltage: Condition,
    pub current: Condition,
    pub power: Condition,
    pub after_voltage: Join,
    pub after_current: Join,
    pub response: Response,
}

impl Monitor {
    pub(super) fn validate(&self, rating: f64) -> Result<(), String> {
        if !(0.0..=rating).contains(&self.voltage.value)
            || !(0.0..=3.0).contains(&self.current.value)
            || !(0.0..=3. * rating).contains(&self.power.value)
        {
            return Err(format!(
                "Monitor limits must fit 0–{rating} V, 0–3 A and 0–{} W.",
                rating * 3.
            ));
        }
        if self.enabled {
            if [self.voltage, self.current, self.power]
                .iter()
                .all(|c| c.comparison == Comparison::Off)
            {
                return Err("Choose a monitor comparison before switching it on.".into());
            }
            if !(self.response.output_off || self.response.warning || self.response.beeper) {
                return Err("Choose at least one monitor response.".into());
            }
        }
        Ok(())
    }

    // AND binds more tightly than OR. The panel groups the expression
    // explicitly so a mixed rule has an unambiguous meaning.
    fn matches(&self, sample: Reading) -> bool {
        let mut group = true;
        let mut any = false;
        let mut previous = Join::And;
        for (condition, measured, join) in [
            (self.voltage, sample.volts, self.after_voltage),
            (self.current, sample.amperes, self.after_current),
            (self.power, sample.watts, Join::And),
        ] {
            let comparison = match condition.comparison {
                Comparison::Off => continue,
                Comparison::Above => measured > condition.value,
                Comparison::Below => measured < condition.value,
            };
            if previous == Join::Or {
                if group {
                    return true;
                }
                group = true;
            }
            any = true;
            group &= comparison;
            previous = join;
        }
        any && group
    }
}

/// A shutdown retains the triggering sample across the required re-solve.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub reading: Option<Reading>,
    pub output_off: bool,
    pub warning: bool,
    pub beeper: bool,
}

impl Status {
    pub const IDLE: Self = Self {
        reading: None,
        output_off: false,
        warning: false,
        beeper: false,
    };

    fn evaluate(self, monitor: Option<&Monitor>, sample: Reading) -> Self {
        let Some(monitor) = monitor.filter(|m| m.enabled) else {
            return Self::IDLE;
        };
        match sample.state {
            State::Off if self.output_off => return self,
            State::Off | State::Waiting | State::Open => return Self::IDLE,
            State::Cv | State::Cc | State::Tripped => {}
        }
        if !monitor.matches(sample) {
            return Self::IDLE;
        }
        Self {
            reading: Some(sample),
            // OVP or OCP already switched off the channel. A matching
            // warning or sound still accompanies the original trip.
            output_off: monitor.response.output_off && sample.trip.is_none(),
            warning: monitor.response.warning,
            beeper: monitor.response.beeper,
        }
    }
}

impl Supply {
    #[must_use]
    pub const fn monitors(&self) -> [Status; 3] {
        self.monitors
    }

    pub(super) fn configure_monitors(&mut self, settings: &Settings) {
        for (index, status) in self.monitors.iter_mut().enumerate() {
            if self.settings.monitors[index] != settings.monitors[index] {
                *status = Status::IDLE;
            }
        }
    }

    /// Check every channel at the same settled operating point.
    /// Returns true if an output was disconnected and the circuit needs
    /// another solve at the same simulation time.
    #[must_use]
    pub fn commit_monitors(&mut self) -> bool {
        let next = std::array::from_fn(|i| {
            self.monitors[i].evaluate(self.settings.monitors[i].as_ref(), self.readings[i])
        });
        let mut retry = false;
        for (i, status) in next.iter().enumerate() {
            if status.output_off && self.enabled()[i] {
                self.switch(i, false);
                retry = true;
            }
        }
        self.monitors = next;
        retry
    }
}

#[cfg(test)]
mod tests;
