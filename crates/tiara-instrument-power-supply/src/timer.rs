//! Simulation-time sequences. The drive and feedback passes project the
//! same boundary. Only an accepted feedback sample advances the cursor.
use super::{Channel, Reading, State, Supply};
use serde::{Deserialize, Serialize};
use tiara_simulation::instrument::dc_time::{LAST_TICK, picoseconds};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Group {
    pub volts: f64,
    pub current_limit: f64,
    pub seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum End {
    Off,
    Last,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Program {
    pub groups: Vec<Group>,
    /// None means continuous cycling.
    pub cycles: Option<u32>,
    pub end: End,
}

impl Program {
    pub(super) fn validate(&self, rating: f64) -> Result<(), String> {
        if !(1..=2048).contains(&self.groups.len())
            || self.cycles.is_some_and(|n| !(1..=99_999).contains(&n))
        {
            return Err("Use 1–2048 timer groups and 1–99999 cycles or continuous.".into());
        }
        for (i, group) in self.groups.iter().enumerate() {
            if !(0.0..=rating).contains(&group.volts)
                || !(0.0..=3.0).contains(&group.current_limit)
                || !matches!(picoseconds(group.seconds), Ok(1..))
            {
                return Err(format!(
                    "Timer group {i} needs rated voltage, current and a positive simulation duration."
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stop {
    Finished,
    Interrupted,
    Protection,
    Condition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cursor {
    pub enabled: bool,
    pub group: Option<usize>,
    pub cycle: u64,
    #[serde(serialize_with = "tiara_simulation::instrument::dc_time::serialize_optional")]
    pub next_ps: Option<u64>,
    pub stop: Option<Stop>,
}

impl Cursor {
    pub(super) const OFF: Self = Self {
        enabled: false,
        group: None,
        cycle: 0,
        next_ps: None,
        stop: None,
    };

    pub(super) const fn finish(&mut self, reason: Stop) {
        self.enabled = false;
        self.next_ps = None;
        self.stop = Some(reason);
    }

    /// Visit at most one edge. Both timer and delayer durations are
    /// measured from the first accepted sample of the current group.
    pub(super) fn advance(
        &mut self,
        count: usize,
        cycles: Option<u32>,
        tick: u64,
        seconds: impl FnOnce(usize) -> f64,
    ) -> Result<bool, String> {
        if let Some(next) = self.next_ps {
            if tick < next {
                return Ok(false);
            }
            if tick > next {
                return Err("A supply sequence boundary was skipped.".into());
            }
        }
        let mut group = self.group.map_or(0, |i| i + 1);
        if group == count {
            if cycles.is_some_and(|n| self.cycle == u64::from(n)) {
                self.finish(Stop::Finished);
                return Ok(true);
            }
            group = 0;
        }
        if group == 0 {
            self.cycle += 1;
        }
        self.group = Some(group);
        let duration = picoseconds(seconds(group))?;
        let next = tick + duration;
        if next > LAST_TICK {
            return Err("Supply sequence exceeds the simulation clock.".into());
        }
        self.next_ps = Some(next);
        Ok(false)
    }
}

pub struct Projection {
    pub channels: [Channel; 3],
    pub readings: [Reading; 3],
    pub timers: [Cursor; 3],
    pub delayers: [Cursor; 3],
}

impl Supply {
    #[must_use]
    pub const fn timers(&self) -> [Cursor; 3] {
        self.timers
    }

    /// # Errors
    /// Require a program, one timer per tracked pair and an untripped leader.
    /// The first group starts when a feedback sample sees both enables.
    pub fn set_timer(&mut self, i: usize, enabled: bool) -> Result<(), String> {
        let reading = self.readings.get(i).ok_or("Unknown supply channel")?;
        if !enabled {
            self.interrupt_timer(i);
        } else if !self.timers[i].enabled {
            if self.delayers.iter().any(|d| d.enabled) {
                return Err("Stop all delayers before enabling a timer.".into());
            }
            if reading.trip.is_some() {
                return Err("Reset the supply protection first".into());
            }
            if self.settings.programs[i].is_none() {
                return Err("Apply a timer program first.".into());
            }
            let tracking = self.settings.tracking;
            if tracking.follower(i)
                || tracking
                    .peer(i)
                    .is_some_and(|other| self.timers[other].enabled)
            {
                return Err("Run one timer on a tracking leader.".into());
            }
            self.timers[i] = Cursor {
                enabled: true,
                ..Cursor::OFF
            };
        }
        Ok(())
    }

    pub(super) fn interrupt(&mut self, i: usize) {
        self.interrupt_timer(i);
        self.interrupt_delayer(i);
    }

    fn interrupt_timer(&mut self, i: usize) {
        if self.timers[i].enabled {
            self.hold(i, &self.applied());
            self.timers[i].finish(Stop::Interrupted);
        }
    }

    pub(super) const fn hold(&mut self, i: usize, applied: &[Channel; 3]) {
        self.settings.channels[i] = applied[i];
        if let Some(peer) = self.settings.tracking.peer(i) {
            self.settings.channels[peer].volts = applied[i].volts;
        }
    }

    /// Next scheduled transition on this device. A pending start needs an
    /// initial operating point before any timed interval can elapse.
    #[must_use]
    pub fn next_event(&self, initial: u64) -> Option<u64> {
        self.timers
            .iter()
            .zip(self.enabled())
            .filter_map(|(cursor, on)| {
                (on && cursor.enabled).then_some(cursor.next_ps.unwrap_or(initial))
            })
            .chain(
                self.delayers
                    .iter()
                    .filter(|d| d.enabled)
                    .map(|d| d.next_ps.unwrap_or(initial)),
            )
            .chain(self.next_record(initial))
            .chain(self.next_trigger(initial))
            .min()
    }

    fn apply_group(&self, channels: &mut [Channel; 3], i: usize, cursor: Cursor) {
        if let (Some(program), Some(index)) = (&self.settings.programs[i], cursor.group) {
            let group = program.groups[index];
            channels[i].volts = group.volts;
            channels[i].current_limit = group.current_limit;
            if let Some(peer) = self.settings.tracking.peer(i) {
                channels[peer].volts = group.volts;
            }
        }
    }

    #[must_use]
    pub fn applied(&self) -> [Channel; 3] {
        let mut channels = self.settings.channels;
        for (i, cursor) in self.timers.iter().enumerate() {
            if cursor.enabled {
                self.apply_group(&mut channels, i, *cursor);
            }
        }
        channels
    }

    pub(super) fn project(&self, at_ps: u64) -> Result<Projection, String> {
        self.check_tick(at_ps)?;
        let mut state = Projection {
            channels: self.settings.channels,
            readings: self.readings,
            timers: self.timers,
            delayers: self.delayers,
        };
        self.project_delays(&mut state, at_ps)?;
        for (i, on) in self.enabled().into_iter().enumerate() {
            if !on || !state.timers[i].enabled {
                continue;
            }
            let program = self.settings.programs[i]
                .as_ref()
                .ok_or("Missing timer program.")?;
            let finished =
                state.timers[i].advance(program.groups.len(), program.cycles, at_ps, |n| {
                    program.groups[n].seconds
                })?;
            self.apply_group(&mut state.channels, i, state.timers[i]);
            if finished && program.end == End::Off {
                state.readings[i] = Reading::idle(State::Off);
                if self.settings.tracking.output
                    && let Some(other) = self.settings.tracking.peer(i)
                    && state.readings[other].trip.is_none()
                {
                    state.readings[other] = Reading::idle(State::Off);
                }
            }
        }
        Ok(state)
    }
}
