use serde::{Deserialize, Serialize};
use tiara_simulation::instrument::{LAST_TICK, picoseconds};

/// Ten horizontal divisions, with an extra screen to find a trigger.
const STEPS_PER_DIV: u32 = 50;
const BATCH_STEPS: u32 = 20 * STEPS_PER_DIV;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Channel {
    pub enabled: bool,
    pub volts_per_div: f64,
    /// Added to the signal before plotting. Positive shifts the trace up.
    pub offset_volts: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Slope {
    Rising,
    Falling,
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
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            channels: [Channel {
                enabled: true,
                volts_per_div: 1.0,
                offset_volts: 0.0,
            }; 4],
            seconds_per_div: 0.0002,
            position_div: 0.0,
            trigger: Trigger {
                source: 0,
                slope: Slope::Rising,
                level_volts: 0.0,
                auto: true,
            },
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
                || !channel
                    .volts_per_div
                    .mul_add(4.0, channel.offset_volts.abs())
                    .is_finite()
        }) {
            return Err("Invalid oscilloscope vertical scale or offset".into());
        }
        if self.trigger.source >= 4 || !self.trigger.level_volts.is_finite() {
            return Err("Invalid oscilloscope trigger".into());
        }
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

    /// Next two screens of evenly spaced sample ticks, including the last endpoint.
    ///
    /// # Errors
    /// Rejects invalid settings and batches extending past the simulator clock.
    pub fn ticks(&self, last_ps: Option<u64>) -> Result<Vec<u64>, String> {
        self.validate()?;
        let step = picoseconds(self.seconds_per_div / f64::from(STEPS_PER_DIV))?;
        let start = last_ps.map_or(0, |tick| tick.saturating_add(step));
        if start > LAST_TICK - u64::from(BATCH_STEPS) * step {
            return Err("Oscilloscope capture exceeds the simulation clock".into());
        }
        Ok((0..=BATCH_STEPS)
            .map(|i| start + u64::from(i) * step)
            .collect())
    }
}
