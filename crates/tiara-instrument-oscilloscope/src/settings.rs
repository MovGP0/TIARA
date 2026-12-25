use crate::{Acquisition, AcquisitionMode, Coupling, Label, Unit};
use serde::{Deserialize, Serialize};
use tiara_simulation::instrument::{LAST_TICK, MAX_BATCH_FRAMES, picoseconds};
const fn unity() -> f64 {
    1.0
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)] // Independent front-panel switches.
pub struct Channel {
    pub enabled: bool,
    pub volts_per_div: f64,
    /// Added to the signal before plotting. Positive shifts the trace up.
    pub offset_volts: f64,
    #[serde(default)]
    pub coupling: Coupling,
    #[serde(default)]
    pub bandwidth_limit: bool,
    #[serde(default = "unity")]
    pub probe_ratio: f64,
    #[serde(default)]
    pub inverted: bool,
    #[serde(default)]
    pub bias: f64,
    #[serde(default)]
    pub skew_ns: f64,
    #[serde(default)]
    pub loaded: bool,
    #[serde(default)]
    pub label: Label,
    #[serde(default)]
    pub unit: Unit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Slope {
    Rising,
    Falling,
    Either,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Trigger {
    /// Index into the four channels, starting at zero.
    pub source: usize,
    pub slope: Slope,
    pub level_volts: f64,
    /// Allow a free-running display without an edge. Single always needs an edge.
    pub auto: bool,
    #[serde(default)]
    pub condition: crate::Condition,
    #[serde(default)]
    pub coupling: crate::TriggerCoupling,
    #[serde(default)]
    pub noise_reject: bool,
    #[serde(default = "default_holdoff")]
    pub holdoff_seconds: f64,
}

const fn default_holdoff() -> f64 {
    8e-9
}

impl Default for Trigger {
    fn default() -> Self {
        Self {
            source: 0,
            slope: Slope::Rising,
            level_volts: 0.0,
            auto: true,
            condition: crate::Condition::Edge,
            coupling: crate::TriggerCoupling::Dc,
            noise_reject: false,
            holdoff_seconds: default_holdoff(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Cursors {
    pub enabled: bool,
    pub source: usize,
    /// Display positions measured from the center, positive right and up.
    pub time_div: [f64; 2],
    pub voltage_div: [f64; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Settings {
    pub channels: [Channel; 4],
    pub seconds_per_div: f64,
    /// Trigger position relative to center, positive to the right.
    pub position_div: f64,
    pub trigger: Trigger,
    pub cursors: Cursors,
    #[serde(default)]
    pub acquisition: Acquisition,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            channels: [Channel {
                enabled: true,
                volts_per_div: 1.0,
                offset_volts: 0.0,
                coupling: Coupling::Dc,
                bandwidth_limit: false,
                probe_ratio: 1.0,
                inverted: false,
                bias: 0.0,
                skew_ns: 0.0,
                loaded: false,
                label: Label::default(),
                unit: Unit::V,
            }; 4],
            seconds_per_div: 0.0002,
            position_div: 0.0,
            acquisition: Acquisition::default(),
            trigger: Trigger::default(),
            cursors: Cursors {
                enabled: false,
                source: 0,
                time_div: [-1.0, 1.0],
                voltage_div: [-1.0, 1.0],
            },
        }
    }
}

impl Settings {
    /// # Errors
    /// Rejects invalid channels, scales, offsets and off-screen cursor positions.
    pub fn validate(&self) -> Result<(), String> {
        if !(1e-10..=100.0).contains(&self.seconds_per_div)
            || !(-5.0..=5.0).contains(&self.position_div)
        {
            return Err("Invalid oscilloscope timebase or position".into());
        }
        if self.channels.iter().any(|channel| {
            channel.volts_per_div <= 0.0
                || !(1e-6..=1e6).contains(&channel.probe_ratio)
                || !(-100.0..=100.0).contains(&channel.skew_ns)
                || !channel.bias.is_finite()
                || !channel
                    .volts_per_div
                    .mul_add(4.0, channel.offset_volts.abs())
                    .is_finite()
        }) {
            return Err("Invalid oscilloscope vertical scale or offset".into());
        }
        self.trigger.validate()?;
        self.acquisition.validate()?;
        if self.cursors.source >= 4
            || !self
                .cursors
                .time_div
                .iter()
                .all(|d| (-5.0..=5.0).contains(d))
            || !self
                .cursors
                .voltage_div
                .iter()
                .all(|d| (-4.0..=4.0).contains(d))
        {
            return Err("Invalid oscilloscope cursors".into());
        }
        Ok(())
    }

    /// SI time relative to the trigger and input voltage at the two cursor pairs.
    #[must_use]
    pub fn cursor_readings(&self) -> Option<([f64; 2], [f64; 2])> {
        self.validate().ok()?;
        let channel = self.channels[self.cursors.source];
        self.cursors.enabled.then(|| {
            (
                self.cursors
                    .time_div
                    .map(|d| (d - self.position_div) * self.seconds_per_div),
                self.cursors
                    .voltage_div
                    .map(|d| d.mul_add(channel.volts_per_div, -channel.offset_volts)),
            )
        })
    }

    /// Bounded batch on the simulation clock. Deep records span multiple batches.
    ///
    /// # Errors
    /// Rejects invalid settings and batches extending past the simulator clock.
    pub fn ticks(&self, last_ps: Option<u64>) -> Result<Vec<u64>, String> {
        self.validate()?;
        let intervals = self.acquisition.requested_intervals();
        let oversample = if self.acquisition.mode == AcquisitionMode::Peak {
            4
        } else {
            1
        };
        let step = picoseconds(self.seconds_per_div * 10.0 / f64::from(intervals * oversample))?;
        if step == 0 {
            return Err("Requested sampling interval is below the 1 ps clock resolution".into());
        }
        // A roll refresh advances a fraction of a screen, keeping previous
        // data visible as the newest samples arrive at the right edge.
        let batch = if self.acquisition.mode == AcquisitionMode::Roll {
            intervals.div_ceil(16)
        } else {
            2 * intervals * oversample
        };
        let count = usize::try_from(batch)
            .unwrap_or(usize::MAX)
            .min(MAX_BATCH_FRAMES - 1);
        let start = last_ps.map_or(0, |tick| tick.saturating_add(step));
        if start > LAST_TICK - count as u64 * step {
            return Err("Oscilloscope capture exceeds the simulation clock".into());
        }
        Ok((0..=count).map(|i| start + i as u64 * step).collect())
    }
}
