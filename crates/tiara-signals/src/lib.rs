//! Signal and chart types shared by the circuit, instruments and file adapters.
#![forbid(unsafe_code)]

pub mod axis;
pub mod noise;
pub mod pulse_level;
pub use pulse_level::PulseLevel;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PulsePoint {
    pub moment: f64,
    pub level: PulseLevel,
}

impl Default for PulsePoint {
    fn default() -> Self {
        Self {
            moment: 0.0,
            level: PulseLevel::Low,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PulseSequence {
    points: Vec<PulsePoint>,
    repeat_from: usize,
}

impl Default for PulseSequence {
    fn default() -> Self {
        Self {
            points: vec![PulsePoint::default()],
            repeat_from: 0,
        }
    }
}

impl PulseSequence {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            points: Vec::new(),
            repeat_from: 0,
        }
    }

    #[must_use]
    pub fn points(&self) -> &[PulsePoint] {
        &self.points
    }

    pub fn points_mut(&mut self) -> &mut [PulsePoint] {
        &mut self.points
    }

    #[must_use]
    pub const fn repeat_from(&self) -> usize {
        self.repeat_from
    }

    pub const fn set_repeat_from(&mut self, repeat_from: usize) {
        self.repeat_from = repeat_from;
    }

    pub fn push(&mut self, point: PulsePoint) {
        self.points.push(point);
    }

    pub fn append_default(&mut self) {
        self.points.push(PulsePoint::default());
    }

    pub fn remove_last(&mut self) -> bool {
        if self.points.len() <= 1 {
            return false;
        }

        self.points.pop();
        true
    }

    pub fn reset_points(&mut self) {
        self.points.clear();
        self.points.push(PulsePoint::default());
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DsgChannelDefinition {
    pub name: String,
    pub points: Vec<PulsePoint>,
}

impl DsgChannelDefinition {
    #[must_use]
    pub fn new(name: impl Into<String>, points: Vec<PulsePoint>) -> Self {
        Self {
            name: name.into(),
            points,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DsgDefinition {
    pub period: f64,
    pub length: u32,
    pub channels: Vec<DsgChannelDefinition>,
}

/// Packed generator output, with two bits per channel, channel zero first.
#[derive(Debug, Clone, PartialEq)]
pub struct GeneratorSamples {
    pub period: f64,
    pub words: Vec<u32>,
}

/// The audio output assigned to a speaker by its saved I/O state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SpeakerChannel {
    Mono,
    Left,
    Right,
}
