//! The Track switches identify which channels can drive a voltage edit.
use super::{Channel, Supply};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrackingMode {
    #[default]
    Independent,
    Synchronous,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Tracking {
    pub mode: TrackingMode,
    pub channels: [bool; 2],
    pub output: bool,
}

impl Tracking {
    pub(super) const fn linked(self) -> bool {
        self.channels[0] || self.channels[1]
    }

    pub(super) const fn follower(self, i: usize) -> bool {
        i < 2 && !self.channels[i] && self.channels[1 - i]
    }

    pub(super) const fn peer(self, i: usize) -> Option<usize> {
        if i < 2 && self.channels[i] {
            Some(1 - i)
        } else {
            None
        }
    }

    pub(super) fn synchronize(
        self,
        old: &[Channel; 3],
        new: &mut [Channel; 3],
    ) -> Result<(), String> {
        if !self.linked() {
            return Ok(());
        }
        let changed = [0, 1].map(|i| old[i].volts.to_bits() != new[i].volts.to_bits());
        let same = new[0].volts.to_bits() == new[1].volts.to_bits();
        if same {
            return Ok(());
        }
        if changed == [true, true] {
            return Err("Tracked channels need one shared voltage.".into());
        }
        let leader = match changed {
            [true, false] => 0,
            [false, true] => 1,
            _ => usize::from(!self.channels[0]),
        };
        let other = self
            .peer(leader)
            .ok_or("Set voltage on the tracking leader.")?;
        new[other].volts = new[leader].volts;
        Ok(())
    }
}

impl Supply {
    /// # Errors
    /// Invalid settings, follower voltage edits and changes to a running
    /// timer leave all channel settings and outputs untouched.
    pub fn configure(&mut self, mut settings: super::Settings) -> Result<(), String> {
        settings.validate()?;
        settings
            .tracking
            .synchronize(&self.settings.channels, &mut settings.channels)?;
        for (i, cursor) in self.timers.iter().enumerate() {
            let channel = settings.channels[i];
            if self.delayers[i].enabled
                && (channel != self.settings.channels[i]
                    || self.settings.delays[i] != settings.delays[i]
                    || (i < 2 && self.settings.tracking != settings.tracking))
            {
                return Err(format!(
                    "Stop the CH{} delayer before editing its controls.",
                    i + 1
                ));
            }
            if cursor.enabled
                && (channel != self.settings.channels[i]
                    || self.settings.programs[i] != settings.programs[i]
                    || (i < 2 && self.settings.tracking != settings.tracking))
            {
                return Err(format!(
                    "Stop the CH{} timer before editing its controls.",
                    i + 1
                ));
            }
        }
        for (i, channel) in settings.channels.iter().enumerate() {
            if self.settings.channels[i] != *channel && self.enabled()[i] {
                self.readings[i] = self.start(i);
            }
            if self.settings.programs[i] != settings.programs[i] {
                self.timers[i] = super::Cursor::OFF;
            }
            if self.settings.delays[i] != settings.delays[i] {
                self.delayers[i] = super::DelayCursor::OFF;
            }
        }
        self.configure_monitors(&settings);
        self.configure_triggers(&settings);
        self.settings = settings;
        Ok(())
    }

    /// # Errors
    /// Select a zero-based channel, use the leader for linked outputs
    /// and clear any trip on the requested channel before re-enabling.
    pub fn set_enabled(&mut self, channel: usize, enabled: bool) -> Result<(), String> {
        let reading = self.readings.get(channel).ok_or("Unknown supply channel")?;
        let tracking = self.settings.tracking;
        if tracking.output && tracking.follower(channel) {
            return Err("Switch the output on its tracking leader.".into());
        }
        if enabled && reading.trip.is_some() {
            return Err("Reset the supply protection first".into());
        }
        self.switch(channel, enabled);
        if tracking.output
            && let Some(other) = tracking.peer(channel)
        {
            self.switch(other, enabled);
        }
        Ok(())
    }

    pub(super) fn switch(&mut self, channel: usize, enabled: bool) {
        if enabled {
            self.interrupt_delayer(channel);
        } else {
            self.interrupt(channel);
        }
        if self.readings[channel].trip.is_none() && enabled != self.enabled()[channel] {
            self.monitors[channel] = super::monitor::Status::IDLE;
            self.readings[channel] = if enabled {
                self.start(channel)
            } else {
                super::Reading::idle(super::State::Off)
            };
        }
    }
}
