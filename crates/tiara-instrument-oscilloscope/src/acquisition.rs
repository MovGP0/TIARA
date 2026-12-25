use crate::{Channel, Settings, capture::seconds};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::f64::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Coupling {
    #[default]
    Dc,
    Ac,
    Ground,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Unit {
    #[default]
    V,
    A,
    W,
    U,
}

/// An inline UTF-8 label keeps preferences bounded and copyable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Label([u8; 32]);

impl Serialize for Label {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let text = std::str::from_utf8(&self.0).map_err(serde::ser::Error::custom)?;
        serializer.serialize_str(text.trim_end_matches('\0'))
    }
}
impl<'de> Deserialize<'de> for Label {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let mut label = Self::default();
        if text.len() > label.0.len() || text.chars().any(char::is_control) {
            return Err(serde::de::Error::custom(
                "Use a channel label up to 32 UTF-8 bytes with no controls",
            ));
        }
        label.0[..text.len()].copy_from_slice(text.as_bytes());
        Ok(label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AcquisitionMode {
    #[default]
    Normal,
    Peak,
    Average,
    Segments,
    Roll,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Acquisition {
    pub mode: AcquisitionMode,
    /// Number of points including both endpoints. Zero selects automatic depth.
    pub depth: u32,
    pub averages: u32,
    pub frame_limit: u32,
    pub interval_seconds: f64,
    pub timeout_seconds: f64,
}
impl Default for Acquisition {
    fn default() -> Self {
        Self {
            mode: AcquisitionMode::Normal,
            depth: 0,
            averages: 16,
            frame_limit: 16,
            interval_seconds: 0.0,
            timeout_seconds: 1.0,
        }
    }
}
impl Acquisition {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.depth != 0 && !(16..=32_768).contains(&self.depth) {
            return Err("Use Auto or a record depth from 16 to 32768 points".into());
        }
        if !(2..=65_536).contains(&self.averages) || !self.averages.is_power_of_two() {
            return Err("Average count must be a power of two from 2 to 65536".into());
        }
        if !(1..=1024).contains(&self.frame_limit)
            || !(0.0..=9000.0).contains(&self.interval_seconds)
            || !(0.0..=9000.0).contains(&self.timeout_seconds)
        {
            return Err("Invalid frame count, interval or timeout".into());
        }
        Ok(())
    }
    pub(crate) const fn requested_intervals(self) -> u32 {
        if self.depth == 0 { 500 } else { self.depth - 1 }
    }
    pub(crate) const fn max_intervals(self) -> u32 {
        if self.depth == 0 && !matches!(self.mode, AcquisitionMode::Peak | AcquisitionMode::Roll) {
            4096
        } else {
            self.requested_intervals()
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Filter {
    dc: f64,
    low: f64,
}

impl Filter {
    // RC approximation with a matched exponential time constant. AC initializes
    // to the first value, so attaching to a DC node does not create a pulse.
    fn apply(&mut self, c: Channel, raw: f64, dt: Option<f64>) -> Result<f64, String> {
        let mut x = raw;
        if c.coupling == Coupling::Ac {
            self.dc = dt.map_or(raw, |t| (-TAU * 10.0 * t).exp().mul_add(self.dc - raw, raw));
            x -= self.dc;
        }
        if c.bandwidth_limit {
            self.low = dt.map_or(x, |t| (-TAU * 20e6 * t).exp().mul_add(self.low - x, x));
            x = self.low;
        }
        let gain = if c.inverted {
            -c.probe_ratio
        } else {
            c.probe_ratio
        };
        let y = if c.coupling == Coupling::Ground {
            0.0
        } else {
            x.mul_add(gain, c.bias)
        };
        if !y.is_finite() {
            return Err("Oscilloscope input exceeds the probe conversion range".into());
        }
        Ok(y)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Row {
    pub tick: u64,
    pub raw: [f64; 4],
    pub value: [f64; 4],
    pub min: [f64; 4],
    pub max: [f64; 4],
}
impl Row {
    pub fn include(&mut self, values: [f64; 4]) {
        for (i, x) in values.into_iter().enumerate() {
            self.min[i] = self.min[i].min(x);
            self.max[i] = self.max[i].max(x);
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct FrontEnd {
    filters: [Filter; 4],
    delay: VecDeque<Row>,
    previous: Option<u64>,
    emitted: Option<u64>,
}

impl FrontEnd {
    // Positive skew advances a delayed probe. Keep only the common time
    // domain. The output grid is always a subset of actual acquisition ticks.
    pub fn push(
        &mut self,
        settings: &Settings,
        active: [bool; 4],
        tick: u64,
        raw: [f64; 4],
    ) -> Result<Option<Row>, String> {
        let dt = self.previous.map(|p| seconds(tick - p));
        let mut value = [0.0; 4];
        let mut shifts = [0_i64; 4];
        for i in 0..4 {
            if active[i] {
                let c = settings.channels[i];
                value[i] = self.filters[i].apply(c, raw[i], dt)?;
                #[allow(clippy::cast_possible_truncation)]
                let shift = (1000.0 * c.skew_ns).round() as i64;
                shifts[i] = shift;
            }
        }
        self.previous = Some(tick);
        let row = Row {
            tick,
            raw,
            value,
            min: value,
            max: value,
        };
        if shifts == [0; 4] {
            return Ok(Some(row));
        }
        self.delay.push_back(row);
        let lead = shifts.into_iter().max().unwrap_or(0).max(0).unsigned_abs();
        let lag = shifts.into_iter().min().unwrap_or(0).min(0).unsigned_abs();
        let Some(until) = tick.checked_sub(lead) else {
            return Ok(None);
        };
        let end = self.delay.partition_point(|r| r.tick <= until);
        if end == 0 {
            return Ok(None);
        }
        let mut output = self.delay[end - 1];
        if self.emitted.is_some_and(|p| p >= output.tick) {
            return Ok(None);
        }
        let Some(earliest) = output.tick.checked_sub(lag) else {
            return Ok(None);
        };
        while self.delay.get(1).is_some_and(|r| r.tick <= earliest) {
            self.delay.pop_front();
        }
        if self.delay[0].tick > earliest {
            return Ok(None);
        }
        for (i, shift) in shifts.into_iter().enumerate() {
            let t = output.tick.saturating_add_signed(shift);
            let j = self.delay.partition_point(|r| r.tick < t);
            let b = self.delay[j];
            if b.tick == t {
                output.value[i] = b.value[i];
            } else {
                let a = self.delay[j - 1];
                let fraction = seconds(t - a.tick) / seconds(b.tick - a.tick);
                output.value[i] = (b.value[i] - a.value[i]).mul_add(fraction, a.value[i]);
            }
        }
        output.min = output.value;
        output.max = output.value;
        self.emitted = Some(output.tick);
        Ok(Some(output))
    }
}
