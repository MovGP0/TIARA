#![expect(
    clippy::empty_enums,
    reason = "Serde generates an empty field enum for the fieldless Resistance object"
)]

//! Quick two-lead measurements on an isolated, unpowered network.
//! The circuit owner batches requests with `CircuitId::test_impedances`.

use std::collections::BTreeMap;
use tiara_simulation::{
    ac_solver::{ComplexQuantity, PortImpedance},
    instrument::{ChannelId, Connection, ImpedanceTest, Port},
};

#[derive(Debug, Copy, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(
    tag = "mode",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Settings {
    Resistance {},
    Impedance { frequency_hz: f64 },
}

impl Default for Settings {
    fn default() -> Self {
        Self::Impedance {
            frequency_hz: 1000.0,
        }
    }
}

impl Settings {
    /// # Errors
    /// Rejects AC tests without a positive finite frequency in hertz.
    pub const fn validate(self) -> Result<(), &'static str> {
        if let Self::Impedance { frequency_hz } = self
            && (!frequency_hz.is_finite() || frequency_hz <= 0.0)
        {
            return Err("The impedance test needs a positive, finite frequency");
        }
        Ok(())
    }

    const fn frequency(self) -> Option<f64> {
        match self {
            Self::Resistance {} => None,
            Self::Impedance { frequency_hz } => Some(frequency_hz),
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Reading {
    Open,
    Short,
    Resistance(f64),
    Impedance {
        frequency_hz: f64,
        ohms: ComplexQuantity,
    },
}

#[derive(Debug, Clone)]
pub struct Meter {
    connection: Connection,
    settings: Settings,
}

impl Meter {
    /// # Errors
    /// Only a two-terminal port can carry the test excitation.
    pub fn new(connection: Connection) -> Result<Self, &'static str> {
        if !matches!(connection.port(), Port::Terminals(_)) {
            return Err("The impedance meter needs two terminals");
        }
        Ok(Self {
            connection,
            settings: Settings::default(),
        })
    }

    #[must_use]
    pub const fn settings(&self) -> Settings {
        self.settings
    }

    /// # Errors
    /// Invalid AC frequencies leave the previous test in effect.
    pub const fn configure(&mut self, settings: Settings) -> Result<(), &'static str> {
        if let Err(why) = settings.validate() {
            return Err(why);
        }
        self.settings = settings;
        Ok(())
    }

    #[must_use]
    pub fn request(&self) -> ImpedanceTest {
        ImpedanceTest {
            method: tiara_simulation::instrument::ImpedanceMethod::TwoWire,
            connection: self.connection.clone(),
            frequency_hz: self.settings.frequency(),
        }
    }

    /// Read one channel from a completed batch. Phase is in degrees.
    ///
    /// # Errors
    /// Rejects stale requests, missing results and invalid measurements.
    pub fn measurement(
        &self,
        request: &ImpedanceTest,
        results: &BTreeMap<ChannelId, PortImpedance>,
    ) -> Result<Reading, &'static str> {
        if request.connection != self.connection
            || request.frequency_hz != self.settings.frequency()
        {
            return Err("The impedance meter connection or frequency changed");
        }
        match *results
            .get(&self.connection.channel())
            .ok_or("Missing impedance test result")?
        {
            PortImpedance::Open => Ok(Reading::Open),
            PortImpedance::Short => Ok(Reading::Short),
            PortImpedance::Finite {
                impedance: ohms, ..
            } => {
                if ![ohms.real, ohms.imaginary, ohms.magnitude, ohms.phase]
                    .into_iter()
                    .all(f64::is_finite)
                    || ohms.magnitude <= 0.0
                    || ohms.phase.abs() > 180.0
                {
                    return Err("Invalid complex impedance");
                }
                match self.settings {
                    Settings::Impedance { frequency_hz } => {
                        Ok(Reading::Impedance { frequency_hz, ohms })
                    }
                    Settings::Resistance {} if ohms.imaginary == 0.0 => {
                        Ok(Reading::Resistance(ohms.real))
                    }
                    Settings::Resistance {} => Err("DC resistance cannot contain reactance"),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
