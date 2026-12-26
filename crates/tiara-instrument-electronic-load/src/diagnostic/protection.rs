use super::{
    Action, LAST_TICK, Mode, Operating, Phase, Range, Reason, TestState, count, picoseconds,
    reaches, valid_time,
};
use serde::{Deserialize, Serialize};

/// A stepped source protection test. Levels use amperes for OCP and watts
/// for OPP. The acceptance interval does not limit the applied steps.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Protection {
    pub delay_seconds: f64,
    pub start: f64,
    pub step: f64,
    pub step_seconds: f64,
    pub trip_volts: f64,
    pub minimum: f64,
    pub maximum: f64,
    pub timeout_seconds: f64,
}

impl Protection {
    pub(super) fn validate(self, mode: Mode, range: Range) -> Result<(), String> {
        for level in [self.start, self.step, self.minimum, self.maximum] {
            range.validate(mode, level)?;
        }
        if self.step <= 0. || self.minimum > self.maximum {
            return Err("Use a positive step and an ordered protection window".into());
        }
        if !(0.0..=150.).contains(&self.trip_volts)
            || picoseconds(self.delay_seconds).is_err()
            || !valid_time(self.step_seconds)
            || !valid_time(self.timeout_seconds)
        {
            return Err(
                "Use 0–150 V, delay 0–1000000 s and step and timeout 1 µs–1000000 s".into(),
            );
        }
        Ok(())
    }

    fn delay(self) -> u64 {
        picoseconds(self.delay_seconds).unwrap_or_default()
    }

    fn interval(self) -> u64 {
        picoseconds(self.step_seconds).unwrap_or_default().max(1)
    }

    fn timeout(self) -> u64 {
        picoseconds(self.timeout_seconds).unwrap_or_default().max(1)
    }

    pub(super) fn point(self, mode: Mode, range: Range, elapsed: u64) -> Option<Operating> {
        let active = elapsed.checked_sub(self.delay())?;
        // Never apply an extra step on the timeout boundary.
        let steps = active.min(self.timeout() - 1) / self.interval();
        let limit = match (mode, range) {
            (Mode::Cp, _) => 200.,
            (_, Range::Low) => 4.,
            _ => 40.,
        };
        let value = count(steps).mul_add(self.step, self.start).min(limit);
        Some(Operating { mode, value })
    }

    pub(super) fn next(self, elapsed: u64) -> u64 {
        let delay = self.delay();
        if elapsed < delay {
            return delay;
        }
        let interval = self.interval();
        let boundary = ((elapsed - delay) / interval + 1) * interval;
        delay + boundary.min(self.timeout())
    }

    pub(super) fn sample(
        self,
        state: &mut TestState,
        at_ps: u64,
        volts: f64,
        measured: f64,
    ) -> Action {
        let elapsed = state.elapsed_ps;
        if elapsed >= self.delay() + self.timeout() {
            return state.stop(Reason::Timeout);
        }
        if elapsed < self.delay() {
            state.phase = Phase::Delay;
        } else {
            state.phase = Phase::Running;
            if reaches(self.trip_volts, volts) {
                // In foldback, the terminal reading can differ considerably
                // from the requested level. Report both, judge the reading.
                state.measured = Some(measured);
                return state.stop(super::classify(measured, self.minimum, self.maximum));
            }
        }
        if at_ps == LAST_TICK {
            return state.stop(Reason::Timeout);
        }
        Action::Continue
    }
}
