//! Timed DP832 recorder and analyzer. The period is the sample spacing,
//! not the duration. Group one is sampled one full period after arming.
//! See the [DP800 guide, pp. 2-32–35](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/dc-powers/DP800_UserGuide_EN.pdf#page=68).

use super::{Reading, State, Supply};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tiara_simulation::instrument::dc_time::LAST_TICK;

mod analysis;
pub use analysis::{Analysis, Quantity, Window};

const CAPACITY: usize = 2048;
const PS_PER_SECOND: u64 = 1_000_000_000_000;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub enum Control {
    Start(u32),
    Stop,
    Clear,
    Analyze(Window),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stop {
    Manual,
    Full,
    ClockLimit,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Default)]
pub struct Measurement {
    pub volts: f64,
    pub amperes: f64,
    pub watts: f64,
}

impl From<Reading> for Measurement {
    fn from(reading: Reading) -> Self {
        // An open, disabled or protected output contributes zero, even
        // though its trip readout can still contain the fault values.
        if matches!(reading.state, State::Cv | State::Cc) {
            Self {
                volts: reading.volts,
                amperes: reading.amperes,
                watts: reading.watts,
            }
        } else {
            Self::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    /// Absolute simulation time. The analyzer uses elapsed whole seconds.
    #[serde(serialize_with = "tiara_simulation::instrument::dc_time::serialize")]
    pub at_ps: u64,
    pub seconds: u32,
    pub channels: [Measurement; 3],
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub period_seconds: u32,
    pub running: bool,
    pub stop: Option<Stop>,
    pub samples: Vec<Sample>,
    pub analysis: Option<Analysis>,
}

#[derive(Debug, Clone)]
pub(super) struct Recorder {
    period_seconds: u32,
    running: bool,
    stop: Option<Stop>,
    next_ps: Option<u64>,
    // Solving clones the entire supply on each attempt. Only the settled
    // sample needs a writable copy of the bounded internal record.
    samples: Arc<Vec<Sample>>,
    analysis: Option<Analysis>,
}

impl Default for Recorder {
    fn default() -> Self {
        Self {
            period_seconds: 1,
            running: false,
            stop: None,
            next_ps: None,
            samples: Arc::default(),
            analysis: None,
        }
    }
}

impl Recorder {
    const fn finish(&mut self, reason: Stop) {
        self.running = false;
        self.stop = Some(reason);
        self.next_ps = None;
    }

    pub(super) const fn stop(&mut self) {
        if self.running {
            self.finish(Stop::Manual);
        }
    }

    fn schedule(&mut self, tick: u64) {
        self.next_ps = tick
            .checked_add(u64::from(self.period_seconds) * PS_PER_SECOND)
            .filter(|&t| t <= LAST_TICK);
        if self.next_ps.is_none() {
            self.finish(Stop::ClockLimit);
        }
    }
}

impl Supply {
    /// Start a new record, stop, clear or analyze the last stopped record.
    ///
    /// # Errors
    /// Invalid periods, windows and edits during acquisition leave the recorder unchanged.
    pub fn record(&mut self, control: Control) -> Result<(), String> {
        let recorder = &mut self.recorder;
        if recorder.running && !matches!(control, Control::Stop) {
            return Err("Stop the supply recorder before changing or analyzing the record.".into());
        }
        match control {
            Control::Start(period_seconds) => {
                if !(1..=99_999).contains(&period_seconds) {
                    return Err("Use a supply recording period of 1–99999 seconds.".into());
                }
                *recorder = Recorder {
                    period_seconds,
                    running: true,
                    ..Recorder::default()
                };
                if let Some(tick) = self.last_ps {
                    recorder.schedule(tick);
                }
            }
            Control::Stop => recorder.stop(),
            Control::Clear => {
                *recorder = Recorder {
                    period_seconds: recorder.period_seconds,
                    ..Recorder::default()
                };
            }
            Control::Analyze(window) => {
                recorder.analysis = Some(window.analyze(&recorder.samples)?);
            }
        }
        Ok(())
    }

    /// The upcoming sample, or an initial tick to establish the time origin.
    #[must_use]
    pub fn next_record(&self, start: u64) -> Option<u64> {
        let r = &self.recorder;
        r.running.then(|| r.next_ps.unwrap_or(start).max(start))
    }

    /// Called once per accepted solution, after all devices have settled.
    ///
    /// # Errors
    /// Rejects unsettled timestamps and skipped recorder edges. Never substitutes
    /// a later reading for a missed measurement.
    pub fn capture(&mut self, tick: u64) -> Result<(), String> {
        let r = &mut self.recorder;
        if !r.running {
            return Ok(());
        }
        if self.last_ps != Some(tick) {
            return Err("Only a settled supply sample can be recorded.".into());
        }
        let Some(due) = r.next_ps else {
            r.schedule(tick);
            return Ok(());
        };
        if tick < due {
            return Ok(());
        }
        if tick > due {
            return Err("The circuit skipped a scheduled supply measurement.".into());
        }
        let seconds = r.samples.last().map_or(0, |row| row.seconds) + r.period_seconds;
        Arc::make_mut(&mut r.samples).push(Sample {
            at_ps: tick,
            seconds,
            channels: self.readings.map(Measurement::from),
        });
        if r.samples.len() == CAPACITY {
            r.finish(Stop::Full);
        } else {
            r.schedule(tick);
        }
        Ok(())
    }

    /// A snapshot for display and export. Reading it never advances the clock.
    #[must_use]
    pub fn recorder(&self) -> Report {
        let r = &self.recorder;
        Report {
            period_seconds: r.period_seconds,
            running: r.running,
            stop: r.stop,
            samples: (*r.samples).clone(),
            analysis: r.analysis,
        }
    }
}

#[cfg(test)]
mod tests;
