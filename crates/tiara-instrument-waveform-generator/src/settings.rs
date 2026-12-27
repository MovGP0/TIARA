use crate::{
    Burst, BurstKind, CounterSettings, Coupling, Harmonics, Modulation, Sum, Sweep, SyncOutput,
    Track,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Shape {
    Sine,
    Square,
    Pulse,
    Ramp,
    Arbitrary,
    Noise,
    Harmonic,
    Dc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Continuous,
    Sweep,
    Burst,
    Modulation,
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
    /// Time between the 10% and 90% crossings, in either direction.
    #[serde(default = "edge_time")]
    pub rise_seconds: f64,
    #[serde(default = "edge_time")]
    pub fall_seconds: f64,
    /// Active only for an arbitrary shape. None selects frequency playback.
    #[serde(default)]
    pub sample_rate_hz: Option<f64>,
    #[serde(default = "seed")]
    pub noise_seed: u32,
    #[serde(default)]
    pub harmonics: Harmonics,
    pub load_ohms: Option<f64>,
    pub mode: Mode,
    #[serde(default)]
    pub modulation: Modulation,
    #[serde(default)]
    pub sum: Sum,
    pub stop_hz: f64,
    pub sweep_seconds: f64,
    #[serde(default)]
    pub sweep: Sweep,
    pub burst_cycles: u32,
    pub burst_period_seconds: f64,
    #[serde(default)]
    pub burst: Burst,
    /// One cycle of normalized points. The end wraps to the first point.
    pub samples: Vec<f64>,
}

const fn edge_time() -> f64 {
    10e-9
}

const fn seed() -> u32 {
    1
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
            rise_seconds: edge_time(),
            fall_seconds: edge_time(),
            sample_rate_hz: None,
            noise_seed: seed(),
            harmonics: Harmonics::default(),
            load_ohms: None,
            mode: Mode::Continuous,
            modulation: Modulation::default(),
            sum: Sum::default(),
            stop_hz: 2000.0,
            sweep_seconds: 1.0,
            sweep: Sweep::default(),
            burst_cycles: 1,
            burst_period_seconds: 0.01,
            burst: Burst::default(),
            samples: vec![0.0, 0.5, 1.0, 0.5, 0.0, -0.5, -1.0, -0.5],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub channels: [Channel; 2],
    #[serde(default)]
    pub coupling: Coupling,
    #[serde(default)]
    pub track: Track,
    #[serde(default)]
    pub counter: CounterSettings,
    #[serde(default, rename = "syncOutputs")]
    pub sync_outputs: [SyncOutput; 2],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            channels: [
                Channel::default(),
                Channel {
                    noise_seed: 2,
                    ..Channel::default()
                },
            ],
            coupling: Coupling::default(),
            track: Track::Off,
            counter: CounterSettings::default(),
            sync_outputs: [SyncOutput::default(); 2],
        }
    }
}

impl Settings {
    /// # Errors
    /// Rejects invalid settings on either channel, even while disabled.
    pub fn validate(&self) -> Result<(), String> {
        for (i, channel) in self.channels.iter().enumerate() {
            channel
                .validate()
                .map_err(|why| format!("Generator CH{}: {why}", i + 1))?;
            self.sync_outputs[i]
                .validate(channel)
                .map_err(|why| format!("Generator CH{}: {why}", i + 1))?;
        }
        self.counter.validate()?;
        self.validate_pair()
    }
}

impl Shape {
    pub(crate) const fn limit_hz(self) -> f64 {
        match self {
            Self::Sine | Self::Square | Self::Dc | Self::Noise => 25e6,
            Self::Ramp => 500e3,
            Self::Pulse => 15e6,
            Self::Arbitrary | Self::Harmonic => 10e6,
        }
    }
}

