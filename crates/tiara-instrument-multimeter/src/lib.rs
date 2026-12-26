//! Bench multimeter with independent HI/LO, series current and resistance tests.
//!
//! The [DM3058E guide](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/multimeters/DM3058_UserGuide_EN.pdf#page=119)
//! specifies AC-coupled true RMS. We model the resistive component of the
//! input impedance, omitting input capacitance, physical range limits and
//! bandwidth. The host chooses SI prefixes from the unrounded reading.

pub mod characteristics;
mod continuity;
mod counter;
mod display;
mod trigger;
pub use trigger::{Schedule, Speed, Trigger};
mod passive;
mod reading_hold;
mod statistics;

pub use continuity::Continuity;
pub use reading_hold::Tolerance;

pub use statistics::{Statistics, StatisticsControl};

use serde::{Deserialize, Serialize};
use tiara_simulation::instrument::{
    Connection, DcDrive, DcElement, Frame, LAST_TICK, NodalPoint, PointReading, Port, Quantity,
    sample_window,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    #[default]
    DcVolts,
    AcVolts,
    DcAmperes,
    AcAmperes,
    Resistance,
    Continuity,
    Kelvin,
    Capacitance,
    Diode,
    Frequency,
    Period,
}

/// Manual DCV band with the high-impedance option selected.
/// The DM3058E guide (Table 2-14) specifies >10 GΩ only on the two
/// lowest bands. Use a finite 20 GΩ shunt as a simulation approximation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HighImpedanceRange {
    #[serde(rename = "200mV")]
    Millivolts200,
    #[serde(rename = "2V")]
    Volts2,
    #[serde(rename = "20V")]
    Volts20,
    #[serde(rename = "200V")]
    Volts200,
    #[serde(rename = "1000V")]
    Volts1000,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub mode: Mode,
    /// Remove the input shunt for DC and AC voltage measurements only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ideal: bool,
    /// Absent on legacy profiles and with the standard 10 MΩ input.
    #[serde(
        default,
        rename = "dcHighRange",
        skip_serializing_if = "Option::is_none"
    )]
    pub dc_high_range: Option<HighImpedanceRange>,
    #[serde(
        default,
        rename = "continuityOhms",
        skip_serializing_if = "Option::is_none"
    )]
    pub continuity_ohms: Option<u16>,
    #[serde(
        default,
        rename = "readingHold",
        skip_serializing_if = "Option::is_none"
    )]
    pub reading_hold: Option<Tolerance>,
    #[serde(
        default,
        rename = "acFilter",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub ac_filter: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary: Option<Mode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<Trigger>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Unit {
    #[serde(rename = "V")]
    Volts,
    #[serde(rename = "A")]
    Amperes,
    #[serde(rename = "Ω")]
    Ohms,
    #[serde(rename = "F")]
    Farads,
    #[serde(rename = "Hz")]
    Hertz,
    #[serde(rename = "s")]
    Seconds,
}

impl Mode {
    #[must_use]
    pub const fn unit(self) -> Unit {
        match self {
            Self::DcVolts | Self::AcVolts | Self::Diode => Unit::Volts,
            Self::DcAmperes | Self::AcAmperes => Unit::Amperes,
            Self::Resistance | Self::Continuity | Self::Kelvin => Unit::Ohms,
            Self::Capacitance => Unit::Farads,
            Self::Frequency => Unit::Hertz,
            Self::Period => Unit::Seconds,
        }
    }

