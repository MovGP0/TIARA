//! Quick series ammeter. Positive current enters A and exits COM.
//!
//! Pass [`Meter::connection`] in the acquisition's probe list. TIARA's schematic
//! ammeter already supplies a zero-volt sensing branch. Observing it adds no
//! burden. To model lead or shunt resistance, include it in series in the
//! circuit so the solver accounts for the changed load.
//!
//! Use a new meter and channel when changing circuits or branches. Only
//! [`Settings`] persist between sessions.
//! Virtual autorange reports any finite current at full solver precision.
//! The simulation omits fuse behavior, temporary overload allowances and bandwidth limits.

use serde::{Deserialize, Serialize};
use tiara_simulation::instrument::{
    Connection, Frame, LAST_TICK, NodalPoint, PointReading, Port, Quantity, sample_window,
};
use tiara_simulation::instrument::{FrequencyCounter, QuickControl, QuickStatistics};

/// Additional series resistance of the virtual probe in the simulation.
pub const BURDEN_OHMS: f64 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// Signed operating point or mean current.
    #[default]
    Dc,
    /// RMS of the AC component, excluding the DC offset.
    AcRms,
    /// Count zero crossings of the original, DC-coupled branch current.
    Frequency,
    /// RMS including the DC component.
    TotalRms,
}

/// Only the selected function persists. All finite results use automatic SI scaling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "SavedSettings")]
pub struct Settings {
    pub mode: Mode,
}

// Accept the original settings format without restoring hardware limits.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedSettings {
    mode: Mode,
    #[serde(rename = "range")]
    _legacy: Option<LegacyRange>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum LegacyRange {
    A6,
    A10,
}

impl From<SavedSettings> for Settings {
    fn from(saved: SavedSettings) -> Self {
        Self { mode: saved.mode }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Reading {
    Frequency {
        hertz: f64,
    },
    Waiting,
    /// Unrounded SI value.
    Value {
        amperes: f64,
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
    /// Only a named series branch can supply current. Two nodes would form
    /// a parallel connection and are rejected before any solver request.
    pub fn new(connection: Connection) -> Result<Self, &'static str> {
        if !matches!(connection.port(), Port::Branch(_)) {
            return Err("The ammeter needs a series branch from A to COM");
        }
        Ok(Self {
            connection,
            settings: Settings::default(),
            latest: Reading::Waiting,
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

    #[must_use]
    pub const fn settings(&self) -> Settings {
        self.settings
    }

    /// Changing controls clears the display and releases hold on the same timeline.
    pub fn configure(&mut self, settings: Settings) {
        if settings != self.settings {
            self.settings = settings;
            self.counter = FrequencyCounter::default();
            self.statistics = None;
            self.latest = Reading::Waiting;
            self.held = None;
        }
    }

    /// Restart acquisition at time zero with the same branch and settings.
    pub fn reset(&mut self) {
        self.statistics = None;
        self.counter = FrequencyCounter::default();
        self.last_ps = None;
        self.latest = Reading::Waiting;
        self.held = None;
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
            Reading::Value { amperes } => Some(amperes),
            Reading::Frequency { hertz } => Some(hertz),
            Reading::Waiting => None,
        };
        QuickStatistics::control(&mut self.statistics, control, value)
    }

    /// Freeze a displayed result while continuing to acquire the latest current.
    pub const fn set_hold(&mut self, hold: bool) {
        if !hold {
            self.held = None;
        } else if self.held.is_none() && !matches!(self.latest, Reading::Waiting) {
            self.held = Some(self.latest);
        }
    }

    /// Read a signed DC current or the magnitude of an RMS current phasor.
    ///
    /// # Errors
    /// Rejects stale, foreign, missing or invalid readings and incompatible modes.
    pub fn update_point(&mut self, at_ps: u64, point: &NodalPoint<'_>) -> Result<Reading, String> {
        self.check_time(at_ps)?;
        let amperes = match (self.settings.mode, point.read(&self.connection)?) {
            (Mode::Dc, PointReading::DcAmperes(value)) => value,
            (Mode::TotalRms, PointReading::DcAmperes(value)) => value.abs(),
            (Mode::TotalRms, PointReading::AcAmperes { .. }) => {
                return Err(
                    "Total RMS needs the DC offset. Use time-domain current samples.".into(),
                );
            }
            (Mode::AcRms, PointReading::AcAmperes { rms: (re, im), .. }) => re.hypot(im),
            _ => return Err("The nodal solution does not match the ammeter mode".into()),
        };
        self.publish(at_ps, amperes)
    }

    /// Measure one uniformly sampled window. Use whole cycles of a periodic
    /// signal without duplicating the final endpoint.
    ///
    /// # Errors
    /// Rejects missing or stale current samples, irregular windows and
    /// single-point AC readings. Failure preserves the display and timestamp.
    pub fn update(&mut self, frames: &[Frame]) -> Result<Reading, String> {
        if self.settings.mode == Mode::Frequency {
            let first = frames.first().ok_or("Missing instrument samples")?;
            self.check_time(first.at_ps())?;
            let rate =
                self.counter
                    .measure(frames, self.connection.channel(), Quantity::Amperes)?;
            self.last_ps = frames.last().map(Frame::at_ps);
            self.latest = rate.map_or(Reading::Waiting, |hertz| Reading::Frequency { hertz });
            if let Some(hertz) = rate {
                self.record(hertz);
            }
            return Ok(self.reading());
        }
        let window = sample_window(frames, self.connection.channel(), Quantity::Amperes)?;
        self.check_time(window.first_ps())?;
        let amperes = match self.settings.mode {
            Mode::Dc => window.mean(),
            Mode::AcRms => window.ac_rms()?,
            Mode::Frequency => unreachable!("Frequency was measured from the original samples"),
            Mode::TotalRms => window.mean().hypot(window.ac_rms()?),
        };
        self.publish(window.last_ps(), amperes)
    }

    fn check_time(&self, at_ps: u64) -> Result<(), String> {
        if at_ps > LAST_TICK || self.last_ps.is_some_and(|last| at_ps <= last) {
            return Err("Stale or out-of-range ammeter timestamp".into());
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

    fn publish(&mut self, at_ps: u64, amperes: f64) -> Result<Reading, String> {
        if !amperes.is_finite() {
            return Err("Invalid ammeter result".into());
        }
        self.latest = Reading::Value { amperes };
        self.record(amperes);
        self.last_ps = Some(at_ps);
        Ok(self.reading())
    }
}

#[cfg(test)]
mod tests;
