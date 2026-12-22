//! Three independent DC outputs based on the [DP832 ratings](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/dc-powers/DP800_UserGuide_EN.pdf#page=123).
//!
//! Bind both terminals of each channel. Solve all active devices together,
//! then call [`Supply::observe`]. Repeat at the same tick while it requests a
//! change. Publish the settled result only. This models ideal regulation,
//! without lead resistance or a physical supply's transient response.

use serde::{Deserialize, Serialize};
use tiara_simulation::instrument::{
    ChannelId, Connection, DcDrive, DcElement, LAST_TICK, Port, TerminalReading,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Channel {
    pub volts: f64,
    pub current_limit: f64,
    pub ovp_volts: Option<f64>,
    pub ocp_amperes: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub channels: [Channel; 3],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            channels: [Channel {
                volts: 5.0,
                current_limit: 1.0,
                ovp_volts: None,
                ocp_amperes: None,
            }; 3],
        }
    }
}

impl Settings {
    /// # Errors
    /// All setpoints and protection thresholds must fit their channel ratings.
    pub fn validate(&self) -> Result<(), String> {
        for (i, c) in self.channels.iter().enumerate() {
            let (rating, protection) = if i == 2 { (5.0, 5.5) } else { (30.0, 33.0) };
            if !(0.0..=rating).contains(&c.volts)
                || !(0.0..=3.0).contains(&c.current_limit)
                || c.ovp_volts
                    .is_some_and(|v| !(0.01..=protection).contains(&v))
                || c.ocp_amperes.is_some_and(|a| !(0.001..=3.3).contains(&a))
            {
                return Err(format!(
                    "Supply CH{} setpoint or protection exceeds channel ratings",
                    i + 1
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Off,
    Open,
    Waiting,
    Cv,
    Cc,
    Tripped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Trip {
    Ovp,
    Ocp,
    Reverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Reading {
    pub state: State,
    pub volts: f64,
    pub amperes: f64,
    pub watts: f64,
    pub ohms: Option<f64>,
    pub trip: Option<Trip>,
}

impl Reading {
    const fn idle(state: State) -> Self {
        Self {
            state,
            volts: 0.0,
            amperes: 0.0,
            watts: 0.0,
            ohms: None,
            trip: None,
        }
    }

    fn feedback(self, terminal: TerminalReading, set: Channel) -> Result<(Self, bool), String> {
        let volts = terminal.volts;
        // The solver measures current entering the positive source terminal.
        let amperes = -terminal.amperes;
        if !volts.is_finite() || !amperes.is_finite() {
            return Err("Invalid supply terminal feedback".into());
        }
        let cc = self.state == State::Cc;
        if !cc && amperes > set.current_limit + 1e-10 {
            return Ok((Self::idle(State::Cc), true));
        }
        if cc && volts > set.volts + 1e-10 {
            return Ok((Self::idle(State::Waiting), true));
        }
        let trip = if volts < -1e-10 || amperes < -1e-10 {
            Some(Trip::Reverse)
        } else if set.ovp_volts.is_some_and(|threshold| volts > threshold) {
            Some(Trip::Ovp)
        } else if set.ocp_amperes.is_some_and(|threshold| amperes > threshold) {
            Some(Trip::Ocp)
        } else {
            None
        };
        let state = if trip.is_some() {
            State::Tripped
        } else if cc {
            State::Cc
        } else {
            State::Cv
        };
        let watts = volts * amperes;
        if !watts.is_finite() {
            return Err("Invalid supply terminal power".into());
        }
        let ohms = (volts / amperes).is_finite().then_some(volts / amperes);
        Ok((
            Self {
                state,
                volts,
                amperes,
                watts,
                ohms,
                trip,
            },
            trip.is_some(),
        ))
    }
}

#[derive(Debug, Clone)]
pub struct Supply {
    connections: [Connection; 3],
    settings: Settings,
    readings: [Reading; 3],
    last_ps: Option<u64>,
}

impl Supply {
    /// # Errors
    /// All channels must be distinct terminal pairs on the same instrument.
    pub fn new(connections: [Connection; 3]) -> Result<Self, String> {
        for (i, c) in connections.iter().enumerate() {
            if !matches!(c.port(), Port::Terminals(_))
                || c.channel().instrument != connections[0].channel().instrument
                || connections[..i]
                    .iter()
                    .any(|other| other.channel() == c.channel())
            {
                return Err("The supply needs three separate terminal pairs".into());
            }
        }
        Ok(Self {
            connections,
            settings: Settings::default(),
            readings: [Reading::idle(State::Off); 3],
            last_ps: None,
        })
    }

    #[must_use]
    pub const fn connections(&self) -> &[Connection; 3] {
        &self.connections
    }
    #[must_use]
    pub const fn settings(&self) -> Settings {
        self.settings
    }
    #[must_use]
    pub const fn readings(&self) -> [Reading; 3] {
        self.readings
    }
    #[must_use]
    pub fn enabled(&self) -> [bool; 3] {
        self.readings
            .map(|r| !matches!(r.state, State::Off | State::Tripped))
    }

    /// # Errors
    /// Foreign or invalid terminals cannot replace the existing connections.
    pub fn reconnect(&mut self, connections: [Connection; 3]) -> Result<(), String> {
        let replacement = Self::new(connections)?;
        if replacement.connections[0].channel().instrument
            != self.connections[0].channel().instrument
        {
            return Err("Cannot transfer a supply between instruments".into());
        }
        for (i, c) in replacement.connections.iter().enumerate() {
            if self.connections[i] != *c && self.readings[i].trip.is_none() {
                self.readings[i] = Reading::idle(State::Off);
            }
        }
        self.connections = replacement.connections;
        Ok(())
    }

    fn start(&self, i: usize) -> Reading {
        let state = match self.connections[i].port() {
            Port::Terminals([Some(a), Some(b)]) if a == b => State::Cc,
            Port::Terminals([Some(_), Some(_)]) => State::Waiting,
            _ => State::Open,
        };
        Reading::idle(state)
    }

    /// # Errors
    /// Invalid settings leave the current outputs unchanged.
    pub fn configure(&mut self, settings: Settings) -> Result<(), String> {
        settings.validate()?;
        for (i, channel) in settings.channels.iter().enumerate() {
            if self.settings.channels[i] != *channel && self.enabled()[i] {
                self.readings[i] = self.start(i);
            }
        }
        self.settings = settings;
        Ok(())
    }

    /// # Errors
    /// Select a zero-based channel and clear protection before re-enabling.
    pub fn set_enabled(&mut self, channel: usize, enabled: bool) -> Result<(), String> {
        let reading = self.readings.get(channel).ok_or("Unknown supply channel")?;
        if reading.trip.is_some() {
            if enabled {
                return Err("Reset the supply protection first".into());
            }
        } else if enabled != self.enabled()[channel] {
            self.readings[channel] = if enabled {
                self.start(channel)
            } else {
                Reading::idle(State::Off)
            };
        }
        Ok(())
    }

    /// # Errors
    /// All three outputs must be free of trips before enabling together.
    pub fn set_all(&mut self, enabled: bool) -> Result<(), String> {
        if enabled && self.readings.iter().any(|r| r.trip.is_some()) {
            return Err("Reset the supply protection first".into());
        }
        for i in 0..3 {
            self.set_enabled(i, enabled)?;
        }
        Ok(())
    }

    pub const fn reset(&mut self) {
        self.readings = [Reading::idle(State::Off); 3];
        self.last_ps = None;
    }

    fn check_tick(&self, at_ps: u64) -> Result<(), String> {
        if at_ps > LAST_TICK || self.last_ps.is_some_and(|last| last > at_ps) {
            return Err("Stale or invalid supply timestamp".into());
        }
        Ok(())
    }

    // At a new tick a load may already have disconnected. Probe in CV so a
    // previous CC solution cannot leave an ideal current source on an open net.
    fn initial(&self, channel: usize, at_ps: u64) -> Reading {
        let prior = self.readings[channel];
        if prior.state == State::Cc && self.last_ps != Some(at_ps) {
            self.start(channel)
        } else {
            prior
        }
    }

    /// # Errors
    /// Rejects stale or invalid simulation timestamps.
    pub fn drives(&self, at_ps: u64) -> Result<Vec<DcDrive>, String> {
        self.check_tick(at_ps)?;
        let mut drives = Vec::new();
        for i in 0..3 {
            let set = self.settings.channels[i];
            let element = match self.initial(i, at_ps).state {
                State::Waiting | State::Cv => DcElement::Volts(set.volts),
                State::Cc => DcElement::Amperes(-set.current_limit),
                _ => continue,
            };
            drives.push(DcDrive {
                connection: self.connections[i].clone(),
                element,
            });
        }
        Ok(drives)
    }

    /// Return true if a limit, regulation change or trip requires another solve.
    ///
    /// # Errors
    /// Rejects missing feedback and stale or invalid samples atomically.
    pub fn observe(
        &mut self,
        at_ps: u64,
        terminal: impl Fn(ChannelId) -> Option<TerminalReading>,
    ) -> Result<bool, String> {
        self.check_tick(at_ps)?;
        let mut next = self.readings;
        let mut retry = false;
        for (i, reading) in next.iter_mut().enumerate() {
            if matches!(reading.state, State::Waiting | State::Cv | State::Cc) {
                let sample = terminal(self.connections[i].channel())
                    .ok_or("Missing supply terminal feedback")?;
                let (updated, changed) = self
                    .initial(i, at_ps)
                    .feedback(sample, self.settings.channels[i])?;
                *reading = updated;
                retry |= changed;
            }
        }
        self.readings = next;
        self.last_ps = Some(at_ps);
        Ok(retry)
    }
}

#[cfg(test)]
mod tests;
