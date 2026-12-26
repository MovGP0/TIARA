//! RF scan gates and carrier phase (DSG800 User Guide, pp. 2-10–2-13).
//!
//! Projecting at a sample time is read-only. Only a control event changes
//! the epoch, so readouts and solver retries never consume a trigger.
use super::{Generator, phase, ticks};
use serde::{Deserialize, Serialize};
use tiara_simulation::instrument::picoseconds;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// Compatibility with profiles that start one scan on RF enable.
    #[default]
    Once,
    Continuous,
    Single,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    #[default]
    Auto,
    Key,
    Bus,
    External,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub mode: Mode,
    pub sweep: Source,
    pub point: Source,
    pub falling: bool,
}

impl Settings {
    pub(super) fn validate(self, discrete: bool) -> Result<(), String> {
        if !discrete && self.point != Source::Auto {
            return Err("Point triggering requires a step or list sweep.".into());
        }
        Ok(())
    }

    const fn accepts(self, source: Source, event: Event) -> bool {
        match (source, event) {
            (Source::Key, Event::Key) | (Source::Bus, Event::Bus) => true,
            (Source::External, Event::Falling) => self.falling,
            (Source::External, Event::Rising) => !self.falling,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Event {
    Single,
    Reset,
    Key,
    Bus,
    Rising,
    Falling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Idle,
    Single,
    Sweep,
    Point,
    Running,
    Complete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Status {
    pub phase: Phase,
    pub cycle: u64,
    /// Original one-based row, including on the return leg.
    pub point: Option<usize>,
}

#[derive(Debug, Clone, Copy)]
enum Gate {
    Initial,
    Armed,
    Triggered,
    /// Position in visitation order, which can differ from the row number.
    Selected(usize),
}

#[derive(Debug, Clone, Copy)]
pub(super) struct State {
    epoch: Option<u64>,
    turns: f64,
    gate: Gate,
    cycle: u64,
}

impl State {
    pub(super) const NEW: Self = Self {
        epoch: None,
        turns: 0.,
        gate: Gate::Initial,
        cycle: 1,
    };

    pub(super) const fn restart(at_ps: u64, turns: f64) -> Self {
        Self {
            epoch: Some(at_ps),
            turns: turns.fract(),
            ..Self::NEW
        }
    }
}

impl Default for State {
    fn default() -> Self {
        Self::NEW
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Carrier {
    pub(super) turns: f64,
    pub(super) frequency_hz: f64,
    pub(super) level_dbm: f64,
    pub(super) point: Option<usize>,
}

impl Carrier {
    const fn status(self, phase: Phase, cycle: u64) -> (Self, Status) {
        (
            self,
            Status {
                phase,
                cycle,
                point: self.point,
            },
        )
    }
}

impl Generator {
    /// Emit one period or point event. The same key can serve both roles,
    /// but a single press can satisfy only the first outstanding gate.
    ///
    /// # Errors
    /// Requires an enabled RF sweep, a current tick and a matching source.
    pub fn scan_event(&mut self, event: Event, at_ps: u64) -> Result<(), String> {
        if !self.enabled || !self.settings.sweep {
            return Err("Enable Sweep and RF before triggering.".into());
        }
        let (carrier, status) = self.project_scan(at_ps)?;
        let mut next = State::restart(at_ps, carrier.turns);
        let settings = self.settings.scan;
        match event {
            Event::Reset => (),
            Event::Single => {
                self.settings.scan.mode = Mode::Single;
                next.gate = Gate::Armed;
            }
            _ if status.phase == Phase::Sweep && settings.accepts(settings.sweep, event) => {
                next.gate = Gate::Triggered;
                next.cycle = status.cycle + 1;
            }
            _ if status.phase == Phase::Point && settings.accepts(settings.point, event) => {
                let index = match self.scan.gate {
                    Gate::Selected(i) => i + 1,
                    _ => 0,
                };
                let wrap = index == self.steps.len();
                next.cycle = self.scan.cycle + u64::from(wrap);
                next.gate = Gate::Selected(if wrap { 0 } else { index });
            }
            _ => return Err("The RF scan is not waiting for that trigger.".into()),
        }
        self.scan = next;
        self.changed = at_ps;
        Ok(())
    }

    /// # Errors
    /// Rejects stale or invalid simulation timestamps.
    pub fn scan_status(&self, at_ps: u64) -> Result<Status, String> {
        let (_, mut status) = self.project_scan(at_ps)?;
        if !self.enabled || !self.settings.sweep {
            status = Status {
                phase: Phase::Idle,
                cycle: 0,
                point: None,
            };
        }
        Ok(status)
    }

    pub(super) fn carrier(&self, at_ps: u64) -> Result<Carrier, String> {
        Ok(self.project_scan(at_ps)?.0)
    }

    fn project_scan(&self, at_ps: u64) -> Result<(Carrier, Status), String> {
        let elapsed = self.elapsed_ps(at_ps)?;
        if !self.settings.sweep {
            return Ok(self.timed(elapsed).status(Phase::Idle, 0));
        }
        let config = self.settings.scan;
        let dt = at_ps - self.scan.epoch.unwrap_or(self.origin);
        let gate = self.scan.gate;
        if let Gate::Selected(index) = gate {
            let segment = &self.steps[index];
            let carrier = Carrier {
                frequency_hz: segment.point.frequency_hz,
                level_dbm: segment.point.level_dbm,
                turns: self.scan.turns + phase(segment.point.frequency_hz, ticks(dt)),
                point: Some(segment.index),
            };
            let state = if index + 1 < self.steps.len() {
                Phase::Point
            } else if config.mode != Mode::Continuous {
                Phase::Complete
            } else if config.sweep == Source::Auto {
                Phase::Point
            } else {
                Phase::Sweep
            };
            return Ok(carrier.status(state, self.scan.cycle));
        }
        let waiting = if matches!(gate, Gate::Initial) && config.mode == Mode::Single {
            Some(Phase::Single)
        } else if !matches!(gate, Gate::Triggered) && config.sweep != Source::Auto {
            Some(Phase::Sweep)
        } else if config.point != Source::Auto {
            Some(Phase::Point)
        } else {
            None
        };
        if let Some(state) = waiting {
            // Hold the starting carrier while armed. On a subsequent pass,
            // its sweep event alone must not replace the previous row.
            let mut held = if state == Phase::Point && self.scan.cycle > 1 {
                self.timed(self.steps.last().map_or(0, |step| step.at))
            } else {
                self.timed(0)
            };
            held.turns = self.scan.turns + phase(held.frequency_hz, ticks(dt));
            held.point = None;
            let cycle = if state == Phase::Point {
                self.scan.cycle
            } else {
                0
            };
            return Ok(held.status(state, cycle));
        }
        self.timed_scan(dt)
    }

    fn timed_scan(&self, elapsed: u64) -> Result<(Carrier, Status), String> {
        let settings = self.settings.scan;
        let period = match self.steps.last() {
            Some(last) => last.end,
            None => picoseconds(self.settings.sweep_seconds)?,
        };
        let repeat = settings.mode == Mode::Continuous && settings.sweep == Source::Auto;
        let cycles = if repeat { elapsed / period } else { 0 };
        let local = elapsed - cycles * period;
        let mut carrier = self.timed(local);
        let carry = if cycles == 0 {
            0.
        } else if self.steps.is_empty() {
            // The mean of a linear ramp integrates over the whole repeated
            // interval. Keep the two endpoint products separate for GHz RF.
            let half = ticks(elapsed - local) / 2.;
            phase(self.settings.frequency_hz, half) + phase(self.settings.stop_hz, half)
        } else {
            let turn = self.timed(period).turns;
            let whole = turn * ticks(cycles);
            whole.fract() + turn.mul_add(ticks(cycles), -whole)
        };
        carrier.turns += self.scan.turns + carry;
        let state = if local < period {
            Phase::Running
        } else if settings.mode == Mode::Continuous {
            Phase::Sweep
        } else {
            Phase::Complete
        };
        Ok(carrier.status(state, self.scan.cycle + cycles))
    }

    fn timed(&self, elapsed: u64) -> Carrier {
        if self.steps.is_empty() {
            return Carrier {
                turns: self.settings.carrier_phase(ticks(elapsed)),
                frequency_hz: self.settings.frequency(ticks(elapsed) / 1e12),
                level_dbm: self.settings.level_dbm,
                point: None,
            };
        }
        let count = self.steps.partition_point(|s| s.at <= elapsed);
        let step = &self.steps[count - 1];
        Carrier {
            turns: step.turns + phase(step.point.frequency_hz, ticks(elapsed - step.at)),
            frequency_hz: step.point.frequency_hz,
            level_dbm: step.point.level_dbm,
            point: Some(step.index),
        }
    }
}

#[cfg(test)]
mod tests;
