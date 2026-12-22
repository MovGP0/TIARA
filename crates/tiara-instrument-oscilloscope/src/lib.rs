//! Four-channel virtual storage oscilloscope.
//!
//! The host supplies simultaneous differential voltage samples from one
//! simulation clock. Settings describe a 10 by 8 division viewport. Scaling
//! and offsets never clip or alter the measured input signal. All readings
//! are in SI units, ready for the host's automatic prefix formatting.
//!
//! Like the [DHO800](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/oscilloscopes/DHO800_UserGuide_EN.pdf)
//! the scope can sweep automatically, wait for an edge, or take one triggered
//! record. Inputs are ideal probes. No physical ADC or bandwidth is modeled.

mod capture;
mod settings;
pub use capture::{Capture, Measurements, Trace};
pub use settings::{Channel, Cursors, Settings, Slope, Trigger};

use serde::Serialize;
use tiara_simulation::instrument::{Connection, Frame, Port, Sample, picoseconds};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Run,
    Stop,
    Single,
}

#[derive(Debug, Clone)]
pub struct Scope {
    connections: [Connection; 4],
    settings: Settings,
    mode: Mode,
    last_ps: Option<u64>,
    sample_ps: Option<u64>,
    step_ps: Option<u64>,
    history: Vec<[f64; 4]>,
    capture: Option<Capture>,
    stored: Option<Capture>,
}

impl Scope {
    /// Bind CH1 through CH4 in order. Either lead on any probe may be open.
    ///
    /// # Errors
    /// Requires four distinct voltage probes owned by the same instrument.
    pub fn new(connections: [Connection; 4]) -> Result<Self, String> {
        Self::validate_probes(&connections)?;
        Ok(Self {
            connections,
            settings: Settings::default(),
            mode: Mode::Run,
            last_ps: None,
            sample_ps: None,
            step_ps: None,
            history: Vec::new(),
            capture: None,
            stored: None,
        })
    }

    fn validate_probes(connections: &[Connection; 4]) -> Result<(), String> {
        for (index, probe) in connections.iter().enumerate() {
            if !matches!(probe.port(), Port::Terminals(_))
                || probe.channel().instrument != connections[0].channel().instrument
                || connections[..index]
                    .iter()
                    .any(|other| other.channel() == probe.channel())
            {
                return Err(
                    "The oscilloscope needs four distinct voltage probes on one instrument".into(),
                );
            }
        }
        Ok(())
    }

    /// Rewire probes, dropping the current acquisition but retaining the reference.
    ///
    /// # Errors
    /// Requires the same instrument and four valid voltage channels.
    pub fn reconnect(&mut self, connections: [Connection; 4]) -> Result<(), String> {
        Self::validate_probes(&connections)?;
        if self.connections[0].channel().instrument != connections[0].channel().instrument {
            return Err("Cannot transfer an oscilloscope between instruments".into());
        }
        self.connections = connections;
        self.reset();
        Ok(())
    }

    #[must_use]
    pub const fn connections(&self) -> &[Connection; 4] {
        &self.connections
    }

    #[must_use]
    pub const fn settings(&self) -> Settings {
        self.settings
    }

    /// Adjust the controls without altering a frozen or stored waveform.
    ///
    /// # Errors
    /// Invalid settings leave the acquisition unchanged.
    pub fn configure(&mut self, settings: Settings) -> Result<(), String> {
        settings.validate()?;
        if settings.seconds_per_div.to_bits() != self.settings.seconds_per_div.to_bits()
            || settings.trigger != self.settings.trigger
            || settings.channels.map(|c| c.enabled) != self.settings.channels.map(|c| c.enabled)
        {
            self.history.clear();
        }
        self.settings = settings;
        Ok(())
    }

    /// Start a new simulation timeline, preserving the controls and reference.
    pub fn reset(&mut self) {
        self.last_ps = None;
        self.sample_ps = None;
        self.step_ps = None;
        self.history.clear();
        self.capture = None;
    }

    pub const fn run(&mut self) {
        self.mode = Mode::Run;
    }

    pub fn stop(&mut self) {
        self.mode = Mode::Stop;
        self.history.clear();
    }

