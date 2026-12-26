//! A trigger admits a complete conversion, never a partial AC window or a
//! poll of the front panel. The simulation owns the time base in picoseconds.
use super::{Frame, Meter, Mode, Reading};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Speed {
    Slow,
    Middle,
    Fast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Trigger {
    pub speed: Speed,
    pub interval_ms: u16,
    /// None selects automatic triggering. Single bursts wait for an explicit arm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u16>,
}

impl Default for Trigger {
    fn default() -> Self {
        Self {
            speed: Speed::Slow,
            interval_ms: 400,
            count: None,
        }
    }
}

impl Trigger {
    pub(super) const fn validate(self) -> Result<(), &'static str> {
        let minimum = match self.speed {
            Speed::Fast => 8,
            Speed::Middle => 50,
            Speed::Slow => 400,
        };
        if self.interval_ms < minimum || self.interval_ms > 2000 {
            return Err(
                "Invalid trigger interval. Fast starts at 8 ms, Middle at 50 ms and Slow at 400 ms. Maximum 2000 ms.",
            );
        }
        if matches!(self.count, Some(0 | 2001..)) {
            return Err("Single trigger requires 1–2000 readings");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub armed: bool,
    pub completed: u32,
    #[serde(serialize_with = "tiara_simulation::instrument::dc_time::serialize")]
    pub next_ps: u64,
    #[serde(serialize_with = "tiara_simulation::instrument::dc_time::serialize_optional")]
    pub last_reading_ps: Option<u64>,
    pub secondary: bool,
}

impl Meter {
    #[must_use]
    pub const fn schedule(&self) -> Schedule {
        self.schedule
    }

    /// # Errors
    /// Single trigger requires a connected meter in single mode with Hold off.
    pub fn trigger(&mut self, arm: bool) -> Result<(), String> {
        if self.settings.trigger.unwrap_or_default().count.is_none() {
            return Err("Select Single before arming a burst".into());
        }
        if arm {
            if self.is_held() || self.disconnected() {
                return Err("Connect the leads and release Hold before triggering".into());
            }
            self.clear_display();
            self.schedule.armed = true;
        } else {
            self.schedule.armed = false;
        }
        Ok(())
    }

    /// An idle or completed burst never advances the shared circuit clock.
    #[must_use]
    pub fn next_trigger(&self) -> Option<u64> {
        (self.schedule.armed && !self.is_held() && !self.disconnected())
            .then_some(self.schedule.next_ps)
    }

    pub(super) fn schedule_next(&mut self, start: u64, end: u64) {
        let trigger = self.settings.trigger.unwrap_or_default();
        let state = &mut self.schedule;
        state.completed = state.completed.saturating_add(1);
        state.last_reading_ps = Some(end);
        state.next_ps = (start + u64::from(trigger.interval_ms) * 1_000_000_000).max(end + 1);
        if state.next_ps > tiara_simulation::instrument::dc_time::LAST_TICK {
            state.next_ps = tiara_simulation::instrument::dc_time::LAST_TICK;
            state.armed = false;
        }
        if trigger
            .count
            .is_some_and(|count| state.completed >= u32::from(count))
        {
            state.armed = false;
        }
    }

    /// Accept at most one conversion per complete, uniformly sampled window.
    /// A counter that still needs a second edge keeps collecting immediately.
    ///
    /// # Errors
    /// Propagates incompatible channels, invalid clocks and invalid readings.
    pub fn observe(&mut self, frames: &[Frame]) -> Result<(), String> {
        let Some(next) = self.next_trigger() else {
            return Ok(());
        };
        let Some(first) = frames.first() else {
            return Ok(());
        };
        let mode = self.active_mode();
        if first.at_ps() < next || (mode.is_ac() && frames.len() < 2) {
            return Ok(());
        }
        let secondary = self.alternate;
        self.update(frames)?;
        let result = if secondary {
            self.secondary
        } else {
            self.latest
        };
        if !matches!(mode, Mode::Frequency | Mode::Period)
            || matches!(result, Reading::Value { .. })
        {
            self.schedule.secondary = secondary;
            self.schedule_next(first.at_ps(), self.last_ps.unwrap_or_else(|| first.at_ps()));
        } else {
            self.schedule.next_ps = self.last_ps.unwrap_or_else(|| first.at_ps()) + 1;
        }
        Ok(())
    }
}
