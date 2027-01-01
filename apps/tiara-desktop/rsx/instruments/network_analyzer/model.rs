use super::limits::Limits;
use serde::{Deserialize, Serialize, de::IgnoredAny};
#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Format {
    Magnitude,
    Phase,
    Unwrapped,
    Delay,
    Swr,
    Polar,
    Smith,
    Bode,
}
#[derive(Deserialize)]
pub(super) struct Matching {
    pub(super) swr: Option<f64>,
    pub(super) impedance: Option<[f64; 2]>,
    pub(super) admittance: Option<[f64; 2]>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Point {
    pub(super) frequency_hz: f64,
    pub(super) real: f64,
    pub(super) imaginary: f64,
    pub(super) magnitude: f64,
    pub(super) db: Option<f64>,
    pub(super) phase_degrees: Option<f64>,
    pub(super) unwrapped_degrees: Option<f64>,
    pub(super) delay_seconds: Option<f64>,
    pub(super) aperture_hz: Option<f64>,
    pub(super) band: Option<usize>,
    pub(super) matching: Option<Matching>,
}
#[derive(Deserialize)]
pub(super) struct Sweep {
    pub(super) points: Vec<Point>,
    pub(super) markers: [Option<Point>; 2],
    pub(super) calibrated: bool,
}
#[derive(Deserialize)]
pub(super) struct Violation {
    pub(super) axis: Format,
    pub(super) index: usize,
}
#[derive(Deserialize)]
pub(super) struct LimitStatus {
    pub(super) config: Limits,
    pub(super) status: String,
    pub(super) checked: usize,
    pub(super) violations: Vec<Violation>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Settings {
    pub(super) start_hz: f64,
    pub(super) stop_hz: f64,
    pub(super) points: f64,
    pub(super) aperture: Option<u32>,
    #[serde(default)]
    pub(super) segments: Vec<Band>,
    pub(super) markers_hz: [f64; 2],
    pub(super) parameter: String,
    pub(super) format: Format,
    pub(super) reference_ohms: f64,
    pub(super) reference_marker: Option<u8>,
    pub(super) fixture: Option<bool>,
    pub(super) logarithmic: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum MarkerMode {
    Normal,
    Fixed(IgnoredAny),
    Tracking(IgnoredAny),
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum MemoryView {
    #[default]
    Data,
    Memory,
    Both,
}

impl Format {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Magnitude => "magnitude",
            Self::Phase => "phase",
            Self::Unwrapped => "unwrapped",
            Self::Delay => "delay",
            Self::Swr => "swr",
            Self::Polar => "polar",
            Self::Smith => "smith",
            Self::Bode => "bode",
        }
    }
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Extension {
    pub(super) enabled: bool,
    pub(super) delay_seconds: f64,
    pub(super) loss_db: f64,
}

#[derive(Deserialize)]
pub(super) struct Processing {
    pub(super) memory: Option<Vec<Point>>,
    pub(super) math: String,
    pub(super) extensions: [Extension; 2],
}

#[derive(Deserialize, Default)]
pub(super) struct Calibration {
    pub(super) active: Option<String>,
    pub(super) standards: [Vec<String>; 2],
}

#[derive(Default, Deserialize)]
pub(super) struct Panel {
    pub(super) trace: Option<Sweep>,
    pub(super) limits: Option<LimitStatus>,
    pub(super) processing: Option<Processing>,
    pub(super) markers: Option<[MarkerMode; 2]>,
    #[serde(default)]
    pub(super) calibration: Calibration,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Band {
    pub(super) enabled: bool,
    pub(super) start_hz: f64,
    pub(super) stop_hz: f64,
    pub(super) points: f64,
}

impl Settings {
    pub(super) const fn span(&self) -> Band {
        Band {
            enabled: true,
            start_hz: self.start_hz,
            stop_hz: self.stop_hz,
            points: self.points,
        }
    }

    pub(super) fn bounds(&self) -> Band {
        self.segments
            .iter()
            .copied()
            .filter(|segment| segment.enabled)
            .reduce(|first, next| Band {
                stop_hz: next.stop_hz,
                points: first.points + next.points,
                ..first
            })
            .unwrap_or_else(|| self.span())
    }
}
