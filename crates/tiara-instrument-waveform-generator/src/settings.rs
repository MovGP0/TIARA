use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Shape {
    Sine,
    Square,
    Pulse,
    Ramp,
    Arbitrary,
    Dc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Continuous,
    Sweep,
    Burst,
}

/// Requested voltage across the specified load. A missing load means high Z.
/// Output enable belongs to the running instrument, never saved preferences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Channel {
    pub shape: Shape,
    pub frequency_hz: f64,
    pub amplitude_vpp: f64,
    pub offset_volts: f64,
    pub phase_degrees: f64,
    /// High fraction on square and pulse, rising fraction on ramp.
    pub duty_percent: f64,
    pub load_ohms: Option<f64>,
    pub mode: Mode,
    pub stop_hz: f64,
    pub sweep_seconds: f64,
    pub burst_cycles: u32,
    pub burst_period_seconds: f64,
    /// One cycle of normalized points. The end wraps to the first point.
    pub samples: Vec<f64>,
}

impl Default for Channel {
    fn default() -> Self {
        Self {
            shape: Shape::Sine,
            frequency_hz: 1000.0,
            amplitude_vpp: 1.0,
            offset_volts: 0.0,
            phase_degrees: 0.0,
            duty_percent: 50.0,
            load_ohms: None,
            mode: Mode::Continuous,
            stop_hz: 2000.0,
            sweep_seconds: 1.0,
            burst_cycles: 1,
            burst_period_seconds: 0.01,
            samples: vec![0.0, 0.5, 1.0, 0.5, 0.0, -0.5, -1.0, -0.5],
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub channels: [Channel; 2],
}

impl Settings {
    /// # Errors
    /// Rejects invalid settings on either channel, even while disabled.
    pub fn validate(&self) -> Result<(), String> {
        for (i, channel) in self.channels.iter().enumerate() {
            channel
                .validate()
                .map_err(|why| format!("Generator CH{}: {why}", i + 1))?;
        }
        Ok(())
    }
}

impl Channel {
    pub(crate) fn max_hz(&self) -> f64 {
        if self.mode == Mode::Sweep {
            self.frequency_hz.max(self.stop_hz)
        } else {
            self.frequency_hz
        }
    }

    fn validate(&self) -> Result<(), &'static str> {
        let limit = match self.shape {
            Shape::Sine | Shape::Square | Shape::Dc => 25e6,
            Shape::Ramp => 500e3,
            Shape::Pulse => 15e6,
            Shape::Arbitrary => 10e6,
        };
        if !(1e-6..=limit).contains(&self.frequency_hz)
            || !(1e-6..=25e6).contains(&self.stop_hz)
            || self.max_hz() > limit
        {
            return Err("Frequency outside waveform limits");
        }
        if !(0.0..=20.0).contains(&self.amplitude_vpp)
            || !(-10.0..=10.0).contains(&self.offset_volts)
            || !(-360.0..=360.0).contains(&self.phase_degrees)
            || self
                .load_ohms
                .is_some_and(|r| !(1.0..=10_000.0).contains(&r))
        {
            return Err("Invalid amplitude, offset, phase or load");
        }
        let duty_range = match self.shape {
            Shape::Square => 0.01..=99.99,
            Shape::Pulse => 0.001..=99.999,
            _ => 0.0..=100.0,
        };
        if !duty_range.contains(&self.duty_percent) {
            return Err("Invalid duty or symmetry");
        }
        if self.shape == Shape::Pulse
            && self.duty_percent.min(100.0 - self.duty_percent) < 16e-9 * self.frequency_hz * 100.0
        {
            return Err("Pulse high and low intervals must each be at least 16 ns");
        }
        if self.shape == Shape::Dc && self.mode != Mode::Continuous {
            return Err("DC output only supports continuous mode");
        }
        if self.mode == Mode::Sweep && self.shape == Shape::Pulse {
            return Err("A pulse cannot be swept");
        }
        if !(1e-3..=500.0).contains(&self.sweep_seconds)
            || !(1..=1_000_000).contains(&self.burst_cycles)
            || !(1e-6..=500.0).contains(&self.burst_period_seconds)
        {
            return Err("Invalid sweep time, burst length or period");
        }
        if self.mode == Mode::Burst
            && self.burst_period_seconds < f64::from(self.burst_cycles) / self.frequency_hz + 1e-6
        {
            return Err("Burst period must allow at least 1 µs after the last cycle");
        }
        if !(8..=4096).contains(&self.samples.len())
            || !self.samples.iter().all(|v| (-1.0..=1.0).contains(v))
        {
            return Err("Enter 8 to 4096 arbitrary samples between -1 and 1");
        }
        Ok(())
    }
}
