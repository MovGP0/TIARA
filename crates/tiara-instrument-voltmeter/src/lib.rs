//! A quick differential meter. V is the positive terminal and COM the reference.
//!
//! For loaded measurements pass [`Meter::input_load`] to the acquisition's
//! drive list. For ideal probing pass [`Meter::connection`] in the probe list.
//! Send the completed batch to [`Meter::update`]. A new circuit
//! or lead assignment needs a fresh meter with the saved [`Settings`].
//!
//! Virtual autorange reports any finite voltage at full solver precision.
//! TIARA applies the same AC coupling on all scales, including millivolts.
//! Input resistance approximates the published lower bounds. The model omits
//! input capacitance, noise and bandwidth limits.

use serde::{Deserialize, Serialize};
use tiara_simulation::instrument::{
    Connection, DcDrive, DcElement, Frame, LAST_TICK, NodalPoint, PointReading, Port, Quantity,
    sample_window,
};
use tiara_simulation::instrument::{FrequencyCounter, QuickControl, QuickStatistics};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// Signed mean, or a single operating point.
    #[default]
    Dc,
    /// AC-coupled true RMS. The window's mean is removed before squaring.
    AcRms,
    /// Count zero crossings after removing the voltage offset.
    Frequency,
}

impl Mode {
    /// Resistive input model used for loaded acquisition, in ohms.
    #[must_use]
    pub const fn input_ohms(self) -> f64 {
        match self {
            Self::Dc => 10_000_000.0,
            Self::AcRms | Self::Frequency => 5_000_000.0,
        }
    }
}

/// The function and input model persist independently of live measurements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "SavedSettings")]
pub struct Settings {
    pub mode: Mode,
    /// An ideal differential probe draws no current in either voltage mode.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ideal: bool,
}

// Accept the original settings format without restoring hardware limits.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedSettings {
    mode: Mode,
    #[serde(default)]
    ideal: bool,
    #[serde(rename = "range")]
    _legacy: Option<LegacyRange>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum LegacyRange {
    Mv600,
    V6,
    V60,
    V600,
}