    #[must_use]
    pub const fn is_ac(self) -> bool {
        matches!(self, Self::AcVolts | Self::AcAmperes)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Reading {
    Waiting,
    Open,
    Value { value: f64, unit: Unit },
}

#[derive(Debug, Clone)]
pub struct Meter {
    connection: Connection,
    sense: Option<Connection>,
    settings: Settings,
    latest: Reading,
    held: Option<Reading>,
    last_ps: Option<u64>,
    statistics: Statistics,
    window: reading_hold::Window,
    counter: counter::Counter,
    filter: display::Filter,
    secondary_filter: display::Filter,
    alternate: bool,
    secondary: Reading,
    held_secondary: Option<Reading>,
    schedule: Schedule,
}

impl Meter {
    /// # Errors
    /// Voltage and resistance use two terminals. Current uses an existing
    /// series branch and adds no shunt across the circuit.
    pub fn new(connection: Connection, settings: Settings) -> Result<Self, String> {
        if settings.mode == Mode::Kelvin {
            return Err("Kelvin resistance requires separate force and sense leads".into());
        }
        if settings.cross_port() {
            return Err("Connect a series ammeter and a voltage pair for a mixed reading".into());
        }
        Self::with_leads(connection, None, settings)
    }

    fn with_leads(
        connection: Connection,
        sense: Option<Connection>,
        settings: Settings,
    ) -> Result<Self, String> {
        settings.validate()?;
        Self::validate_port(&connection, settings.mode)?;
        let mut meter = Self {
            connection,
            sense,
            settings,
            latest: Reading::Waiting,
            held: None,
            last_ps: None,
            statistics: Statistics::EMPTY,
            window: reading_hold::Window::default(),
            counter: counter::Counter::new(),
            filter: display::Filter::default(),
            secondary_filter: display::Filter::default(),
            alternate: false,
            secondary: Reading::Waiting,
            held_secondary: None,
            schedule: Schedule::default(),
        };
        meter.reset();
        Ok(meter)
    }

    fn validate_port(connection: &Connection, mode: Mode) -> Result<(), String> {
        match (mode.unit(), connection.port()) {
            (
                Unit::Volts | Unit::Ohms | Unit::Farads | Unit::Hertz | Unit::Seconds,
                Port::Terminals(_),
            )
            | (Unit::Amperes, Port::Branch(_)) => Ok(()),
            (Unit::Amperes, _) => Err("Multimeter current requires a series branch".into()),
            _ => Err("Voltage and passive tests require HI and LO terminals".into()),
        }
    }

    #[must_use]
    pub const fn connection(&self) -> &Connection {
        &self.connection
    }

    #[must_use]
    pub const fn settings(&self) -> Settings {
        self.settings
    }

    /// # Errors
    /// The new function must use the current leads. Create a fresh meter
    /// when changing between a series branch and a terminal pair.
    pub fn configure(&mut self, settings: Settings) -> Result<(), String> {
        settings.validate()?;
        Self::validate_port(&self.connection, settings.mode)?;
        if settings.cross_port() && !self.settings.cross_port() {
            return Err("Connect the second port before enabling mixed measurements".into());
        }
        if (settings.mode == Mode::Kelvin) != (self.settings.mode == Mode::Kelvin) {
            return Err("Reconnect the force and sense pairs when changing wiring".into());
        }
        if self.settings.cross_port() && !settings.cross_port() {
            self.sense = None;
        }
        if self.settings.secondary != settings.secondary
            && (Settings {
                secondary: settings.secondary,
                ..self.settings
            }) == settings
        {
            self.change_display(settings);
        } else if self.settings != settings {
            self.settings = settings;
            self.clear_display();
        }
        Ok(())
    }

    const fn disconnected(&self) -> bool {
        matches!(
            self.connection.port(),
            Port::Terminals([None, _] | [_, None])
        )
    }

    fn clear_display(&mut self) {
        self.held = None;
        self.statistics = Statistics::EMPTY;
        self.window.reset();
        self.change_display(self.settings);
        self.filter = display::Filter::default();
        self.schedule = Schedule {
            armed: self.settings.trigger.unwrap_or_default().count.is_none(),
            ..Schedule::default()
        };
        self.latest = if self.disconnected() {
            Reading::Open
        } else {
            Reading::Waiting
        };
    }

    /// Retain the function and leads but start a new measurement timeline.
    pub fn reset(&mut self) {
        self.last_ps = None;
        self.clear_display();
    }

    #[must_use]
    pub fn reading(&self) -> Reading {
        self.held.unwrap_or(self.latest)
    }

    #[must_use]
    pub const fn is_held(&self) -> bool {
        self.held.is_some()
    }

    /// Continue collecting new measurements while holding a displayed value.
    pub const fn set_hold(&mut self, hold: bool) {
        if !hold {
            self.window.reset();
            self.held = None;
            self.held_secondary = None;
        } else if self.held.is_none() && matches!(self.latest, Reading::Value { .. }) {
            self.held = Some(self.latest);
            self.held_secondary = Some(self.secondary);
        }
    }

    /// Include in the acquisition drives for a loaded voltage measurement.
    #[must_use]
    pub fn input_load(&self) -> Option<DcDrive> {
        // DM3058E Reading Hold forces the 10 MΩ DCV input, even when a
        // different input model is selected for ordinary measurements.
        let (mode, input) = if self.settings.mode.unit() == Unit::Amperes {
            (self.settings.secondary?, self.other_input()?)
        } else {
            (self.settings.mode, &self.connection)
        };
        let forced_dc = self.settings.reading_hold.is_some() && mode == Mode::DcVolts;
        if (self.settings.ideal && !forced_dc) || self.disconnected() {
            return None;
        }
        let ohms = match mode {
            Mode::DcVolts if forced_dc => 10e6,
            Mode::DcVolts => match self.settings.dc_high_range {
                Some(HighImpedanceRange::Millivolts200 | HighImpedanceRange::Volts2) => 20e9,
                _ => 10e6,
            },
            Mode::AcVolts | Mode::Frequency | Mode::Period => 1e6,
            _ => return None,
        };
        Some(DcDrive {
            connection: input.clone(),
            element: DcElement::Ohms(ohms),
        })
    }

    fn check_time(&self, at_ps: u64) -> Result<(), String> {
        let limit = if matches!(self.active_mode(), Mode::DcVolts | Mode::DcAmperes) {
            tiara_simulation::instrument::dc_time::LAST_TICK
        } else {
            LAST_TICK
        };
        if at_ps > limit || self.last_ps.is_some_and(|last| last >= at_ps) {
            return Err("Stale or out-of-range multimeter timestamp".into());
        }
        Ok(())
    }

    fn publish(&mut self, at_ps: u64, value: f64) -> Result<Reading, String> {
        self.complete_display(at_ps, value)
    }

    /// # Errors
    /// Requires a matching DC solution or RMS phasor on a new tick.
    pub fn update_point(&mut self, at_ps: u64, point: &NodalPoint<'_>) -> Result<Reading, String> {
        if self.disconnected() {
            return Ok(Reading::Open);
        }
        self.check_time(at_ps)?;
        let value = match (self.active_mode(), point.read(self.active_input())?) {
            (Mode::DcVolts, PointReading::DcVolts(v))
            | (Mode::DcAmperes, PointReading::DcAmperes(v)) => v,
            (Mode::AcVolts, PointReading::AcVolts { rms: (re, im), .. })
            | (Mode::AcAmperes, PointReading::AcAmperes { rms: (re, im), .. }) => re.hypot(im),
            _ => return Err("The nodal solution does not match the multimeter function".into()),
        };
        self.publish(at_ps, value)
    }

    /// Read the signed mean or AC-coupled RMS of one uniform window.
    /// For periodic signals provide complete cycles without repeating the end.
    ///
    /// # Errors
    /// Rejects incompatible or missing samples, stale or irregular timestamps
    /// and AC windows containing fewer than two samples.
    pub fn update(&mut self, frames: &[Frame]) -> Result<Reading, String> {
        if self.disconnected() {
            return Ok(Reading::Open);
        }
        let mode = self.active_mode();
        if mode == Mode::Diode {
            return Err("Diode test requires an isolated DC fixture".into());
        }
        let quantity = match mode.unit() {
            Unit::Hertz | Unit::Seconds
                if matches!(self.active_input().port(), Port::Branch(_)) =>
            {
                Quantity::Amperes
            }
            Unit::Volts | Unit::Hertz | Unit::Seconds => Quantity::Volts,
            Unit::Amperes => Quantity::Amperes,
            Unit::Ohms | Unit::Farads => {
                return Err("Passive measurements require a separate test".into());
            }
        };
        let window = sample_window(frames, self.active_input().channel(), quantity)?;
        self.check_time(window.first_ps())?;
        if matches!(mode, Mode::Frequency | Mode::Period) {
            return self.count_periods(frames, window);
        }
        let value = if mode.is_ac() {
            window.ac_rms()?
        } else if self.settings.ac_filter && self.alternate {
            self.secondary_filter.push(window.mean())
        } else if self.settings.ac_filter {
            self.filter.push(window.mean())
        } else {
            window.mean()
        };
        self.publish(window.last_ps(), value)
    }
}

#[cfg(test)]
mod tests;