    /// Arm one acquisition. Only a new edge with complete history can stop it.
    pub fn single(&mut self) {
        self.mode = Mode::Single;
        self.history.clear();
    }

    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.mode
    }

    #[must_use]
    pub const fn capture(&self) -> Option<&Capture> {
        self.capture.as_ref()
    }

    #[must_use]
    pub const fn stored(&self) -> Option<&Capture> {
        self.stored.as_ref()
    }

    /// # Errors
    /// A complete record must be available to replace the reference.
    pub fn store(&mut self) -> Result<(), String> {
        self.stored = Some(self.capture.as_ref().ok_or("No waveform to store")?.clone());
        Ok(())
    }

    pub fn clear_storage(&mut self) {
        self.stored = None;
    }

    /// Center each trace and fit six vertical divisions. Prefer the selected
    /// trigger source if it varies and show three periods when measurable.
    ///
    /// # Errors
    /// Needs a captured waveform with numerically representable scales.
    pub fn auto_setup(&mut self) -> Result<(), String> {
        let mut settings = self.settings;
        let capture = self.capture.as_ref().ok_or("No waveform for auto setup")?;
        let mut source = None;
        for (i, trace) in capture.channels.iter().enumerate() {
            let Some(trace) = trace.as_ref().filter(|_| settings.channels[i].enabled) else {
                continue;
            };
            let m = &trace.measurements;
            settings.channels[i].offset_volts = -m.min_volts.midpoint(m.max_volts);
            if m.peak_to_peak_volts > 0.0 {
                settings.channels[i].volts_per_div = m.peak_to_peak_volts / 6.0;
                if source.is_none() || i == settings.trigger.source {
                    source = Some(i);
                }
            }
        }
        let i = source
            .or_else(|| {
                capture
                    .channels
                    .iter()
                    .enumerate()
                    .position(|(i, trace)| trace.is_some() && settings.channels[i].enabled)
            })
            .ok_or("No enabled trace for auto setup")?;
        settings.position_div = 0.0;
        settings.trigger = Trigger {
            source: i,
            slope: Slope::Rising,
            level_volts: -settings.channels[i].offset_volts,
            auto: true,
        };
        if let Some(hz) = capture.channels[i]
            .as_ref()
            .and_then(|trace| trace.measurements.frequency_hz)
        {
            settings.seconds_per_div = (0.3 / hz).clamp(1e-10, 100.0);
        }
        self.configure(settings)
    }

    /// Feed a uniform batch, possibly a single frame. A change of sample
    /// interval starts new history. Stopped or unconnected scopes ignore data.
    /// On a faster shared clock keep every Nth sample to bound history to
    /// 4096 intervals per screen. Narrow pulses may fall between samples.
    ///
    /// # Errors
    /// Rejects missing voltages, stale or nonuniform frames and unrepresentable
    /// measurements without consuming the batch.
    pub fn update(&mut self, frames: &[Frame]) -> Result<(), String> {
        let active = std::array::from_fn::<_, 4, _>(|i| {
            self.settings.channels[i].enabled
                && matches!(
                    self.connections[i].port(),
                    Port::Terminals([Some(_), Some(_)])
                )
        });
        if self.mode == Mode::Stop || !active.contains(&true) {
            return Ok(());
        }
        let first = frames
            .first()
            .ok_or("Missing oscilloscope samples")?
            .at_ps();
        let gap = self.last_ps.map(|last| first.saturating_sub(last));
        if gap == Some(0) {
            return Err("Stale oscilloscope samples".into());
        }
        let step = frames
            .get(1)
            .map(|next| next.at_ps().saturating_sub(first))
            .or(gap);
        if step == Some(0)
            || frames
                .windows(2)
                .any(|w| w[1].at_ps().checked_sub(w[0].at_ps()) != step)
        {
            return Err("Oscilloscope samples must advance uniformly".into());
        }
        let span = picoseconds(self.settings.seconds_per_div * 10.0)?;
        let interval = step.map(|dt| dt * span.div_ceil(dt).div_ceil(4096));
        let mut rows = if gap == step && (self.step_ps.is_none() || self.step_ps == step) {
            self.history.clone()
        } else {
            Vec::new()
        };
        let mut sample = self.sample_ps.filter(|_| !rows.is_empty());
        for frame in frames {
            let mut row = [0.0; 4];
            for (i, probe) in self.connections.iter().enumerate() {
                if active[i] {
                    row[i] = match frame.sample(probe.channel()) {
                        Some(Sample::Volts(value)) => value,
                        Some(Sample::Terminal(pair)) => pair.volts,
                        _ => return Err(format!("Missing voltage on oscilloscope CH{}", i + 1)),
                    };
                }
            }
            if sample.is_none_or(|ps| Some(frame.at_ps() - ps) == interval) {
                rows.push(row);
                sample = Some(frame.at_ps());
            }
        }
        let last = frames[frames.len() - 1].at_ps();
        if let (Some(dt), Some(at)) = (interval, sample) {
            let (keep, capture) = self.settings.sweep(&rows, active, at, dt, self.mode)?;
            if let Some(capture) = capture {
                self.capture = Some(capture);
                if self.mode == Mode::Single {
                    self.stop();
                }
            }
            rows.drain(..rows.len().saturating_sub(keep));
        }
        if self.mode != Mode::Stop {
            self.history = rows;
        }
        self.last_ps = Some(last);
        self.sample_ps = sample;
        self.step_ps = step;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