impl From<SavedSettings> for Settings {
    fn from(saved: SavedSettings) -> Self {
        Self {
            mode: saved.mode,
            ideal: saved.ideal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Reading {
    Frequency {
        hertz: f64,
    },
    Open,
    Waiting,
    /// Unrounded SI value.
    Value {
        volts: f64,
    },
}

#[derive(Debug, Clone)]
pub struct Meter {
    connection: Connection,
    settings: Settings,
    latest: Reading,
    held: Option<Reading>,
    last_ps: Option<u64>,
    counter: FrequencyCounter,
    statistics: Option<QuickStatistics>,
}

impl Meter {
    /// # Errors
    /// The meter requires a terminal pair. Either lead may be disconnected.
    pub fn new(connection: Connection) -> Result<Self, &'static str> {
        let latest = match connection.port() {
            Port::Terminals([Some(_), Some(_)]) => Reading::Waiting,
            Port::Terminals(_) => Reading::Open,
            _ => return Err("The voltmeter needs V and COM terminals"),
        };
        Ok(Self {
            connection,
            settings: Settings::default(),
            latest,
            held: None,
            last_ps: None,
            counter: FrequencyCounter::default(),
            statistics: None,
        })
    }

    #[must_use]
    pub const fn connection(&self) -> &Connection {
        &self.connection
    }

    /// The solver inserts this resistance across V and COM for this acquisition only.
    #[must_use]
    pub fn input_load(&self) -> Option<DcDrive> {
        if self.settings.ideal || self.latest == Reading::Open {
            return None;
        }
        Some(DcDrive {
            connection: self.connection.clone(),
            element: DcElement::Ohms(self.settings.mode.input_ohms()),
        })
    }

    #[must_use]
    pub const fn settings(&self) -> Settings {
        self.settings
    }

    /// Changing controls clears the display and releases hold. Time still advances
    /// on the same acquisition, so old batches cannot be replayed into a new mode.
    pub fn configure(&mut self, settings: Settings) {
        if self.settings != settings {
            self.settings = settings;
            self.counter = FrequencyCounter::default();
            self.statistics = None;
            self.held = None;
            if self.latest != Reading::Open {
                self.latest = Reading::Waiting;
            }
        }
    }

    /// Restart acquisition at time zero with the same settings and leads.
    pub fn reset(&mut self) {
        self.statistics = None;
        self.counter = FrequencyCounter::default();
        self.last_ps = None;
        self.held = None;
        if self.latest != Reading::Open {
            self.latest = Reading::Waiting;
        }
    }

    #[must_use]
    pub fn reading(&self) -> Reading {
        self.held.unwrap_or(self.latest)
    }

    #[must_use]
    pub const fn is_held(&self) -> bool {
        self.held.is_some()
    }

    #[must_use]
    pub const fn statistics(&self) -> Option<QuickStatistics> {
        self.statistics
    }

    /// # Errors
    /// A disconnected or waiting meter cannot begin recording.
    pub fn control_statistics(&mut self, control: QuickControl) -> Result<(), String> {
        let value = match self.reading() {
            Reading::Value { volts } => Some(volts),
            Reading::Frequency { hertz } => Some(hertz),
            Reading::Open | Reading::Waiting => None,
        };
        QuickStatistics::control(&mut self.statistics, control, value)
    }

    /// Freeze a displayed result while acquisition continues in the background.
    pub const fn set_hold(&mut self, hold: bool) {
        if !hold {
            self.held = None;
        } else if self.held.is_none()
            && matches!(
                self.latest,
                Reading::Value { .. } | Reading::Frequency { .. }
            )
        {
            self.held = Some(self.latest);
        }
    }

    /// Use a signed operating point or the magnitude of an RMS voltage phasor.
    ///
    /// # Errors
    /// Rejects foreign or missing nodes, incompatible modes and invalid or stale timestamps.
    pub fn update_point(&mut self, at_ps: u64, point: &NodalPoint<'_>) -> Result<Reading, String> {
        if self.latest == Reading::Open {
            return Ok(Reading::Open);
        }
        self.check_time(at_ps)?;
        let volts = match (self.settings.mode, point.read(&self.connection)?) {
            (Mode::Dc, PointReading::DcVolts(volts)) => volts,
            (Mode::AcRms, PointReading::AcVolts { rms: (re, im), .. }) => re.hypot(im),
            _ => return Err("The nodal solution does not match the voltmeter mode".into()),
        };
        self.publish(at_ps, volts)
    }

    /// Measure one uniformly sampled window. For periodic AC signals supply
    /// whole cycles without duplicating the final endpoint.
    ///
    /// # Errors
    /// Rejects empty, nonuniform, repeated or stale windows, missing voltage
    /// samples, single-sample AC windows and non-finite arithmetic. Failure
    /// preserves both the display and the last accepted timestamp.
    pub fn update(&mut self, frames: &[Frame]) -> Result<Reading, String> {
        if self.latest == Reading::Open {
            return Ok(Reading::Open);
        }
        if self.settings.mode == Mode::Frequency {
            let first = frames.first().ok_or("Missing instrument samples")?;
            self.check_time(first.at_ps())?;
            let rate = self
                .counter
                .measure(frames, self.connection.channel(), Quantity::Volts)?;
            self.last_ps = frames.last().map(Frame::at_ps);
            self.latest = rate.map_or(Reading::Waiting, |hertz| Reading::Frequency { hertz });
            if let Some(hertz) = rate {
                self.record(hertz);
            }
            return Ok(self.reading());
        }
        let window = sample_window(frames, self.connection.channel(), Quantity::Volts)?;
        self.check_time(window.first_ps())?;
        let volts = match self.settings.mode {
            Mode::Dc => window.mean(),
            Mode::AcRms => window.ac_rms()?,
            Mode::Frequency => unreachable!("Frequency was measured from the original samples"),
        };
        self.publish(window.last_ps(), volts)
    }

    fn check_time(&self, at_ps: u64) -> Result<(), String> {
        if at_ps > LAST_TICK || self.last_ps.is_some_and(|last| at_ps <= last) {
            return Err("Stale or out-of-range voltmeter timestamp".into());
        }
        Ok(())
    }

    fn record(&mut self, value: f64) {
        if !self.is_held()
            && let Some(record) = &mut self.statistics
        {
            record.record(value);
        }
    }

    fn publish(&mut self, at_ps: u64, volts: f64) -> Result<Reading, String> {
        if !volts.is_finite() {
            return Err("Invalid voltmeter result".into());
        }
        self.latest = Reading::Value { volts };
        self.record(volts);
        self.last_ps = Some(at_ps);
        Ok(self.reading())
    }
}

#[cfg(test)]
mod tests;