impl Channel {
    pub(crate) fn timing_changed(&self, old: &Self) -> bool {
        if self.shape != old.shape
            || self.mode != old.mode
            || self.fundamental_hz() != old.fundamental_hz()
            || self.point_rate() != old.point_rate()
            || self.shape == Shape::Noise && self.noise_seed != old.noise_seed
        {
            return true;
        }
        match self.mode {
            Mode::Continuous => false,
            Mode::Sweep => {
                self.sweep_seconds.to_bits() != old.sweep_seconds.to_bits()
                    || self.stop_hz.to_bits() != old.stop_hz.to_bits()
                    || self.sweep != old.sweep
            }
            Mode::Burst => {
                self.burst_period_seconds.to_bits() != old.burst_period_seconds.to_bits()
                    || self.burst_cycles != old.burst_cycles
                    || self.burst.timing_changed(old.burst)
            }
            Mode::Modulation => self.modulation.timing_changed(&old.modulation),
        }
    }
    #[must_use]
    pub const fn point_rate(&self) -> Option<f64> {
        if matches!(self.shape, Shape::Arbitrary) {
            self.sample_rate_hz
        } else {
            None
        }
    }

    /// Repetition rate of the programmed carrier before sweep or burst.
    #[must_use]
    pub fn fundamental_hz(&self) -> Option<f64> {
        match self.shape {
            Shape::Dc | Shape::Noise => None,
            _ => Some(
                self.point_rate()
                    .map_or(self.frequency_hz, |rate| rate / self.point_count()),
            ),
        }
    }

    #[allow(clippy::cast_precision_loss)]
    pub(crate) const fn point_count(&self) -> f64 {
        // The largest editable arbitrary waveform has 16,384 points.
        self.samples.len() as f64
    }

    pub(crate) fn max_hz(&self) -> f64 {
        if self.mode == Mode::Sweep {
            self.frequency_hz.max(self.stop_hz)
        } else if self.mode == Mode::Modulation {
            self.modulation.highest_carrier(self.frequency_hz)
        } else {
            self.fundamental_hz().unwrap_or_default()
        }
    }

    pub(crate) fn validate(&self) -> Result<(), &'static str> {
        let limit = self.shape.limit_hz();
        if !(1e-6..=limit).contains(&self.frequency_hz)
            || !(1e-6..=25e6).contains(&self.stop_hz)
            || self.mode == Mode::Sweep && self.stop_hz > limit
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
        self.validate_pulse()?;
        self.modulation.validate(self)?;
        self.sum.validate(self)?;
        self.harmonics
            .validate((self.shape == Shape::Harmonic).then_some(self.frequency_hz))?;
        if matches!(self.shape, Shape::Dc | Shape::Harmonic) && self.mode != Mode::Continuous {
            return Err("DC and harmonic outputs require continuous mode");
        }
        if self.shape == Shape::Noise
            && self.mode != Mode::Continuous
            && !(self.mode == Mode::Burst && self.burst.kind == BurstKind::Gated)
        {
            return Err("Noise requires continuous mode or a gated burst");
        }
        if self.point_rate().is_some() && self.mode != Mode::Continuous {
            return Err("Point-clocked output requires continuous mode");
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
        self.validate_sweep()?;
        self.validate_burst()?;
        if self
            .sample_rate_hz
            .is_some_and(|fs| !(1e-6..=60e6).contains(&fs))
        {
            return Err("Use an arbitrary sample rate from 1 µSa/s to 60 MSa/s");
        }
        if !(8..=16384).contains(&self.samples.len())
            || !self.samples.iter().all(|v| (-1.0..=1.0).contains(v))
        {
            return Err("Enter 8 to 16384 arbitrary samples between -1 and 1");
        }
        if self.shape == Shape::Arbitrary
            && self.sample_rate_hz.is_none()
            && self.samples.len() > 8192
        {
            return Err(
                "Frequency mode supports at most 8192 points. Select sample rate for longer tables",
            );
        }
        Ok(())
    }
}
