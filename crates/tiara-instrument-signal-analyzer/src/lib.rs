//! Time record and spectrogram inspired by the [RSA5000](https://www.rigol.com/intl/products/spectrum-analyzer/RSA5000.html).
//!
//! Acquire a uniform voltage window on the shared simulation clock. Every
//! spectrogram row is a gain-corrected RMS Fourier transform of a window
//! centered at the indicated time, with 50 percent overlap.

use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use tiara_simulation::instrument::{Connection, Frame, LAST_TICK, Port, Sample, picoseconds};
mod inspection;
mod mask;
mod spectrum;
pub use inspection::{Inspect, Inspection, Power};
pub use mask::{Criterion, Mask};
use spectrum::Plan;
pub use spectrum::{Band, Window};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Trigger {
    Auto,
    Rising,
    Falling,
    Mask,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Settings {
    pub sample_rate_hz: f64,
    pub samples: u32,
    pub fft_size: u32,
    pub trigger: Trigger,
    pub level_volts: f64,
    pub pretrigger_percent: f64,
    #[serde(default)]
    pub window: Window,
    pub center_hz: Option<f64>,
    pub span_hz: Option<f64>,
    pub rbw: Option<u8>,
    pub persistence_seconds: Option<f64>,
    pub mask: Option<Mask>,
    #[serde(default = "reference_ohms")]
    pub impedance_ohms: f64,
}

const fn reference_ohms() -> f64 {
    50.0
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sample_rate_hz: 1e6,
            samples: 1024,
            fft_size: 128,
            trigger: Trigger::Auto,
            level_volts: 0.0,
            pretrigger_percent: 25.0,
            window: Window::Rectangular,
            center_hz: None,
            span_hz: None,
            rbw: None,
            persistence_seconds: None,
            mask: None,
            impedance_ohms: reference_ohms(),
        }
    }
}

impl Settings {
    /// # Errors
    /// Requires a representable clock and a radix-two FFT that fits the record.
    pub fn validate(&self) -> Result<(), String> {
        self.plan().map(|_| ())
    }

    fn plan(&self) -> Result<Plan, String> {
        if !(1.0..=1e12).contains(&self.sample_rate_hz)
            || !(32..=1024).contains(&self.samples)
            || !(16..=self.samples).contains(&self.fft_size)
            || !self.fft_size.is_power_of_two()
            || !self.level_volts.is_finite()
            || !(0.0..=100.0).contains(&self.pretrigger_percent)
        {
            return Err("Invalid signal acquisition, FFT size or trigger".into());
        }
        if self
            .persistence_seconds
            .is_some_and(|s| !s.is_finite() || s <= 0.0)
        {
            return Err("Persistence must be positive or infinite.".into());
        }
        if !self.impedance_ohms.is_finite() || self.impedance_ohms <= 0.0 {
            return Err("The reference impedance must be positive and finite.".into());
        }
        let plan = Plan::new(self)?;
        if self.trigger == Trigger::Mask {
            self.mask
                .as_ref()
                .ok_or("Define a frequency mask.")?
                .validate(plan.band)?;
        }
        Ok(plan)
    }

    /// # Errors
    /// Rejects invalid controls or batches beyond the simulation clock.
    pub fn ticks(&self, last_ps: Option<u64>) -> Result<Vec<u64>, String> {
        self.validate()?;
        let step = picoseconds(self.sample_rate_hz.recip())?;
        let first = last_ps.map_or(0, |t| t.saturating_add(step));
        if first > LAST_TICK - step * u64::from(self.samples - 1) {
            return Err("Signal acquisition exceeds the simulation clock".into());
        }
        Ok((0..self.samples)
            .map(|i| first + step * u64::from(i))
            .collect())
    }

    fn trigger_index(&self) -> usize {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index =
            (f64::from(self.samples - 1) * self.pretrigger_percent / 100.0).round() as usize;
        index
    }

