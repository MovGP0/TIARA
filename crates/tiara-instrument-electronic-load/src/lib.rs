//! Programmable DC sink with [DL3021 ratings](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/dc-load/DL3000_UserGuide_EN.pdf#page=8).
//!
//! A zero-current observation and the voltage under load determine the
//! equivalent source resistance. The load then adjusts its shunt until the
//! requested operating point or compliance limit is reached. The host must
//! repeat a DC solve at the same tick when [`Load::observe`] returns true,
//! and reject non-convergent circuits. Dynamic CC is sampled on that clock.

mod settings;
use serde::Serialize;
pub use settings::{Mode, Settings};
use tiara_simulation::instrument::{
    ChannelId, Connection, DcDrive, DcElement, LAST_TICK, Port, TerminalReading,
};

/// Approximate low-voltage compliance by the 1 V at 40 A input slope.
const MIN_OHMS: f64 = 1.0 / 40.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Off,
    Open,
    Waiting,
    Cc,
    Cv,
    Cr,
    Cp,
    Limited,
    Tripped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Trip {
    Ovp,
    Ocp,
    Opp,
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

    fn from_terminal(
        sample: TerminalReading,
        settings: Settings,
        state: State,
    ) -> Result<Self, String> {
        let TerminalReading { volts, amperes } = sample;
        let watts = volts * amperes;
        if !volts.is_finite() || !amperes.is_finite() || !watts.is_finite() {
            return Err("Invalid load terminal feedback".into());
        }
        let trip = if volts < -1e-10 || amperes < -1e-10 {
            Some(Trip::Reverse)
        } else if volts > settings.ovp_volts.unwrap_or(150.0) + 1e-10 {
            Some(Trip::Ovp)
        } else if amperes > settings.ocp_amperes.unwrap_or(40.0) + 1e-10 {
            Some(Trip::Ocp)
        } else if watts > settings.opp_watts.unwrap_or(200.0) + 1e-9 {
            Some(Trip::Opp)
        } else {
            None
        };
        let state = if trip.is_some() {
            State::Tripped
        } else {
            state
        };
        let ohms = (volts / amperes).is_finite().then_some(volts / amperes);
        Ok(Self {
            state,
            volts,
            amperes,
            watts,
            ohms,
            trip,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Load {
    connections: [Connection; 1],
    settings: Settings,
    reading: Reading,
    origin: Option<u64>,
    last_ps: Option<u64>,
    open_volts: Option<f64>,
    shunt: Option<f64>,
    last_current: Option<f64>,
}

impl Load {
    /// # Errors
    /// The input must be a differential terminal pair.
    pub fn new(connections: [Connection; 1]) -> Result<Self, String> {
        if !matches!(connections[0].port(), Port::Terminals(_)) {
            return Err("The electronic load needs two terminals".into());
        }
        Ok(Self {
            connections,
            settings: Settings::default(),
            reading: Reading::idle(State::Off),
            origin: None,
            last_ps: None,
            open_volts: None,
            shunt: None,
            last_current: None,
        })
    }

    #[must_use]
    pub const fn connections(&self) -> &[Connection; 1] {
        &self.connections
    }
    #[must_use]
    pub const fn settings(&self) -> Settings {
        self.settings
    }
    #[must_use]
    pub const fn readings(&self) -> [Reading; 1] {
        [self.reading]
    }
    #[must_use]
    pub const fn enabled(&self) -> [bool; 1] {
        [!matches!(self.reading.state, State::Off | State::Tripped)]
    }

    /// # Errors
    /// Refuses foreign or incompatible ports. Rewiring switches the input off.
    pub fn reconnect(&mut self, connections: [Connection; 1]) -> Result<(), String> {
        if self.connections[0].channel().instrument != connections[0].channel().instrument {
            return Err("Cannot transfer an electronic load between instruments".into());
        }
        if self.connections != connections {
            let replacement = Self::new(connections)?;
            self.set_all(false)?;
            self.connections = replacement.connections;
        }
        Ok(())
    }

    const fn restart(&mut self, state: State) {
        self.reading = Reading::idle(state);
        self.origin = None;
        self.open_volts = None;
        self.shunt = None;
        self.last_current = None;
    }

    /// # Errors
    /// Invalid settings leave the input unchanged.
    pub fn configure(&mut self, settings: Settings) -> Result<(), String> {
        settings.validate()?;
        if self.settings != settings && self.connected() {
            self.restart(State::Waiting);
        }
        self.settings = settings;
        Ok(())
    }

    /// # Errors
    /// Only channel index zero exists. A trip must be reset before enabling.
    pub fn set_enabled(&mut self, channel: usize, enabled: bool) -> Result<(), String> {
        if channel != 0 {
            return Err("Unknown load channel".into());
        }
        if enabled && self.reading.trip.is_some() {
            return Err("Reset the load protection first".into());
        }
        if self.enabled()[0] != enabled {
            let state = if !enabled {
                State::Off
            } else if matches!(
                self.connections[0].port(),
                Port::Terminals([Some(_), Some(_)])
            ) {
                State::Waiting
            } else {
                State::Open
            };
            self.restart(state);
        }
        Ok(())
    }

    /// # Errors
    /// Enabling requires cleared protection.
    pub fn set_all(&mut self, enabled: bool) -> Result<(), String> {
        self.set_enabled(0, enabled)
    }

    pub const fn reset(&mut self) {
        self.restart(State::Off);
        self.last_ps = None;
    }

    const fn connected(&self) -> bool {
        self.enabled()[0] && !matches!(self.reading.state, State::Open)
    }

    fn check_tick(&self, at_ps: u64) -> Result<(), String> {
        if at_ps > LAST_TICK || self.last_ps.is_some_and(|last| last > at_ps) {
            return Err("Stale or invalid load timestamp".into());
        }
        Ok(())
    }

    /// # Errors
    /// Rejects stale or invalid simulation timestamps.
    pub fn drives(&self, at_ps: u64) -> Result<Vec<DcDrive>, String> {
        self.check_tick(at_ps)?;
        if !self.connected() {
            return Ok(Vec::new());
        }
        let shunt = self.shunt.filter(|_| self.last_ps == Some(at_ps));
        let element = shunt.map_or(DcElement::Amperes(0.0), DcElement::Ohms);
        Ok(vec![DcDrive {
            connection: self.connections[0].clone(),
            element,
        }])
    }

    /// # Errors
    /// Requires finite feedback for each active input on a valid tick.
    /// Returns true if the solver must repeat this tick with updated drives.
    pub fn observe(
        &mut self,
        at_ps: u64,
        terminal: impl Fn(ChannelId) -> Option<TerminalReading>,
    ) -> Result<bool, String> {
        self.check_tick(at_ps)?;
        if !self.connected() {
            return Ok(false);
        }
        let sample =
            terminal(self.connections[0].channel()).ok_or("Missing load terminal feedback")?;
        let initial = Reading::from_terminal(sample, self.settings, State::Waiting)?;
        let same_tick = self.last_ps == Some(at_ps);
        let open = self
            .open_volts
            .filter(|_| same_tick)
            .unwrap_or(initial.volts);
        let elapsed = at_ps - self.origin.unwrap_or(at_ps);
        let (mut target, state) = self.settings.target(open, initial, elapsed);
        let previous = self.shunt.filter(|_| same_tick);
        // A regulated source may switch from CV to CC as the shunt changes.
        // A flat current or a return to the unloaded voltage after a sag
        // identifies the clamp. Recheck the resulting shunt on the next solve.
        if let Some(limit) = self.last_current.filter(|&amps| {
            self.settings.mode == Mode::Cv
                && previous.is_some()
                && initial.amperes > 0.0
                && ((amps - initial.amperes).abs() <= 1e-10 * initial.amperes
                    || (open - initial.volts).abs() <= 1e-10 * open)
                && self.settings.volts < open
        }) {
            target = Some((self.settings.volts / limit).max(MIN_OHMS));
        }
        let settled = match (previous, target) {
            (Some(a), Some(b)) => (a - b).abs() <= 1e-9 * a.max(b),
            (None, None) => true,
            _ => false,
        };
        let reading = if settled || matches!(initial.trip, Some(Trip::Reverse | Trip::Ovp)) {
            Reading::from_terminal(sample, self.settings, state)?
        } else {
            Reading::idle(State::Waiting)
        };
        self.reading = reading;
        self.open_volts = Some(open);
        self.last_current = (open - initial.volts > 1e-10 * open && initial.amperes > 0.0)
            .then_some(initial.amperes);
        self.last_ps = Some(at_ps);
        self.origin.get_or_insert(at_ps);
        self.shunt = target;
        Ok(!settled || reading.trip.is_some())
    }
}

impl Settings {
    /// Requested shunt on a Thevenin source. CP uses the stable high-voltage
    /// solution of I(E - IR) = P. Unreachable power stops at maximum transfer.
    fn target(self, open: f64, sample: Reading, elapsed: u64) -> (Option<f64>, State) {
        if open <= 0.0 {
            return (None, State::Limited);
        }
        let r = if sample.amperes > 0.0 {
            ((open - sample.volts) / sample.amperes).max(0.0)
        } else {
            0.0
        };
        let (requested, state) = match self.mode {
            Mode::Cc => (self.current(elapsed), State::Cc),
            Mode::Cr => return (Some(self.ohms), State::Cr),
            Mode::Cv if open <= self.volts => return (None, State::Limited),
            Mode::Cv => ((open - self.volts) / r, State::Cv),
            Mode::Cp => {
                let discriminant = open.mul_add(open, -4.0 * r * self.watts);
                if discriminant < 0.0 {
                    (open / (2.0 * r), State::Limited)
                } else {
                    (2.0 * self.watts / (open + discriminant.sqrt()), State::Cp)
                }
            }
        };
        if requested <= 0.0 {
            return (None, state);
        }
        let limit = (open / (r + MIN_OHMS)).min(40.0);
        let current = requested.min(limit);
        let state = if requested > limit {
            State::Limited
        } else {
            state
        };
        let ohms = (open / current - r).max(MIN_OHMS);
        (ohms.is_finite().then_some(ohms), state)
    }
}

#[cfg(test)]
mod tests;
