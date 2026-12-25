//! Four-channel virtual storage oscilloscope.
//!
//! The host supplies simultaneous differential voltage samples from one
//! simulation clock. Settings describe a 10 by 8 division viewport. Scaling
//! and offsets never clip or alter the measured input signal. All readings
//! are in SI units, ready for the host's automatic prefix formatting.
//!
//! Like the [DHO800](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/oscilloscopes/DHO800_UserGuide_EN.pdf)
//! the scope can sweep automatically, wait for an edge, or take one triggered
//! record. Inputs default to ideal probes. Channel filters and an optional
//! 1 MΩ shunt model the selected front-end settings.

mod acquisition;
mod capture;
mod decode;
mod frames;
mod trigger;
pub use acquisition::{Acquisition, AcquisitionMode, Coupling, Label, Unit};
use acquisition::{FrontEnd, Row};
pub use decode::{Bus, BusMatch, CanSignal, Decoded, Input, Parity};
use frames::Archive;
pub use frames::FrameStatus;
use trigger::TriggerState;
pub use trigger::{
    Condition, PatternBit, Timing, TriggerCoupling, VideoStandard, VideoSync, WindowEvent,
};
mod settings;
pub use capture::{Capture, Measurements, Trace};
pub use settings::{Channel, Cursors, Settings, Slope, Trigger};

