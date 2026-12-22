//! Swept spectrum and tracking receiver inspired by the [DSA815-TG](https://int.rigol.com/Public/Uploads/uploadfile/files/ftp/DSA/%E6%89%8B%E5%86%8C/DSA800%28E%29/EN/DSA800%28E%29_DataSheet_EN.pdf).
//!
//! A 1024-sample real FFT supplies calibrated RMS bins. RBW sets the sample
//! interval, and narrower VBW smooths power across successive scans. The
//! ideal input pad is compensated when reporting power. This simulation
//! omits conversion noise, mixer distortion and physical filter skirts.

use serde::{Deserialize, Serialize};
use tiara_simulation::{
    fourier::transform,
    instrument::{Connection, DcDrive, DcElement, Frame, LAST_TICK, Port, Sample},
};

mod tracking;

const SAMPLES: u32 = 1024;
const POINTS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Detector {
    Sample,
    Peak,
    Rms,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TraceMode {
    Live,
    MaxHold,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Settings {
    pub start_hz: f64,
    pub stop_hz: f64,
    pub reference_dbm: f64,
    pub attenuation_db: f64,
    pub rbw_hz: f64,
    pub vbw_hz: f64,
    pub impedance_ohms: f64,
    pub detector: Detector,
    pub trace: TraceMode,
    pub markers_hz: [f64; 2],
    pub tracking: bool,
    pub tracking_dbm: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            start_hz: 0.0,
            stop_hz: 2e6,
            reference_dbm: 0.0,
            attenuation_db: 0.0,
            rbw_hz: 5000.0,
            vbw_hz: 5000.0,
            impedance_ohms: 50.0,
            detector: Detector::Peak,
            trace: TraceMode::Live,
            markers_hz: [1e6, 1.1e6],
            tracking: false,
            tracking_dbm: -10.0,
        }
    }
}

impl Settings {
    /// # Errors
    /// Requires a valid display span and sufficient FFT sampling bandwidth.
    pub fn validate(&self) -> Result<(), String> {
        if !(0.0..=1.5e9).contains(&self.start_hz)
            || !(self.start_hz..=1.5e9).contains(&self.stop_hz)
            || self.stop_hz <= self.start_hz
            || self.markers_hz.iter().any(|hz| !(0.0..=1.5e9).contains(hz))
        {
            return Err("Invalid spectrum frequencies".into());
        }
        if !(-200.0..=100.0).contains(&self.reference_dbm)
            || !(0.0..=60.0).contains(&self.attenuation_db)
            || !(1.0..=1e6).contains(&self.impedance_ohms)
            || !(-20.0..=0.0).contains(&self.tracking_dbm)
        {
            return Err("Invalid receiver levels or impedance".into());
        }
        if !(1.0..=1e8).contains(&self.rbw_hz) || !(1.0..=1e8).contains(&self.vbw_hz) {
            return Err("Invalid spectrum bandwidth".into());
        }
        if self.tracking && self.start_hz <= 0.0 {
            return Err("Tracking requires a positive start frequency".into());
        }
        let minimum = self.stop_hz / f64::from(SAMPLES / 2);
        if !self.tracking && self.rbw_hz < minimum {
            return Err(format!(
                "Increase RBW to at least {minimum} Hz for this stop frequency"
            ));
        }
        Ok(())
    }

