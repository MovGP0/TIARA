//! Programmable DC sink with [DL3021 ratings](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/dc-load/DL3000_UserGuide_EN.pdf#page=8).
//!
//! A zero-current observation and the voltage under load determine the
//! equivalent source resistance. The load then adjusts its shunt until the
//! requested operating point or compliance limit is reached. The host must
//! repeat a DC solve at the same tick when [`Load::observe`] returns true,
//! and reject non-convergent circuits. Dynamic CC is sampled on that clock.

mod control;
pub mod diagnostic;
pub mod program;
mod settings;
mod terminals;
pub mod waveform;
use control::Ramp;
pub use diagnostic::{Protection, Test, TestState};
pub use program::{Program, ProgramState, Trigger};
use terminals::Feedback;

use serde::Serialize;
pub use settings::{Mode, Range, Settings};
use tiara_simulation::instrument::{
    ChannelId, Connection, DcDrive, DcElement, Port, TerminalReading, dc_time::LAST_TICK,
};

/// Approximate low-voltage compliance by the 1 V at 40 A input slope.
const MIN_OHMS: f64 = 1.0 / 40.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Off,
    Open,
    Waiting,
    Armed,
    Short,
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
        settings: &Settings,
        state: State,
        ceiling: f64,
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
        } else if amperes > settings.ocp_amperes.unwrap_or(ceiling) + 1e-10 {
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
    sense: Option<Connection>,
    short: bool,
    waveform: waveform::Waveform,
    reading: Reading,
    ramp: Ramp,
    gate_open: bool,
    shutdown: Option<(u64, TerminalReading)>,
    runtime: program::Runtime,
    test: TestState,
    last_ps: Option<u64>,
    open_volts: Option<Feedback>,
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
            sense: None,
            short: false,
            waveform: waveform::Waveform::default(),
            reading: Reading::idle(State::Off),
            ramp: Ramp::default(),
            gate_open: false,
            shutdown: None,
            runtime: program::Runtime::default(),
            test: TestState::new(),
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
    pub fn settings(&self) -> Settings {
        self.settings.clone()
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

    fn restart(&mut self, state: State) {
        self.reading = Reading::idle(state);
        self.gate_open = false;
        self.shutdown = None;
        self.short = false;
        self.ramp = Ramp::default();
        self.runtime.reset();
        self.test = TestState::new();
        self.open_volts = None;
        self.shunt = None;
        self.last_current = None;
    }

    /// # Errors
    /// Invalid settings leave the input unchanged.
    pub fn configure(&mut self, settings: Settings) -> Result<(), String> {
        settings.validate()?;
        if self.settings == settings {
            return Ok(());
        }
        if self.enabled()[0] {
            if self.short {
                return Err("Release Short before changing settings".into());
            }
            if self.settings.remote_sense != settings.remote_sense {
                return Err("Turn off the input before switching sense leads".into());
            }
            if self.settings.range != settings.range
                || self.settings.von_volts.to_bits() != settings.von_volts.to_bits()
                || self.settings.von_latch != settings.von_latch
            {
                return Err("Turn off the input before changing range or starting voltage".into());
            }
            if self.settings.programmed()
                || settings.programmed()
                || self.settings.test.is_some()
                || settings.test.is_some()
            {
                return Err("Turn off the input before changing a load test or program".into());
            }
            if self.connected() {
                self.retarget(&settings);
            }
        } else {
            self.test = TestState::new();
        }
        self.waveform.reconfigure(&settings);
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
        if enabled && self.settings.remote_sense {
            self.sense_connection()?;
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
            let mut test = self.test;
            self.restart(state);
            if enabled {
                self.runtime.arm(&self.settings);
            } else if self.settings.test.is_some() {
                test.interrupt(false);
                self.test = test;
            }
        }
        Ok(())
    }

    /// # Errors
    /// Enabling requires cleared protection.
    pub fn set_all(&mut self, enabled: bool) -> Result<(), String> {
        self.set_enabled(0, enabled)
    }

    pub fn reset(&mut self) {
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
        let mut drives = vec![DcDrive {
            connection: self.connections[0].clone(),
            element,
        }];
        if self.settings.remote_sense {
            drives.push(DcDrive {
                connection: self.sense_connection()?.clone(),
                element: DcElement::Amperes(0.),
            });
        }
        Ok(drives)
    }

    /// # Errors
    /// Requires finite feedback for each active input on a valid tick.
    /// Returns true if the solver must repeat this tick with updated drives.
    pub fn observe(
        &mut self,
        at_ps: u64,
        terminal: impl Fn(ChannelId) -> Option<TerminalReading>,
    ) -> Result<bool, String> {
        if self.regulate(at_ps, terminal)? {
            return Ok(true);
        }
        let retry = self.commit();
        if !retry {
            self.capture(at_ps);
        }
        Ok(retry)
    }

    /// Settle the electrical operating point before committing test samples.
    /// For multiple devices, call [`Self::commit`] only once all have settled.
    ///
    /// # Errors
    /// Requires valid feedback and a monotonic simulation clock.
    pub fn regulate(
        &mut self,
        at_ps: u64,
        terminal: impl Fn(ChannelId) -> Option<TerminalReading>,
    ) -> Result<bool, String> {
        self.check_tick(at_ps)?;
        if !self.connected() {
            return Ok(false);
        }
        let feedback = self.feedback(terminal)?;
        let ceiling = if self.short { 44. } else { 40. };
        let initial = feedback.reading(&self.settings, State::Waiting, ceiling)?;
        let same_tick = self.last_ps == Some(at_ps);
        let source = self.open_volts.filter(|_| same_tick).unwrap_or(feedback);
        let open = source.volts;
        let Some(point) = self.operating(at_ps, open)? else {
            return Ok(true);
        };
        let (mut target, state) = if self.gate_open {
            point.target(source, feedback, self.short)
        } else {
            (None, State::Armed)
        };
        let previous = self.shunt.filter(|_| same_tick);
        // A regulated source may switch from CV to CC as the shunt changes.
        // A flat current or a return to the unloaded voltage after a sag
        // identifies the clamp. Recheck the resulting shunt on the next solve.
        if let Some(limit) = self.last_current.filter(|&amps| {
            !self.short
                && point.mode == Mode::Cv
                && previous.is_some()
                && initial.amperes > 0.0
                && ((amps - initial.amperes).abs() <= 1e-10 * initial.amperes
                    || (open - initial.volts).abs() <= 1e-10 * open)
                && point.value < open
        }) {
            target = Some(((point.value - feedback.drop_volts()) / limit).max(MIN_OHMS));
        }
        let settled = match (previous, target) {
            (Some(a), Some(b)) => (a - b).abs() <= 1e-9 * a.max(b),
            (None, None) => true,
            _ => false,
        };
        let reading = if settled || matches!(initial.trip, Some(Trip::Reverse | Trip::Ovp)) {
            feedback.reading(&self.settings, state, ceiling)?
        } else {
            Reading::idle(State::Waiting)
        };
        self.reading = reading;
        self.open_volts = Some(source);
        self.last_current = (open - initial.volts > 1e-10 * open && initial.amperes > 0.0)
            .then_some(initial.amperes);
        self.last_ps = Some(at_ps);
        if reading.trip.is_some() {
            self.short = false;
            self.runtime.reset();
            if self.settings.test.is_some() {
                self.test.interrupt(true);
            }
        }
        self.shunt = target;
        Ok(!settled || reading.trip.is_some())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Operating {
    mode: Mode,
    value: f64,
}

#[cfg(test)]
mod tests;