use serde::Serialize;
use tiara_simulation::instrument::{Connection, DcDrive, DcElement, Frame, Port, Sample};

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
    history: Vec<Row>,
    input: FrontEnd,
    trigger_state: TriggerState,
    force_pending: bool,
    archive: Archive,
    average: Option<Capture>,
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
            input: FrontEnd::default(),
            trigger_state: TriggerState::default(),
            force_pending: false,
            archive: Archive::default(),
            average: None,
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

    /// One drive replaces the normal voltage probe on each loaded input.
    /// The drive returns a terminal voltage and remains connected in Stop.
    pub fn input_loads(&self) -> impl Iterator<Item = DcDrive> + '_ {
        self.connections
            .iter()
            .zip(self.settings.channels)
            .filter(|(c, channel)| {
                channel.loaded && matches!(c.port(), Port::Terminals([Some(_), Some(_)]))
            })
            .map(|(c, _)| DcDrive {
                connection: c.clone(),
                element: DcElement::Ohms(1e6),
            })
    }

    fn clear_history(&mut self) {
        self.history.clear();
        self.input = FrontEnd::default();
        self.trigger_state = TriggerState::default();
        self.average = None;
        self.force_pending = false;
        self.sample_ps = None;
        self.step_ps = None;
    }

    /// Adjust the controls without altering a frozen or stored waveform.
    ///
    /// # Errors
    /// Invalid settings leave the acquisition unchanged.
    pub fn configure(&mut self, settings: Settings) -> Result<(), String> {
        settings.validate()?;
        let mut previous = self.settings;
        previous.cursors = settings.cursors;
        for (old, new) in previous.channels.iter_mut().zip(settings.channels) {
            old.volts_per_div = new.volts_per_div;
            old.offset_volts = new.offset_volts;
            old.label = new.label;
        }
        if previous != settings {
            self.clear_history();
            self.archive.finish("Settings changed");
        }
        self.settings = settings;
        Ok(())
    }

    /// Start a new simulation timeline, preserving the controls and reference.
    pub fn reset(&mut self) {
        self.last_ps = None;
        self.clear_history();
        self.archive.finish("Timeline reset");
        self.archive.selected = None;
        self.capture = None;
    }

    pub const fn run(&mut self) {
        self.archive.selected = None;
        self.mode = Mode::Run;
    }

    pub fn stop(&mut self) {
        self.mode = Mode::Stop;
        self.archive.finish("Stopped");
        if self.settings.acquisition.mode != AcquisitionMode::Roll {
            self.clear_history();
        }
    }

    /// Arm one acquisition. Only a new edge with complete history can stop it.
    pub fn single(&mut self) {
        self.archive.selected = None;
        self.mode = Mode::Single;
        self.clear_history();
    }

    /// # Errors
    /// Requires an armed sweep. Force is consumed by the next complete window.
    pub fn force(&mut self) -> Result<(), String> {
        if self.mode == Mode::Stop || self.settings.acquisition.mode == AcquisitionMode::Roll {
            return Err("Run or arm a triggered acquisition before forcing".into());
        }
        self.force_pending = true;
        Ok(())
    }

    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.mode
    }

    #[must_use]
    pub fn capture(&self) -> Option<&Capture> {
        self.archive.selection().or(self.capture.as_ref())
    }

    #[must_use]
    pub const fn stored(&self) -> Option<&Capture> {
        self.stored.as_ref()
    }

    /// # Errors
    /// A complete record must be available to replace the reference.
    pub fn store(&mut self) -> Result<(), String> {
        self.stored = Some(self.capture().ok_or("No waveform to store")?.clone());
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
            ..Trigger::default()
        };
        if let Some(hz) = capture.channels[i]
            .as_ref()
            .and_then(|trace| trace.measurements.frequency_hz)
        {
            settings.seconds_per_div = (0.3 / hz).clamp(1e-10, 100.0);
        }
        self.configure(settings)
    }

    /// Feed an acquisition batch. Roll accepts irregular advancing timestamps.
    ///
    /// # Errors
    /// Rejects missing voltages, stale or nonuniform sweeps and unrepresentable
    /// measurements without consuming any part of the batch.
    pub fn update(&mut self, frames: &[Frame]) -> Result<(), String> {
        if self.mode == Mode::Stop {
            return Ok(());
        }
        let mut next = self.clone();
        next.ingest(frames)?;
        *self = next;
        Ok(())
    }

    fn ingest(&mut self, frames: &[Frame]) -> Result<(), String> {
        let roll = self.settings.acquisition.mode == AcquisitionMode::Roll;
        let first = frames
            .first()
            .ok_or("Missing oscilloscope samples")?
            .at_ps();
        if roll && self.last_ps.is_some_and(|last| last > first) {
            self.reset();
        }
        let gap = self.last_ps.map(|last| first.saturating_sub(last));
        if gap == Some(0) {
            return Err("Stale oscilloscope samples".into());
        }
        let step = frames
            .get(1)
            .map(|f| f.at_ps().saturating_sub(first))
            .or(gap);
        if frames.windows(2).any(|p| {
            p[1].at_ps() <= p[0].at_ps() || !roll && Some(p[1].at_ps() - p[0].at_ps()) != step
        }) {
            return Err("Oscilloscope samples must advance uniformly".into());
        }
        let active = std::array::from_fn(|i| {
            let probe = &self.connections[i];
            matches!(probe.port(), Port::Terminals([Some(_), Some(_)]))
                && (self.settings.channels[i].enabled
                    || frames[0].sample(probe.channel()).is_some())
        });
        if !active.contains(&true) {
            return Ok(());
        }
        if !roll && (gap != step || self.step_ps.is_some() && self.step_ps != step) {
            let forced = self.force_pending;
            self.clear_history();
            self.force_pending = forced;
        }
        let interval = self.settings.interval(step)?;
        self.archive.arm(&self.settings, first);
        for frame in frames {
            let mut raw = [0.0; 4];
            for (i, probe) in self.connections.iter().enumerate() {
                if active[i] {
                    raw[i] = match frame.sample(probe.channel()) {
                        Some(Sample::Volts(value)) => value,
                        Some(Sample::Terminal(pair)) => pair.volts,
                        _ => return Err(format!("Missing voltage on oscilloscope CH{}", i + 1)),
                    };
                }
            }
            if let Some(row) = self
                .input
                .push(&self.settings, active, frame.at_ps(), raw)?
            {
                if roll
                    || self
                        .sample_ps
                        .is_none_or(|ps| Some(row.tick - ps) == interval)
                {
                    self.sample_ps = Some(row.tick);
                    self.history.push(row);
                } else if self.settings.acquisition.mode == AcquisitionMode::Peak
                    && let Some(bin) = self.history.last_mut()
                {
                    bin.include(row.value);
                }
            }
        }
        self.last_ps = frames.last().map(Frame::at_ps);
        self.step_ps = step;
        if roll {
            self.roll(active)?;
        } else if let Some(dt) = interval {
            self.sweep(active, dt)?;
        }
        if self.archive.timeout(
            &self.settings,
            capture::seconds(self.last_ps.unwrap_or(first)),
        ) {
            self.stop();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
