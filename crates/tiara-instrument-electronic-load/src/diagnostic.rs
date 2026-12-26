//! DL3021 application modes.
//!
//! The load checks the starting voltage before calling these routines.
//! Only settled terminal samples advance a test.
//! See the [DL3000 user guide](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/dc-load/DL3000_UserGuide_EN.pdf#page=76),
//! sections 2-46 through 2-65 and 2-70 through 2-73.

use crate::{Mode, Operating, Range, Reading};
use serde::{Deserialize, Serialize};
use tiara_simulation::instrument::dc_time::{LAST_TICK, picoseconds};

mod protection;
pub use protection::Protection;
mod factory;
pub use factory::Factory;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Test {
    Ocp(Protection),
    Opp(Protection),
    Factory(Factory),
    Battery {
        amperes: f64,
        stop_volts: Option<f64>,
        stop_seconds: Option<f64>,
        stop_mah: Option<f64>,
    },
    Charger {
        amperes: f64,
        volts: f64,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    #[default]
    Idle,
    Waiting,
    Delay,
    Running,
    Cc,
    Cv,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    Pass,
    Below,
    Above,
    Timeout,
    Voltage,
    Time,
    Capacity,
    Interrupted,
    Protection,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Continue,
    Retry,
    Disable,
}

/// A stopped test keeps its last readings until rearmed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestState {
    pub phase: Phase,
    pub reason: Option<Reason>,
    /// Exact active time excluding pauses. Keep seconds for existing meters.
    #[serde(serialize_with = "tiara_simulation::instrument::dc_time::serialize")]
    pub elapsed_ps: u64,
    pub elapsed_seconds: f64,
    pub mah: f64,
    /// Programmed demand in A or W, or in V during the CV stage.
    pub target: Option<f64>,
    /// Factory feedback, or current or power at the protection threshold.
    pub measured: Option<f64>,
    #[serde(skip)]
    clock: Clock,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Clock {
    last_ps: Option<u64>,
    amperes: f64,
    correction: f64,
}

// Only convert elapsed intervals and step counts for analog calculations.
// Scheduling, ordering and JSON timestamps stay on the integer DC clock.
#[allow(clippy::cast_precision_loss)]
const fn count(value: u64) -> f64 {
    value as f64
}

fn valid_time(seconds: f64) -> bool {
    seconds >= 1e-6 && picoseconds(seconds).is_ok()
}

// Allow only roundoff at an inclusive boundary, including the final
// multiplication of solved terminal voltage and current for an OPP test.
fn reaches(actual: f64, bound: f64) -> bool {
    actual >= bound || bound - actual <= bound.abs() * (64. * f64::EPSILON)
}

fn classify(measured: f64, minimum: f64, maximum: f64) -> Reason {
    if !reaches(measured, minimum) {
        Reason::Below
    } else if !reaches(maximum, measured) {
        Reason::Above
    } else {
        Reason::Pass
    }
}

impl TestState {
    pub(super) const fn new() -> Self {
        Self {
            phase: Phase::Idle,
            reason: None,
            elapsed_ps: 0,
            elapsed_seconds: 0.,
            mah: 0.,
            target: None,
            measured: None,
            clock: Clock {
                last_ps: None,
                amperes: 0.,
                correction: 0.,
            },
        }
    }

    pub(super) const fn interrupt(&mut self, protection: bool) {
        if !matches!(self.phase, Phase::Stopped) {
            self.phase = Phase::Stopped;
            self.measured = None;
            self.reason = Some(if protection {
                Reason::Protection
            } else {
                Reason::Interrupted
            });
        }
    }

    pub(super) fn pause(&mut self, at_ps: u64) {
        if self.reason.is_none() {
            self.advance(at_ps);
            self.clock.last_ps = None;
            self.clock.amperes = 0.;
            self.phase = Phase::Waiting;
        }
    }

    const fn stop(&mut self, reason: Reason) -> Action {
        self.reason = Some(reason);
        self.phase = Phase::Stopped;
        Action::Disable
    }

    fn elapsed(&self, at_ps: u64) -> u64 {
        self.elapsed_ps + at_ps.saturating_sub(self.clock.last_ps.unwrap_or(at_ps))
    }

    fn advance(&mut self, at_ps: u64) {
        let elapsed = self.elapsed(at_ps);
        let dt = elapsed - self.elapsed_ps;
        if dt > 0 && self.clock.amperes > 0. {
            // The previous solved current held throughout this interval.
            // Compensate for rounding over long runs with many meter ticks.
            let delta = count(dt) * self.clock.amperes / 3.6e12 - self.clock.correction;
            let sum = self.mah + delta;
            self.clock.correction = (sum - self.mah) - delta;
            self.mah = sum;
        }
        self.elapsed_ps = elapsed;
        self.clock.last_ps = Some(at_ps);
        self.elapsed_seconds = count(elapsed) / 1e12;
    }

    fn battery_next(&self, seconds: Option<f64>, capacity: Option<f64>) -> Option<u64> {
        let time = seconds.and_then(|s| picoseconds(s).ok());
        let charge = capacity.and_then(|limit| {
            if self.clock.amperes <= 0. {
                return None;
            }
            let remaining = (limit - self.mah) * 3.6 / self.clock.amperes;
            let dt = picoseconds(remaining).ok()?.max(1);
            // Schedule the first whole tick that can reach the cutoff.
            let projected = count(dt).mul_add(self.clock.amperes / 3.6e12, self.mah);
            Some(self.elapsed_ps + dt + u64::from(!reaches(projected, limit)))
        });
        time.into_iter().chain(charge).min()
    }
}

impl Test {
    pub(super) fn validate(self, range: Range) -> Result<(), String> {
        match self {
            Self::Ocp(p) => p.validate(Mode::Cc, range),
            Self::Opp(p) => p.validate(Mode::Cp, range),
            Self::Factory(factory) => factory.validate(range),
            Self::Battery {
                amperes,
                stop_volts,
                stop_seconds,
                stop_mah,
            } => {
                if amperes <= 0.
                    || stop_volts.is_some_and(|v| !(0.0..=150.).contains(&v))
                    || stop_seconds.is_some_and(|s| !valid_time(s))
                    || stop_mah.is_some_and(|c| !(c > 0. && c <= 100_000.))
                {
                    return Err("Invalid battery current or discharge cutoff".into());
                }
                range.validate(Mode::Cc, amperes)
            }
            Self::Charger { amperes, volts } => {
                if amperes <= 0. || !(volts > 0. && volts <= 150.) {
                    return Err("Use positive CC and CV setpoints within the load ratings".into());
                }
                range.validate(Mode::Cc, amperes)
            }
        }
    }

    pub(super) fn point(self, state: &TestState, at_ps: u64, range: Range) -> Option<Operating> {
        let elapsed = state.elapsed(at_ps);
        match self {
            Self::Ocp(p) => p.point(Mode::Cc, range, elapsed),
            Self::Opp(p) => p.point(Mode::Cp, range, elapsed),
            Self::Factory(factory) => Some(Operating {
                mode: factory.mode,
                value: factory.value,
            }),
            Self::Charger { volts, .. } if state.phase == Phase::Cv => Some(Operating {
                mode: Mode::Cv,
                value: volts,
            }),
            Self::Charger { amperes, .. } | Self::Battery { amperes, .. } => Some(Operating {
                mode: Mode::Cc,
                value: amperes,
            }),
        }
    }

    pub(super) fn next_event(self, state: &TestState, after_ps: u64) -> Option<u64> {
        if state.reason.is_some() || after_ps >= LAST_TICK {
            return None;
        }
        let last = state.clock.last_ps?;
        let elapsed = state.elapsed_ps;
        let next = match self {
            Self::Ocp(p) | Self::Opp(p) => p.next(state.elapsed(after_ps)),
            Self::Battery {
                stop_seconds,
                stop_mah,
                ..
            } => state.battery_next(stop_seconds, stop_mah)?,
            Self::Charger { .. } | Self::Factory(_) => return None,
        };
        let tick = (last + next.saturating_sub(elapsed)).min(LAST_TICK);
        (tick > after_ps).then_some(tick)
    }

    pub(super) fn settle(
        self,
        state: &mut TestState,
        at_ps: u64,
        reading: Reading,
        range: Range,
    ) -> Action {
        if state.phase == Phase::Stopped {
            return Action::Disable;
        }
        if state.clock.last_ps == Some(at_ps) {
            return Action::Continue;
        }
        state.advance(at_ps);
        state.target = self.point(state, at_ps, range).map(|p| p.value);
        match self {
            Self::Ocp(p) => p.sample(state, at_ps, reading.volts, reading.amperes),
            Self::Opp(p) => p.sample(state, at_ps, reading.volts, reading.watts),
            Self::Factory(factory) => factory.sample(state, reading),
            Self::Battery {
                stop_volts,
                stop_seconds,
                stop_mah,
                ..
            } => {
                state.phase = Phase::Running;
                state.clock.amperes = reading.amperes.max(0.);
                if stop_volts.is_some_and(|v| reaches(v, reading.volts)) {
                    return state.stop(Reason::Voltage);
                }
                if stop_seconds
                    .and_then(|s| picoseconds(s).ok())
                    .is_some_and(|t| state.elapsed_ps >= t)
                {
                    return state.stop(Reason::Time);
                }
                if stop_mah.is_some_and(|m| reaches(state.mah, m)) {
                    return state.stop(Reason::Capacity);
                }
                Action::Continue
            }
            Self::Charger { volts, .. } => {
                if state.phase != Phase::Cv {
                    if reaches(reading.volts, volts) {
                        state.phase = Phase::Cv;
                        state.target = Some(volts);
                        return Action::Retry;
                    }
                    state.phase = Phase::Cc;
                }
                Action::Continue
            }
        }
    }
}

#[cfg(test)]
mod tests;
