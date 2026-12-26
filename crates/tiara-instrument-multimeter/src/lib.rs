//! Bench multimeter with independent HI/LO, series current and resistance tests.
//!
//! The [DM3058E guide](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/multimeters/DM3058_UserGuide_EN.pdf#page=119)
//! specifies AC-coupled true RMS. We model the resistive component of the
//! input impedance, omitting input capacitance, physical range limits and
//! bandwidth. The host chooses SI prefixes from the unrounded reading.

pub mod characteristics;
mod continuity;
mod reading_hold;
mod statistics;

pub use continuity::Continuity;
pub use reading_hold::Tolerance;

pub use statistics::{Statistics, StatisticsControl};

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tiara_simulation::{
    ac_solver::PortImpedance,
    instrument::{
        ChannelId, Connection, DcDrive, DcElement, Frame, ImpedanceTest, LAST_TICK, NodalPoint,
        PointReading, Port, Quantity, sample_window,
    },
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Unit {
    #[serde(rename = "V")]
    Volts,
    #[serde(rename = "A")]
    Amperes,
    #[serde(rename = "Ω")]
    Ohms,
}

impl Mode {
    #[must_use]
    pub const fn unit(self) -> Unit {
        match self {
            Self::DcVolts | Self::AcVolts => Unit::Volts,
            Self::DcAmperes | Self::AcAmperes => Unit::Amperes,
            Self::Resistance | Self::Continuity => Unit::Ohms,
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
    settings: Settings,
    latest: Reading,
    held: Option<Reading>,
    last_ps: Option<u64>,
    statistics: Statistics,
    window: reading_hold::Window,
}

impl Meter {
    /// # Errors
    /// Voltage and resistance use two terminals. Current uses an existing
    /// series branch and adds no shunt across the circuit.
    pub fn new(connection: Connection, settings: Settings) -> Result<Self, String> {
        settings.validate()?;
        Self::validate_port(&connection, settings.mode)?;
        let mut meter = Self {
            connection,
            settings,
            latest: Reading::Waiting,
            held: None,
            last_ps: None,
            statistics: Statistics::EMPTY,
            window: reading_hold::Window::default(),
        };
        meter.reset();
        Ok(meter)
    }

    fn validate_port(connection: &Connection, mode: Mode) -> Result<(), String> {
        match (mode.unit(), connection.port()) {
            (Unit::Volts | Unit::Ohms, Port::Terminals(_)) | (Unit::Amperes, Port::Branch(_)) => {
                Ok(())
            }
            (Unit::Amperes, _) => Err("Multimeter current requires a series branch".into()),
            _ => Err("Multimeter voltage and resistance require HI and LO terminals".into()),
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
        if self.settings != settings {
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

    const fn clear_display(&mut self) {
        self.held = None;
        self.statistics = Statistics::EMPTY;
        self.window.reset();
        self.latest = if self.disconnected() {
            Reading::Open
        } else {
            Reading::Waiting
        };
    }

    /// Retain the function and leads but start a new measurement timeline.
    pub const fn reset(&mut self) {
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
        } else if self.held.is_none() && matches!(self.latest, Reading::Value { .. }) {
            self.held = Some(self.latest);
        }
    }

    /// Include in the acquisition drives for a loaded voltage measurement.
    #[must_use]
    pub fn input_load(&self) -> Option<DcDrive> {
        // DM3058E Reading Hold forces the 10 MΩ DCV input, even when a
        // different input model is selected for ordinary measurements.
        let forced_dc = self.settings.reading_hold.is_some() && self.settings.mode == Mode::DcVolts;
        if (self.settings.ideal && !forced_dc) || self.disconnected() {
            return None;
        }
        let ohms = match self.settings.mode {
            Mode::DcVolts if forced_dc => 10e6,
            Mode::DcVolts => match self.settings.dc_high_range {
                Some(HighImpedanceRange::Millivolts200 | HighImpedanceRange::Volts2) => 20e9,
                _ => 10e6,
            },
            Mode::AcVolts => 1e6,
            _ => return None,
        };
        Some(DcDrive {
            connection: self.connection.clone(),
            element: DcElement::Ohms(ohms),
        })
    }

    /// # Errors
    /// Only resistance mode may excite an isolated, unpowered network.
    pub fn request(&self) -> Result<ImpedanceTest, String> {
        if !matches!(self.settings.mode, Mode::Resistance | Mode::Continuity) {
            return Err("Select resistance before testing a network".into());
        }
        Ok(ImpedanceTest {
            connection: self.connection.clone(),
            frequency_hz: None,
        })
    }

    /// Consume the corresponding result of a circuit-wide DC resistance test.
    ///
    /// # Errors
    /// Rejects foreign or stale requests, missing results and reactive impedances.
    pub fn measurement(
        &mut self,
        request: &ImpedanceTest,
        results: &BTreeMap<ChannelId, PortImpedance>,
    ) -> Result<Reading, String> {
        if !matches!(self.settings.mode, Mode::Resistance | Mode::Continuity)
            || request.connection != self.connection
            || request.frequency_hz.is_some()
        {
            return Err("The multimeter resistance request changed".into());
        }
        match results
            .get(&self.connection.channel())
            .ok_or("Missing resistance test result")?
        {
            PortImpedance::Open => self.latest = Reading::Open,
            PortImpedance::Short => {
                self.latest = Reading::Value {
                    value: 0.0,
                    unit: Unit::Ohms,
                }
            }
            PortImpedance::Finite { impedance, .. } => {
                if impedance.imaginary != 0.0 || !impedance.real.is_finite() || impedance.real < 0.0
                {
                    return Err("Invalid DC resistance".into());
                }
                self.latest = Reading::Value {
                    value: impedance.real,
                    unit: Unit::Ohms,
                };
            }
        }
        Ok(self.completed_reading())
    }

    fn check_time(&self, at_ps: u64) -> Result<(), String> {
        if at_ps > LAST_TICK || self.last_ps.is_some_and(|last| last >= at_ps) {
            return Err("Stale or out-of-range multimeter timestamp".into());
        }
        Ok(())
    }

    fn publish(&mut self, at_ps: u64, value: f64) -> Result<Reading, String> {
        if !value.is_finite() {
            return Err("Non-finite multimeter result".into());
        }
        self.latest = Reading::Value {
            value,
            unit: self.settings.mode.unit(),
        };
        self.last_ps = Some(at_ps);
        Ok(self.completed_reading())
    }

    /// # Errors
    /// Requires a matching DC solution or RMS phasor on a new tick.
    pub fn update_point(&mut self, at_ps: u64, point: &NodalPoint<'_>) -> Result<Reading, String> {
        if self.disconnected() {
            return Ok(Reading::Open);
        }
        self.check_time(at_ps)?;
        let value = match (self.settings.mode, point.read(&self.connection)?) {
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
        let quantity = match self.settings.mode.unit() {
            Unit::Volts => Quantity::Volts,
            Unit::Amperes => Quantity::Amperes,
            Unit::Ohms => return Err("Resistance requires a separate DC test".into()),
        };
        let window = sample_window(frames, self.connection.channel(), quantity)?;
        self.check_time(window.first_ps())?;
        let value = if self.settings.mode.is_ac() {
            window.ac_rms()?
        } else {
            window.mean()
        };
        self.publish(window.last_ps(), value)
    }
}

#[cfg(test)]
mod tests;
