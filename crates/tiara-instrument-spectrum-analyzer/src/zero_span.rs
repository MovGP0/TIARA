//! A fixed-frequency receiver. Each group of eight uniformly spaced samples
//! fits the selected carrier and a DC term. The trigger sees the fitted RMS
//! envelope before the display detector reduces it to at most 256 points.

use super::{Connection, Detector, Frame, LAST_TICK, POINTS, SAMPLES, Sample};
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_1_SQRT_2, TAU};

const GROUP: u32 = 8;
const MAX_GROUPS: u32 = 131_072;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ZeroSpan {
    pub center_hz: f64,
    pub sweep_seconds: f64,
    pub detector: Detector,
    /// Free run when absent.
    pub video_dbm: Option<f64>,
    pub markers_seconds: [f64; 2],
}

impl ZeroSpan {
    /// # Errors
    /// Rejects unsupported trigger/detector pairs and sweeps outside the
    /// simulated receiver's time and sample budget.
    pub fn validate(self) -> Result<(), String> {
        if !(1.0..=1.5e9).contains(&self.center_hz)
            || !(20e-6..=7500.0).contains(&self.sweep_seconds)
            || self
                .markers_seconds
                .iter()
                .any(|time| !(0.0..=self.sweep_seconds).contains(time))
        {
            return Err("Check zero-span center, sweep time and time markers".into());
        }
        if let Some(level) = self.video_dbm {
            if !(-300.0..=50.0).contains(&level) {
                return Err("Video trigger must be between -300 and 50 dBm".into());
            }
            if matches!(self.detector, Detector::Rms | Detector::VoltageAverage) {
                return Err("Video trigger is unavailable for RMS and voltage average".into());
            }
        }
        if !(2.0..=f64::from(MAX_GROUPS)).contains(&(self.center_hz * self.sweep_seconds)) {
            return Err("Choose a sweep containing 2 to 131072 carrier cycles".into());
        }
        Ok(())
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn groups(self) -> u32 {
        (self.center_hz * self.sweep_seconds).ceil() as u32
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn step_ps(self) -> u64 {
        (self.sweep_seconds * 1e12 / f64::from(self.groups() * GROUP)).round() as u64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvelopePoint {
    pub seconds: f64,
    pub dbm: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeSweep {
    pub start_ps: u64,
    pub duration_seconds: f64,
    pub points: Vec<EnvelopePoint>,
    pub markers: [EnvelopePoint; 2],
}

impl TimeSweep {
    fn place_markers(&mut self, times: [f64; 2]) {
        self.markers = times.map(|target| {
            self.points
                .iter()
                .min_by(|a, b| {
                    (a.seconds - target)
                        .abs()
                        .total_cmp(&(b.seconds - target).abs())
                })
                .copied()
                .unwrap_or(self.points[0])
        });
    }
}

#[derive(Debug, Clone, Default)]
struct Pending {
    start_ps: u64,
    groups: u32,
    bucket: Vec<(f64, f64)>,
    points: Vec<EnvelopePoint>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Envelope {
    settings: ZeroSpan,
    sweep: Option<TimeSweep>,
    #[serde(skip)]
    pending: Pending,
    #[serde(skip)]
    last_ps: Option<u64>,
    waiting: bool,
}

impl Envelope {
    /// # Errors
    /// Requires a valid sampling interval and trigger.
    pub fn new(settings: ZeroSpan) -> Result<Self, String> {
        settings.validate()?;
        Ok(Self {
            settings,
            sweep: None,
            pending: Pending::default(),
            last_ps: None,
            waiting: false,
        })
    }

    #[must_use]
    pub const fn sweep(&self) -> Option<&TimeSweep> {
        self.sweep.as_ref()
    }

    #[must_use]
    pub const fn waiting(&self) -> bool {
        self.waiting
    }

    /// # Errors
    /// Invalid controls preserve both the completed trace and pending trigger.
    pub fn configure(&mut self, settings: ZeroSpan) -> Result<(), String> {
        settings.validate()?;
        let display = ZeroSpan {
            markers_seconds: settings.markers_seconds,
            ..self.settings
        };
        if display == settings {
            self.settings = settings;
            if let Some(trace) = &mut self.sweep {
                trace.place_markers(settings.markers_seconds);
            }
        } else {
            *self = Self::new(settings)?;
        }
        Ok(())
    }

    pub fn cancel(&mut self) {
        self.pending = Pending::default();
        self.last_ps = None;
        self.waiting = false;
    }

    pub fn clear(&mut self) {
        self.cancel();
        self.sweep = None;
    }

    /// Request at most one ordinary FFT batch. A delayed video trigger may
    /// require further batches before the time sweep completes.
    /// # Errors
    /// Refuses a window extending beyond the simulation clock.
    pub fn ticks(&self, last_ps: Option<u64>) -> Result<Vec<u64>, String> {
        let dt = self.settings.step_ps();
        let first = last_ps.map_or(0, |tick| tick.saturating_add(dt));
        let count = ((self.settings.groups() - self.pending.groups) * GROUP).min(SAMPLES);
        if first > LAST_TICK.saturating_sub(u64::from(count - 1) * dt) {
            return Err("Zero-span batch exceeds the simulation clock".into());
        }
        Ok((0..count).map(|i| first + u64::from(i) * dt).collect())
    }

    /// Returns true only after a trigger and an entire sweep.
    /// # Errors
    /// Rejects incorrect clock spacing, missing samples and nonfinite levels.
    pub fn update(
        &mut self,
        frames: &[Frame],
        connection: &Connection,
        ohms: f64,
    ) -> Result<bool, String> {
        let dt = self.settings.step_ps();
        let expected = ((self.settings.groups() - self.pending.groups) * GROUP).min(SAMPLES);
        if frames.len() != expected as usize
            || frames
                .windows(2)
                .any(|pair| pair[1].at_ps().checked_sub(pair[0].at_ps()) != Some(dt))
            || !(1.0..=1e6).contains(&ohms)
        {
            return Err("Invalid zero-span samples or clock spacing".into());
        }
        let mut volts = Vec::with_capacity(frames.len());
        for frame in frames {
            volts.push(match frame.sample(connection.channel()) {
                Some(Sample::Volts(value)) => value,
                Some(Sample::Terminal(pair)) => pair.volts,
                _ => return Err("Missing zero-span voltage".into()),
            });
        }
        if self
            .last_ps
            .is_some_and(|last| last + dt != frames[0].at_ps())
        {
            self.cancel();
        }
        let basis = Basis::new(self.settings.center_hz * seconds(dt));
        let threshold = self
            .settings
            .video_dbm
            .map(|dbm| (ohms * 10.0_f64.powf((dbm - 30.0) / 10.0)).sqrt());
        let mut next = self.pending.clone();
        let (groups, _) = volts.as_chunks::<{ GROUP as usize }>();
        for (index, group) in groups.iter().enumerate() {
            let rms = basis.rms(group);
            if !rms.is_finite() {
                return Err("Invalid zero-span voltage".into());
            }
            if next.groups == 0 {
                if threshold.is_some_and(|level| rms <= level) {
                    continue;
                }
                next.start_ps = frames[index * GROUP as usize].at_ps();
            }
            next.accept(self.settings, rms, ohms)?;
        }
        self.last_ps = frames.last().map(Frame::at_ps);
        self.waiting = next.groups == 0;
        if next.groups < self.settings.groups() {
            self.pending = next;
            return Ok(false);
        }
        let mut sweep = TimeSweep {
            start_ps: next.start_ps,
            duration_seconds: seconds(u64::from(next.groups * GROUP) * dt),
            markers: [next.points[0]; 2],
            points: next.points,
        };
        sweep.place_markers(self.settings.markers_seconds);
        self.sweep = Some(sweep);
        self.pending = Pending::default();
        Ok(true)
    }
}

#[allow(clippy::cast_precision_loss)] // The 7500 s limit keeps relative ticks below 2^53.
fn seconds(ticks: u64) -> f64 {
    ticks as f64 / 1e12
}

impl Pending {
    fn accept(&mut self, settings: ZeroSpan, rms: f64, ohms: f64) -> Result<(), String> {
        let at = seconds(u64::from(self.groups * GROUP) * settings.step_ps());
        self.bucket.push((at, rms));
        self.groups += 1;
        let total = settings.groups();
        let bins = total.min(u32::try_from(POINTS).map_err(|why| why.to_string())?);
        if self.groups * bins / total != (self.groups - 1) * bins / total {
            let (seconds, level) = settings.detector.reduce(&self.bucket, self.points.len())?;
            let calibration = (-10.0_f64).mul_add(ohms.log10(), 30.0);
            let dbm = (level > 0.0).then(|| 20.0_f64.mul_add(level.log10(), calibration));
            self.points.push(EnvelopePoint { seconds, dbm });
            self.bucket.clear();
        }
        Ok(())
    }
}

// Remove DC and solve the two normal equations. The actual sample interval
// is an integer number of ps, so the two basis vectors need not be orthogonal.
struct Basis {
    sin: [f64; GROUP as usize],
    cos: [f64; GROUP as usize],
    cross: f64,
    ss: f64,
    cc: f64,
}

impl Basis {
    fn new(cycles: f64) -> Self {
        let mut sin = [0.0; GROUP as usize];
        let mut cos = sin;
        for n in 0..GROUP {
            (sin[n as usize], cos[n as usize]) = (TAU * f64::from(n) * cycles).sin_cos();
        }
        for column in [&mut sin, &mut cos] {
            let mean = column.iter().sum::<f64>() / f64::from(GROUP);
            for value in column {
                *value -= mean;
            }
        }
        Self {
            sin,
            cos,
            cross: dot(&sin, &cos),
            ss: dot(&sin, &sin),
            cc: dot(&cos, &cos),
        }
    }

    fn rms(&self, volts: &[f64]) -> f64 {
        let s = dot(&self.sin, volts);
        let c = dot(&self.cos, volts);
        let det = self.ss.mul_add(self.cc, -self.cross * self.cross);
        let a = self.cc.mul_add(s, -self.cross * c) / det;
        let b = self.ss.mul_add(c, -self.cross * s) / det;
        a.hypot(b) * FRAC_1_SQRT_2
    }
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