    // Both acquisition and display use this interval, so a held bin or video
    // filter state always refers to the same group of FFT frequencies.
    fn sample_interval_ps(self) -> u64 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let ticks = (1e12 / (self.rbw_hz * f64::from(SAMPLES))).floor() as u64;
        ticks
    }

    /// # Errors
    /// Refuses tracking mode, invalid settings or a window beyond the clock.
    pub fn ticks(&self, last_ps: Option<u64>) -> Result<Vec<u64>, String> {
        self.validate()?;
        if self.tracking {
            return Err("Tracking requires an AC sweep".into());
        }
        let dt = self.sample_interval_ps();
        let first = last_ps.map_or(0, |t| t.saturating_add(dt));
        if first > LAST_TICK - dt * u64::from(SAMPLES - 1) {
            return Err("Spectrum window exceeds the simulation clock".into());
        }
        Ok((0..SAMPLES).map(|i| first + dt * u64::from(i)).collect())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bin {
    pub frequency_hz: f64,
    /// Zero power has no finite logarithm.
    pub dbm: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trace {
    pub bins: Vec<Bin>,
    pub resolution_hz: f64,
    pub peak: Bin,
    pub markers: [Bin; 2],
    pub delta_hz: f64,
    pub delta_db: Option<f64>,
}

impl Trace {
    fn place_markers(&mut self, frequencies: [f64; 2]) {
        self.markers = frequencies.map(|hz| {
            self.bins
                .iter()
                .copied()
                .min_by(|a, b| {
                    (a.frequency_hz - hz)
                        .abs()
                        .total_cmp(&(b.frequency_hz - hz).abs())
                })
                .unwrap_or(self.peak)
        });
        let [a, b] = self.markers;
        self.delta_hz = b.frequency_hz - a.frequency_hz;
        self.delta_db = b.dbm.zip(a.dbm).map(|(b, a)| b - a);
    }
}

#[derive(Debug, Clone)]
pub struct Analyzer {
    connection: Connection,
    settings: Settings,
    last_ps: Option<u64>,
    trace: Option<Trace>,
    video: Vec<f64>,
}

impl Analyzer {
    /// # Errors
    /// The receiver needs a terminal pair. Either lead may be disconnected.
    pub fn new(connection: Connection) -> Result<Self, String> {
        if !matches!(connection.port(), Port::Terminals(_)) {
            return Err("Spectrum receiver needs two terminals".into());
        }
        Ok(Self {
            connection,
            settings: Settings::default(),
            last_ps: None,
            trace: None,
            video: Vec::new(),
        })
    }

    #[must_use]
    pub const fn connection(&self) -> &Connection {
        &self.connection
    }

    /// # Errors
    /// Only a new terminal pair on this same receiver can replace its input.
    pub fn reconnect(&mut self, connection: Connection) -> Result<(), String> {
        if self.connection.channel() != connection.channel() {
            return Err("Foreign receiver port".into());
        }
        self.connection = Self::new(connection)?.connection;
        self.reset();
        Ok(())
    }
    #[must_use]
    pub const fn settings(&self) -> Settings {
        self.settings
    }
    #[must_use]
    pub const fn trace(&self) -> Option<&Trace> {
        self.trace.as_ref()
    }

    pub fn reset(&mut self) {
        self.last_ps = None;
        self.trace = None;
        self.video.clear();
    }

    /// # Errors
    /// Refuses invalid settings. Moving markers preserves a held spectrum.
    pub fn configure(&mut self, settings: Settings) -> Result<(), String> {
        settings.validate()?;
        let display = Settings {
            markers_hz: settings.markers_hz,
            reference_dbm: settings.reference_dbm,
            ..self.settings
        };
        if settings != display {
            self.trace = None;
            self.video.clear();
        } else if let Some(trace) = &mut self.trace {
            trace.place_markers(settings.markers_hz);
        }
        self.settings = settings;
        Ok(())
    }

    #[must_use]
    pub fn input_load(&self) -> Option<DcDrive> {
        (!self.settings.tracking
            && matches!(self.connection.port(), Port::Terminals([Some(_), Some(_)])))
        .then(|| DcDrive {
            connection: self.connection.clone(),
            element: DcElement::Ohms(self.settings.impedance_ohms),
        })
    }

    /// # Errors
    /// Requires a complete FFT window at the spacing of [`Settings::ticks`].
    pub fn update(&mut self, frames: &[Frame]) -> Result<(), String> {
        if self.input_load().is_none() || frames.len() != SAMPLES as usize {
            return Err("Connect the receiver and acquire 1024 voltage samples".into());
        }
        let first = frames[0].at_ps();
        let dt = self.settings.sample_interval_ps();
        if self.last_ps.is_some_and(|last| last >= first)
            || frames
                .windows(2)
                .any(|p| p[1].at_ps().checked_sub(p[0].at_ps()) != Some(dt))
        {
            return Err(format!(
                "Spectrum samples must advance by {dt} ps at this RBW"
            ));
        }
        #[allow(clippy::cast_precision_loss)]
        let duration = dt as f64 * f64::from(SAMPLES) / 1e12;
        if self.settings.stop_hz > f64::from(SAMPLES / 2) / duration {
            return Err("Spectrum extends beyond Nyquist".into());
        }
        let mut volts = Vec::with_capacity(frames.len());
        for frame in frames {
            volts.push(match frame.sample(self.connection.channel()) {
                Some(Sample::Volts(v)) => v,
                Some(Sample::Terminal(pair)) => pair.volts,
                _ => return Err("Missing spectrum voltage".into()),
            });
        }
        let transformed = transform(&volts, 0.0, duration, false)?;
        let points = transformed
            .harmonics
            .iter()
            .filter(|bin| (self.settings.start_hz..=self.settings.stop_hz).contains(&bin.frequency))
            .map(|bin| (bin.frequency, bin.rms))
            .collect::<Vec<_>>();
        self.publish(&points, duration.recip())?;
        self.last_ps = frames.last().map(Frame::at_ps);
        Ok(())
    }

    /// A receiver bucket is one display point. Peak preserves the strongest
    /// bin's actual frequency. RMS and sample use the center bin frequency.
    fn publish(&mut self, points: &[(f64, f64)], resolution_hz: f64) -> Result<(), String> {
        let settings = self.settings;
        let stride = points.len().div_ceil(POINTS).max(1);
        let mut video = Vec::new();
        let mut bins = Vec::new();
        let alpha = (settings.vbw_hz / settings.rbw_hz).min(1.0);
        let pad = 10.0_f64.powf(-settings.attenuation_db / 20.0);
        for (i, bucket) in points.chunks(stride).enumerate() {
            let middle = bucket[bucket.len() / 2];
            let (frequency_hz, rms) = match settings.detector {
                Detector::Sample => middle,
                Detector::Peak => bucket
                    .iter()
                    .copied()
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .unwrap_or(middle),
                Detector::Rms => {
                    let total = bucket.iter().fold(0.0_f64, |sum, point| sum.hypot(point.1));
                    let count = u32::try_from(bucket.len()).map_err(|why| why.to_string())?;
                    (middle.0, total / f64::from(count).sqrt())
                }
            };
            let measured = rms * pad;
            let filtered = self.video.get(i).map_or(measured, |prev| {
                (measured * alpha.sqrt()).hypot(prev * (1.0 - alpha).sqrt())
            });
            if !filtered.is_finite() {
                return Err("Invalid spectrum power".into());
            }
            video.push(filtered);
            let dbm = (filtered > 0.0).then(|| {
                let calibration = (-10.0_f64).mul_add(
                    settings.impedance_ohms.log10(),
                    settings.attenuation_db + 30.0,
                );
                20.0_f64.mul_add(filtered.log10(), calibration)
            });
            let bin = Bin { frequency_hz, dbm };
            let held = self
                .trace
                .as_ref()
                .and_then(|trace| trace.bins.get(i))
                .filter(|old| settings.trace == TraceMode::MaxHold && old.dbm > dbm);
            bins.push(held.copied().unwrap_or(bin));
        }
        let peak = bins
            .iter()
            .copied()
            .max_by(|a, b| {
                a.dbm
                    .unwrap_or(f64::NEG_INFINITY)
                    .total_cmp(&b.dbm.unwrap_or(f64::NEG_INFINITY))
            })
            .ok_or("No FFT bin within the requested span")?;
        let mut trace = Trace {
            bins,
            resolution_hz,
            peak,
            markers: [peak; 2],
            delta_hz: 0.0,
            delta_db: None,
        };
        trace.place_markers(settings.markers_hz);
        self.trace = Some(trace);
        self.video = video;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
