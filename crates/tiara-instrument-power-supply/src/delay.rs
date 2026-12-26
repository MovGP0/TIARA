//! Output-state sequences from the DP800 User Guide, pp. 2-26 through 2-30.
//!
//! The delayer switches terminals without changing the configured voltage
//! or current limit. Stop conditions use the settled operating point.
use super::{Cursor, Reading, State, Stop, Supply, timer::Projection};
use serde::{Deserialize, Serialize};
use tiara_simulation::instrument::dc_time::picoseconds;

/// The timer and delayer share the same simulation-time cursor.
pub type DelayCursor = Cursor;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DelayGroup {
    pub enabled: bool,
    pub seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DelayEnd {
    Off,
    On,
    Last,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Quantity {
    Voltage,
    Current,
    Power,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Comparison {
    Below,
    Above,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub quantity: Quantity,
    pub comparison: Comparison,
    pub value: f64,
}

impl Condition {
    fn met(self, reading: Reading) -> bool {
        if !matches!(reading.state, State::Cv | State::Cc | State::Off) {
            return false;
        }
        let measured = match self.quantity {
            Quantity::Voltage => reading.volts,
            Quantity::Current => reading.amperes,
            Quantity::Power => reading.watts,
        };
        match self.comparison {
            Comparison::Below => measured < self.value,
            Comparison::Above => measured > self.value,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delay {
    pub groups: Vec<DelayGroup>,
    /// None means continuous cycling until a condition or manual stop.
    pub cycles: Option<u32>,
    pub end: DelayEnd,
    pub condition: Option<Condition>,
}

impl Delay {
    pub(super) fn validate(&self, rating: f64) -> Result<(), String> {
        if !(1..=2048).contains(&self.groups.len())
            || self.cycles.is_some_and(|n| !(1..=99_999).contains(&n))
        {
            return Err("Use 1–2048 delay groups and 1–99999 cycles or continuous.".into());
        }
        for (i, group) in self.groups.iter().enumerate() {
            if !matches!(picoseconds(group.seconds), Ok(1..)) {
                return Err(format!(
                    "Delay group {i} needs a positive simulation duration."
                ));
            }
        }
        if let Some(condition) = self.condition {
            let maximum = match condition.quantity {
                Quantity::Voltage => rating,
                Quantity::Current => 3.,
                Quantity::Power => rating * 3.,
            };
            if !(0.0..=maximum).contains(&condition.value) {
                return Err("The delayer stop value exceeds the channel range.".into());
            }
        }
        Ok(())
    }

    const fn final_output(&self, last: bool) -> bool {
        match self.end {
            DelayEnd::Off => false,
            DelayEnd::On => true,
            DelayEnd::Last => last,
        }
    }
}

impl Supply {
    #[must_use]
    pub const fn delayers(&self) -> [DelayCursor; 3] {
        self.delayers
    }

    /// Start group zero on the next sample, even if the output is off.
    /// A manual stop leaves the currently applied state unchanged.
    ///
    /// # Errors
    /// Requires a valid channel, an applied sequence and no armed timer.
    /// Tripped channels and linked output followers cannot start a delayer.
    pub fn set_delayer(&mut self, i: usize, enabled: bool) -> Result<(), String> {
        let reading = self.readings.get(i).ok_or("Unknown supply channel")?;
        if enabled == self.delayers[i].enabled {
            return Ok(());
        }
        if !enabled {
            self.delayers[i].finish(Stop::Interrupted);
            return Ok(());
        }
        if reading.trip.is_some() {
            return Err("Reset the supply protection first.".into());
        }
        if self.timers.iter().any(|t| t.enabled) {
            return Err("Stop all timers before enabling a delayer.".into());
        }
        let tracking = self.settings.tracking;
        if tracking.output
            && (tracking.follower(i) || tracking.peer(i).is_some_and(|p| self.delayers[p].enabled))
        {
            return Err("Run one delayer on the output tracking leader.".into());
        }
        if self.settings.delays[i].is_none() {
            return Err("Apply a delay program first.".into());
        }
        self.delayers[i] = Cursor {
            enabled: true,
            ..Cursor::OFF
        };
        Ok(())
    }

    pub(super) fn interrupt_delayer(&mut self, channel: usize) {
        let tracking = self.settings.tracking;
        for (i, cursor) in self.delayers.iter_mut().enumerate() {
            if cursor.enabled
                && (i == channel || (tracking.output && tracking.peer(i) == Some(channel)))
            {
                cursor.finish(Stop::Interrupted);
            }
        }
    }

    fn output(&self, readings: &mut [Reading; 3], i: usize, enabled: bool) {
        let tracking = self.settings.tracking;
        let peer = tracking.peer(i).filter(|_| tracking.output);
        for channel in std::iter::once(i).chain(peer) {
            let reading = &mut readings[channel];
            if reading.trip.is_none() && (reading.state == State::Off) == enabled {
                *reading = if enabled {
                    self.start(channel)
                } else {
                    Reading::idle(State::Off)
                };
            }
        }
    }

    pub(super) fn project_delays(&self, state: &mut Projection, tick: u64) -> Result<(), String> {
        for (i, cursor) in state.delayers.iter_mut().enumerate() {
            if !cursor.enabled {
                continue;
            }
            if state.readings[i].trip.is_some() {
                cursor.finish(Stop::Protection);
                continue;
            }
            let sequence = self.settings.delays[i]
                .as_ref()
                .ok_or("Missing delay program.")?;
            let finished = cursor.advance(sequence.groups.len(), sequence.cycles, tick, |n| {
                sequence.groups[n].seconds
            })?;
            let index = cursor.group.ok_or("Missing delay group.")?;
            let on = sequence.groups[index].enabled;
            self.output(
                &mut state.readings,
                i,
                if finished {
                    sequence.final_output(on)
                } else {
                    on
                },
            );
        }
        Ok(())
    }

    /// Check conditions only after all regulators have settled. Returns true
    /// if a changed output requires a new circuit solution at the same tick.
    pub fn commit_delays(&mut self) -> bool {
        let mut next = self.readings;
        for i in 0..3 {
            if !self.delayers[i].enabled {
                continue;
            }
            let reading = self.readings[i];
            if reading.trip.is_some() {
                self.delayers[i].finish(Stop::Protection);
            } else if let Some(sequence) = &self.settings.delays[i]
                && sequence.condition.is_some_and(|c| c.met(reading))
            {
                self.delayers[i].finish(Stop::Condition);
                self.output(
                    &mut next,
                    i,
                    sequence.final_output(reading.state != State::Off),
                );
            }
        }
        let changed = self.readings != next;
        if changed {
            for (i, reading) in next.iter().enumerate() {
                if self.readings[i] != *reading {
                    self.monitors[i] = super::monitor::Status::IDLE;
                }
            }
            self.readings = next;
        }
        changed
    }
}
