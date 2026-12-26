//! DL3021 transient and list programs (DL3000 User Guide, pp. 2-19–2-45).
//!
//! The armed input already sinks level B or step 1. A trigger takes effect
//! at the next circuit sample, never at the wall-clock time of the request.
use super::{Mode, Operating, Settings};
use serde::{Deserialize, Serialize};
use tiara_simulation::instrument::dc_time::{LAST_TICK, picoseconds};

mod dynamic;
mod list;
pub use list::{End, List, Step};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    #[default]
    Continuous,
    Pulsed,
    Toggled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Trigger {
    #[default]
    Manual,
    Bus,
    Digital,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Program {
    pub kind: Kind,
    /// Absent in older settings, which use one rate in both directions.
    pub fall_amperes_per_second: Option<f64>,
    pub trigger: Trigger,
    pub list: Option<List>,
}

const SLEW: std::ops::RangeInclusive<f64> = 1e3..=2.5e6;

pub(super) fn validate(settings: &Settings) -> Result<(), String> {
    let program = &settings.program;
    if program
        .fall_amperes_per_second
        .is_some_and(|f| !SLEW.contains(&f))
    {
        return Err("Falling slew must be between 1000 and 2500000 A/s.".into());
    }
    if let Some(list) = &program.list {
        if settings.dynamic {
            return Err("Choose either a dynamic input or a list.".into());
        }
        list.validate(settings)?;
    } else if settings.dynamic {
        dynamic::validate(settings)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Idle,
    Armed,
    Running,
    Holding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    A,
    B,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ProgramState {
    pub state: State,
    /// One-based step and cycle, matching the list editor.
    pub step: Option<usize>,
    pub cycle: Option<u64>,
    pub level: Option<Level>,
    /// Effective setpoint including slew, before compliance or protection.
    pub value: Option<f64>,
}

const IDLE: ProgramState = ProgramState {
    state: State::Idle,
    step: None,
    cycle: None,
    level: None,
    value: None,
};

#[derive(Debug, Clone, Copy)]
pub(super) struct Runtime {
    panel: ProgramState,
    origin: Option<u64>,
    next: Option<u64>,
    pending: bool,
}

impl Default for Runtime {
    fn default() -> Self {
        Self::OFF
    }
}

impl Runtime {
    const OFF: Self = Self {
        panel: IDLE,
        origin: None,
        next: None,
        pending: false,
    };

    pub(super) const fn reset(&mut self) {
        *self = Self::OFF;
    }

    pub(super) fn arm(&mut self, settings: &Settings) {
        self.reset();
        if let Some(list) = &settings.program.list {
            self.panel = ProgramState {
                state: State::Armed,
                step: Some(1),
                value: Some(list.steps[0].value),
                ..IDLE
            };
        } else if settings.dynamic {
            self.pending = settings.program.kind == Kind::Continuous;
            self.panel = ProgramState {
                state: if self.pending {
                    State::Running
                } else {
                    State::Armed
                },
                level: Some(Level::B),
                value: Some(settings.amperes),
                ..IDLE
            };
        }
    }

    pub(super) const fn state(&self) -> ProgramState {
        self.panel
    }

    pub(super) fn trigger(&mut self, settings: &Settings, source: Trigger) -> Result<(), String> {
        if settings.program.trigger != source {
            return Err("The trigger does not match the selected load source.".into());
        }
        if !matches!(self.panel.state, State::Armed | State::Holding) {
            return Err("Arm a pulsed, toggled or list input before triggering.".into());
        }
        self.panel.state = State::Running;
        self.pending = true;
        Ok(())
    }

    pub(super) fn next_event(&self, settings: &Settings, start: u64) -> Option<u64> {
        if self.pending {
            return Some(start);
        }
        let next = self.next?;
        if next >= start {
            return Some(next);
        }
        // A caller asking beyond the current edge must not receive a stale
        // tick. Project a copy so looking ahead never consumes a trigger.
        let mut future = *self;
        future.point(settings, start - 1).ok()?;
        future.next
    }

    pub(super) fn point(
        &mut self,
        settings: &Settings,
        tick: u64,
    ) -> Result<Option<Operating>, String> {
        let mode = settings.mode;
        if self.pending {
            self.origin = Some(tick);
            self.pending = false;
            if settings.dynamic && settings.program.kind == Kind::Toggled {
                self.panel.level = match self.panel.level {
                    Some(Level::A) => Some(Level::B),
                    _ => Some(Level::A),
                };
            }
        }
        if let Some(origin) = self.origin {
            let elapsed = tick
                .checked_sub(origin)
                .ok_or("Stale load program timestamp")?;
            self.next = None;
            if let Some(list) = &settings.program.list {
                if !self.list_point(list, tick, elapsed)? {
                    self.reset();
                    return Ok(None);
                }
            } else {
                self.dynamic_point(settings, tick, elapsed)?;
            }
        }
        let value = self.panel.value.unwrap_or_else(|| settings.value());
        Ok(Some(Operating { mode, value }))
    }

    fn schedule(&mut self, tick: u64, remaining: u64) -> Result<(), String> {
        if remaining > LAST_TICK.saturating_sub(tick) {
            return Err("Electronic load program exceeds the simulation clock.".into());
        }
        self.next = Some(tick + remaining);
        Ok(())
    }
}

/// Interpolate on the quantized simulation clock. A transition that lands
/// exactly on a step boundary must reach its target without a rounding tail.
fn ramp(from: f64, to: f64, elapsed: u64, duration: u64) -> f64 {
    if elapsed >= duration {
        return to;
    }
    #[allow(clippy::cast_precision_loss)]
    let fraction = elapsed as f64 / duration as f64;
    (to - from).mul_add(fraction, from)
}

#[cfg(test)]
mod tests;
