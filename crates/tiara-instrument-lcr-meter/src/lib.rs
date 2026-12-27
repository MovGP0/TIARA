//! Handheld LCR measurements from the simulator's differential test port.
//!
//! The host owns the circuit and batches requests from all active meters.
//! Each meter owns its controls and reads only its own channel.

use std::collections::BTreeMap;
use tiara_simulation::{
    ac_solver::PortImpedance,
    instrument::{ChannelId, Connection, ImpedanceTest, Port},
};

mod panel;
pub use panel::{Control, Panel};
mod profile;
pub use profile::{Angle, Defaults, Preference, Profile, Representation};
mod calibration;
pub use calibration::Standard;
mod measurement;
pub use measurement::{Equivalent, Measurement, Parameters};
mod sorting;
pub use sorting::{Comparison, LimitSet, Limits, Tolerance, Verdict};
mod memory;
pub use memory::{Hold, RecordView, Recording};
mod range;
use range::Range;
pub use range::{Display, Value};

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Default,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Frequency {
    Hz100,
    Hz120,
    #[default]
    Khz1,
    Khz10,
    Khz100,
}

impl Frequency {
    pub const ALL: [Self; 5] = [
        Self::Hz100,
        Self::Hz120,
        Self::Khz1,
        Self::Khz10,
        Self::Khz100,
    ];

    #[must_use]
    pub const fn hertz(self) -> f64 {
        match self {
            Self::Hz100 => 100.0,
            Self::Hz120 => 120.0,
            Self::Khz1 => 1000.0,
            Self::Khz10 => 10_000.0,
            Self::Khz100 => 100_000.0,
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Default,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Function {
    #[default]
    Auto,
    Impedance,
    Inductance,
    Capacitance,
    Resistance,
    Esr,
    Dcr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Model {
    #[default]
    Series,
    Parallel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Secondary {
    Dissipation,
    Quality,
    #[default]
    Phase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub function: Function,
    pub frequency: Frequency,
    pub model: Model,
    pub secondary: Secondary,
}

#[derive(Debug, Clone)]
pub struct Meter {
    connection: Connection,
    settings: Settings,
    defaults: Defaults,
    representation: Representation,
    angle: Angle,
    threshold: u8,
    fixed: Option<Range>,
    last: Option<Display>,
    direction: range::Direction,
    hold: Hold,
    recording: Option<Recording>,
    comparison: Option<Comparison>,
    limits: [Limits; 16],
    preferred_limit: LimitSet,
    null: Option<f64>,
    calibration: calibration::Calibration,
}

impl Meter {
    /// # Errors
    /// The meter needs two terminal positions. Either lead may be disconnected.
    pub fn new(connection: Connection) -> Result<Self, &'static str> {
        if !matches!(connection.port(), Port::Terminals(_)) {
            return Err("The LCR meter needs two terminals");
        }
        Ok(Self {
            connection,
            settings: Settings::default(),
            defaults: Defaults::default(),
            representation: Representation::default(),
            angle: Angle::default(),
            threshold: profile::DEFAULT_THRESHOLD,
            fixed: None,
            last: None,
            direction: range::Direction::Up,
            hold: Hold::Live,
            recording: None,
            comparison: None,
            limits: sorting::FACTORY,
            preferred_limit: LimitSet::default(),
            null: None,
            calibration: calibration::Calibration::default(),
        })
    }

    #[must_use]
    pub const fn settings(&self) -> Settings {
        self.settings
    }

    /// Apply an explicit setup and remember its manual choices.
    pub const fn configure(&mut self, settings: Settings) {
        self.defaults.remember(settings);
        self.apply_settings(settings);
    }

    const fn apply_settings(&mut self, settings: Settings) {
        self.settings = settings;
        self.resume();
        self.fixed = None;
        self.last = None;
        self.direction = range::Direction::Up;
    }

    fn frequency(&self) -> Option<Frequency> {
        (self.settings.function != Function::Dcr).then_some(self.settings.frequency)
    }

    /// Apply a completed test and return the instrument display.
    ///
    /// # Errors
    /// Rejects stale channels and invalid test results before updating the display.
    pub fn update(
        &mut self,
        request: &ImpedanceTest,
        results: &BTreeMap<ChannelId, PortImpedance>,
    ) -> Result<Display, &'static str> {
        self.update_with_stability(request, results, true)
    }

    /// Use the acquisition host's stability decision for Hold refresh and recording.
    ///
    /// # Errors
    /// Invalid tests leave the last display and recording unchanged.
    pub fn update_with_stability(
        &mut self,
        request: &ImpedanceTest,
        results: &BTreeMap<ChannelId, PortImpedance>,
        stable: bool,
    ) -> Result<Display, &'static str> {
        let measurement = self.measurement(request, results)?;
        let current = self.display_measurement(measurement);
        if stable {
            if matches!(self.hold, Hold::Waiting(_)) {
                self.hold = Hold::Frozen(self.relative(current));
            }
            if let Some(record) = &mut self.recording {
                record.push(current);
            }
        }
        Ok(self.display().unwrap_or(current))
    }

    #[must_use]
    pub fn request(&self) -> ImpedanceTest {
        ImpedanceTest {
            method: tiara_simulation::instrument::ImpedanceMethod::TwoWire,
            connection: self.connection.clone(),
            frequency_hz: self.frequency().map(Frequency::hertz),
        }
    }

    /// Convert one result of the owning circuit's active meter batch.
    ///
    /// # Errors
    /// Refuses a stale or missing channel, a different frequency and invalid data.
    pub fn measurement(
        &self,
        request: &ImpedanceTest,
        results: &BTreeMap<ChannelId, PortImpedance>,
    ) -> Result<Measurement, &'static str> {
        if self.calibration_prompt().is_some() {
            return Err("Complete or cancel LCR calibration first");
        }
        let port = self.raw_port(request, results)?;
        self.corrected(port)
    }

    fn raw_port(
        &self,
        request: &ImpedanceTest,
        results: &BTreeMap<ChannelId, PortImpedance>,
    ) -> Result<PortImpedance, &'static str> {
        let frequency = self.frequency();
        if request.connection != self.connection
            || request.frequency_hz != frequency.map(Frequency::hertz)
        {
            return Err("The LCR test connection or frequency changed");
        }
        let port = results
            .get(&self.connection.channel())
            .ok_or("Missing LCR test result")?;
        Ok(*port)
    }
}

#[cfg(test)]
mod tests;
