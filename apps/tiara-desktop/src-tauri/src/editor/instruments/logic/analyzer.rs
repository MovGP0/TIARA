use super::super::{AcquisitionJob, ChannelId, Frame};
use super::{
    Device, Editor, InstrumentId, InstrumentMode, InstrumentSession, Job, Nets, Rack, timing,
};
use serde::{Deserialize, Serialize};
use tiara_instrument_logic_analyzer::{Capture, Kind, Settings};
use tiara_simulation::instrument::{MAX_BATCH_READINGS, Port, Sample};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Mode {
    Run,
    Stop,
    Single,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Control {
    Settings(Box<Settings>),
    Run,
    Stop,
    Single,
    Reset,
}

#[derive(Debug, Clone, Serialize)]
pub(in super::super) struct Analyzer {
    pub(in super::super) settings: Settings,
    mode: Mode,
    capture: Option<Capture>,
    #[serde(skip)]
    nets: Nets,
}

impl Device {
    pub(in super::super) fn attach_analyzer(
        &mut self,
        rack: &Rack,
        settings: Settings,
    ) -> Result<(), String> {
        let nets = if matches!(rack.mode, InstrumentMode::Waveform) {
            // Use one virtual net per lane. Two thresholds on the same
            // physical node can produce different edge streams.
            let mut lanes = [None; 16];
            for probe in &self.probes {
                let lane = probe.channel().channel;
                if !(1..=16).contains(&lane)
                    || !matches!(probe.port(), Port::Terminals([Some(_), Some(_)]))
                {
                    return Err("Use voltage probes on D0 through D15".into());
                }
                lanes[usize::from(lane - 1)] = Some(u32::from(lane));
            }
            lanes
        } else {
            rack.logic()?;
            self.logic_nets()?
        };
        settings.validate()?;
        self.analyzer = Some(Box::new(Analyzer {
            settings,
            mode: Mode::Stop,
            capture: None,
            nets,
        }));
        Ok(())
    }
}

impl Analyzer {
    fn check(&self) -> Result<(), String> {
        if self.mode != Mode::Stop
            && let Some(serial) = self.settings.serial
        {
            serial.bus.connected(std::array::from_fn(|i| {
                self.nets[i].is_some() && self.settings.channels[i].enabled
            }))?;
        }
        if self.mode != Mode::Stop
            && !self
                .settings
                .channels
                .iter()
                .zip(self.nets)
                .any(|(channel, net)| channel.enabled && net.is_some())
        {
            return Err("Connect and enable a logic input".into());
        }
        Ok(())
    }

    pub(super) fn invalidate(&mut self) {
        if self.mode != Mode::Stop {
            self.capture = None;
        }
    }

    pub(super) fn update(
        &mut self,
        trace: &timing::TimingResult,
        remaining: &mut usize,
    ) -> Result<(), String> {
        self.capture = self.settings.capture(self.nets, trace)?;
        if let Some(capture) = &self.capture {
            let transitions = capture.channels.iter().map(Vec::len).sum::<usize>();
            let words = capture
                .buses
                .iter()
                .map(|bus| bus.words.len())
                .sum::<usize>();
            *remaining = remaining
                .checked_sub(transitions + words + capture.events.len())
                .ok_or("Too many logic transitions. Reduce the time span or enabled channels")?;
            if self.mode == Mode::Single {
                self.mode = Mode::Stop;
            }
        }
        Ok(())
    }
}

impl Editor {
    pub(in super::super) fn control_analyzer(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
        control: Control,
    ) -> Result<(), String> {
        let rack = self.rack(session)?;
        let slot = rack
            .devices
            .get_mut(&id)
            .and_then(|d| d.analyzer.as_deref_mut())
            .ok_or("Unknown logic analyzer")?;
        let mut device = slot.clone();
        let editing = matches!(control, Control::Settings(_));
        match control {
            Control::Settings(settings) => {
                settings.validate()?;
                device.settings.cursors = settings.cursors;
                if device.settings != *settings {
                    device.settings = *settings;
                    device.capture = None;
                }
            }
            Control::Run => device.mode = Mode::Run,
            Control::Single => {
                device.mode = Mode::Single;
                device.capture = None;
            }
            Control::Stop => device.mode = Mode::Stop,
            Control::Reset => {
                device.mode = Mode::Stop;
                device.capture = None;
            }
        }
        // Hiding the last connected bank also disarms the analyzer.
        if editing && device.check().is_err() {
            device.mode = Mode::Stop;
        }
        device.check()?;
        *slot = device;
        rack.cancel()?;
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(())
    }
}

impl Rack {
    pub(in super::super) fn prepare_analyzer(&mut self, id: InstrumentId) -> Result<Job, String> {
        let InstrumentMode::Digital {
            mut end_seconds, ..
        } = self.mode
        else {
            return Err("Select digital mode".into());
        };
        let active = |d: &Device| d.analyzer.as_deref().is_some_and(|a| a.mode != Mode::Stop);
        if !self.devices.get(&id).is_some_and(active) {
            return Err("Arm the logic analyzer before acquiring".into());
        }
        let period = self
            .devices
            .values()
            .filter_map(|d| d.pattern.as_deref())
            .filter(|p| p.running && p.settings.repeats == 0)
            .map(|p| f64::from(p.settings.length) / p.settings.clock_hz)
            .fold(0.0, f64::max);
        let mut analyzers = Vec::new();
        for (&key, d) in &self.devices {
            let Some(device) = d.analyzer.as_deref().filter(|a| a.mode != Mode::Stop) else {
                continue;
            };
            let span = if device.settings.trigger.kind == Kind::Auto
                && !device.settings.serial_trigger()
            {
                10.0 * device.settings.seconds_per_div
            } else {
                20.0_f64.mul_add(device.settings.seconds_per_div, period)
            };
            end_seconds = end_seconds.max(span);
            let mut analyzer = device.clone();
            analyzer.capture = None;
            analyzers.push((key, Box::new(analyzer)));
        }
        timing::picoseconds(end_seconds)?;
        let mut job = self.logic_job(end_seconds)?;
        job.analyzers = analyzers;
        Ok(job)
    }
}

impl Editor {
    pub(in super::super) fn prepare_voltage_logic(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
    ) -> Result<AcquisitionJob, String> {
        let rack = self.rack(session)?;
        let analyzer = rack
            .devices
            .get(&id)
            .and_then(|d| d.analyzer.as_deref())
            .filter(|a| a.mode != Mode::Stop)
            .ok_or("Arm the logic analyzer before acquiring")?;
        let divisions = if analyzer.settings.trigger.kind == Kind::Auto
            && !analyzer.settings.serial_trigger()
        {
            10.0
        } else {
            20.0
        };
        let span = timing::picoseconds(analyzer.settings.seconds_per_div * divisions)?;
        // Use the nearest whole picosecond for each sample. Include both
        // endpoints so a trigger at the center has a complete display.
        let count = span.min(1000);
        let start = rack.clock_mut()?.last().map_or(0, |f| f.at_ps() + 1);
        let ticks = (0..=count)
            .map(|i| start + (i * span + count / 2) / count)
            .collect::<Vec<_>>();
        self.prepare_instrument_batch(session, &ticks)
    }
}

impl Rack {
    pub(in super::super) fn digitize_logic(
        &mut self,
        id: InstrumentId,
        frames: &[Frame],
    ) -> Result<(), String> {
        let analyzer = self
            .devices
            .get_mut(&id)
            .and_then(|d| d.analyzer.as_deref_mut())
            .ok_or("Missing logic analyzer")?;
        let start = frames.first().ok_or("Missing logic samples")?.at_ps();
        let mut trace = timing::TimingResult {
            end_ps: frames.last().ok_or("Missing final logic sample")?.at_ps() - start,
            nets: timing::Waveforms::new(),
            lanes: Vec::new(),
            inputs: std::collections::BTreeMap::new(),
            buses: Vec::new(),
            next_ps: None,
        };
        for (channel, lane) in analyzer.settings.channels.iter().zip(analyzer.nets) {
            if let Some(number) = lane.filter(|_| channel.enabled) {
                let probe = ChannelId {
                    instrument: id,
                    channel: u16::try_from(number).map_err(|_| "Invalid voltage lane")?,
                };
                let samples = frames
                    .iter()
                    .map(|frame| match frame.sample(probe) {
                        Some(Sample::Volts(v)) => Ok((frame.at_ps() - start, v)),
                        _ => Err("Missing logic input voltage"),
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                trace.nets.insert(number, channel.digitize(&samples)?);
            }
        }
        let mut remaining = MAX_BATCH_READINGS;
        analyzer.update(&trace, &mut remaining)
    }
}