    fn triggered(&self, before: f64, after: f64) -> bool {
        match self.trigger {
            Trigger::Auto => true,
            Trigger::Rising => before < self.level_volts && after >= self.level_volts,
            Trigger::Falling => before > self.level_volts && after <= self.level_volts,
            Trigger::Mask => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub at_ps: u64,
    pub rms_volts: Vec<f64>,
    /// Full-band RMS before the FFT taper, including DC.
    pub window_rms_volts: f64,
    pub duration_ps: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capture {
    pub start_ps: u64,
    pub step_ps: u64,
    pub trigger_ps: Option<u64>,
    pub volts: Vec<f64>,
    pub min_volts: f64,
    pub max_volts: f64,
    pub mean_volts: f64,
    pub rms_volts: f64,
    pub bin_hz: f64,
    pub spectrogram: Vec<Row>,
}

impl Capture {
    fn new(settings: &Settings, plan: &Plan, start_ps: u64, volts: &[f64]) -> Result<Self, String> {
        let mut spectrogram = Vec::new();
        let size = plan.band.fft_size as usize;
        let step_ps = plan.step;
        for (offset, block) in volts.windows(size).enumerate().step_by(size / 2) {
            let at_ps = start_ps + (offset + size / 2) as u64 * step_ps;
            spectrogram.push(plan.row(block, at_ps)?);
        }
        let count = f64::from(u32::try_from(volts.len()).map_err(|why| why.to_string())?);
        let min_volts = volts.iter().copied().fold(f64::INFINITY, f64::min);
        let max_volts = volts.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mean_volts = volts.iter().map(|v| v / count).sum::<f64>();
        let rms_volts = volts
            .iter()
            .fold(0.0_f64, |norm, v| norm.hypot(v / count.sqrt()));
        if !mean_volts.is_finite() || !rms_volts.is_finite() {
            return Err("Signal measurements exceed numerical limits".into());
        }
        let trigger_ps = match settings.trigger {
            Trigger::Auto => None,
            Trigger::Mask => Some(start_ps + (size / 2) as u64 * step_ps),
            Trigger::Rising | Trigger::Falling => {
                Some(start_ps + settings.trigger_index() as u64 * step_ps)
            }
        };
        Ok(Self {
            start_ps,
            step_ps,
            trigger_ps,
            volts: volts.to_vec(),
            min_volts,
            max_volts,
            mean_volts,
            rms_volts,
            bin_hz: plan.band.bin_hz,
            spectrogram,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Analyzer {
    connection: Connection,
    settings: Settings,
    history: Vec<f64>,
    last_ps: Option<u64>,
    capture: Option<Capture>,
    memory: inspection::Memory,
    scanner: mask::Scanner,
    band: Band,
}

impl Analyzer {
    /// # Errors
    /// Requires two voltage terminal positions.
    pub fn new(connection: Connection) -> Result<Self, String> {
        if !matches!(connection.port(), Port::Terminals(_)) {
            return Err("Signal analyzer needs HI and LO terminals".into());
        }
        let settings = Settings::default();
        Ok(Self {
            connection,
            settings,
            band: settings.plan()?.band,
            memory: inspection::Memory::default(),
            scanner: mask::Scanner::default(),
            history: Vec::new(),
            last_ps: None,
            capture: None,
        })
    }

    #[must_use]
    pub const fn connection(&self) -> &Connection {
        &self.connection
    }
    #[must_use]
    pub const fn settings(&self) -> Settings {
        self.settings
    }
    #[must_use]
    pub const fn capture(&self) -> Option<&Capture> {
        self.capture.as_ref()
    }

    #[must_use]
    pub const fn band(&self) -> Band {
        self.band
    }

    #[must_use]
    pub fn inspection(&self) -> Inspection {
        self.memory.snapshot(
            self.settings.persistence_seconds,
            self.settings.impedance_ohms,
        )
    }

    /// # Errors
    /// Rejects missing or expired traces and markers outside the span.
    pub fn inspect(&mut self, command: Inspect) -> Result<(), String> {
        self.memory.inspect(command)
    }

    pub fn clear_density(&mut self) {
        self.memory.clear_density();
    }

    pub fn arm(&mut self) {
        self.history.clear();
        self.scanner = mask::Scanner::default();
        self.capture = None;
    }

    pub fn reset(&mut self) {
        self.arm();
        self.last_ps = None;
        self.memory = inspection::Memory::default();
    }

    /// # Errors
    /// New terminals must belong to this analyzer.
    pub fn reconnect(&mut self, connection: Connection) -> Result<(), String> {
        if connection.channel() != self.connection.channel() {
            return Err("Foreign signal analyzer connection".into());
        }
        self.connection = Self::new(connection)?.connection;
        self.reset();
        Ok(())
    }

    /// # Errors
    /// Invalid acquisition controls leave previous records intact.
    pub fn configure(&mut self, settings: Settings) -> Result<(), String> {
        let plan = settings.plan()?;
        if self.settings != settings {
            if settings
                == (Settings {
                    persistence_seconds: settings.persistence_seconds,
                    impedance_ohms: settings.impedance_ohms,
                    ..self.settings
                })
            {
                if self.settings.persistence_seconds != settings.persistence_seconds {
                    self.clear_density();
                }
            } else {
                self.arm();
                self.memory = inspection::Memory::default();
            }
            self.settings = settings;
            self.band = plan.band;
        }
        Ok(())
    }

    /// Acquire the first fully bracketed event or the most recent auto window.
    /// Pre-trigger history continues between contiguous batches.
    ///
    /// # Errors
    /// Requires new frames at the programmed rate with a voltage on this channel.
    pub fn update(&mut self, frames: &[Frame]) -> Result<(), String> {
        let first = frames.first().ok_or("Missing signal samples")?.at_ps();
        let plan = self.settings.plan()?;
        let step = plan.step;
        if self.last_ps.is_some_and(|last| last >= first)
            || frames
                .windows(2)
                .any(|p| p[1].at_ps().checked_sub(p[0].at_ps()) != Some(step))
        {
            return Err("Signal samples must advance at the selected rate".into());
        }
        let contiguous = self.last_ps.is_some_and(|last| last + step == first);
        let mut data = if contiguous {
            self.history.clone()
        } else {
            Vec::new()
        };
        for frame in frames {
            data.push(match frame.sample(self.connection.channel()) {
                Some(Sample::Volts(v)) => v,
                Some(Sample::Terminal(pair)) => pair.volts,
                _ => return Err("Missing signal voltage".into()),
            });
        }
        let n = self.settings.samples as usize;
        let last = frames[frames.len() - 1].at_ps();
        if self.settings.trigger == Trigger::Mask {
            let mask = self
                .settings
                .mask
                .as_ref()
                .ok_or("Define a frequency mask.")?;
            let mut scanner = if contiguous {
                self.scanner.clone()
            } else {
                mask::Scanner::default()
            };
            if let Some((start, block)) = scanner.scan(&plan, mask, first, &data)? {
                self.publish(Capture::new(&self.settings, &plan, start, &block)?);
            }
            self.scanner = scanner;
            self.last_ps = Some(last);
            return Ok(());
        }
        if data.len() >= n {
            let before = self.settings.trigger_index();
            let start = if self.settings.trigger == Trigger::Auto {
                Some(data.len() - n)
            } else {
                (0..=data.len() - n).find(|i| {
                    let event = i + before;
                    event > 0 && self.settings.triggered(data[event - 1], data[event])
                })
            };
            if let Some(i) = start {
                let start_ps = last - (data.len() - 1 - i) as u64 * step;
                self.publish(Capture::new(
                    &self.settings,
                    &plan,
                    start_ps,
                    &data[i..i + n],
                )?);
            }
        }
        // Zero pre-trigger still requires the preceding level for edge detection.
        let keep = n - usize::from(self.settings.trigger_index() != 0);
        data.drain(..data.len().saturating_sub(keep));
        self.history = data;
        self.last_ps = Some(last);
        Ok(())
    }

    fn publish(&mut self, capture: Capture) {
        for row in &capture.spectrogram {
            self.memory.push(row, self.settings.persistence_seconds);
        }
        self.capture = Some(capture);
    }

    /// # Errors
    /// Requires a captured record.
    pub fn csv(&self) -> Result<String, String> {
        let capture = self
            .capture
            .as_ref()
            .ok_or("Acquire a signal before exporting")?;
        let mut text = String::from("time_ps,volts\n");
        for (i, v) in capture.volts.iter().enumerate() {
            writeln!(
                text,
                "{},{v}",
                capture.start_ps + i as u64 * capture.step_ps
            )
            .map_err(|why| why.to_string())?;
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests;
