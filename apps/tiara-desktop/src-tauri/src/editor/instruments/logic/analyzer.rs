use super::{
    Device, Editor, InstrumentId, InstrumentMode, InstrumentSession, Job, Nets, Rack, timing,
};
use serde::{Deserialize, Serialize};
use tiara_instrument_logic_analyzer::{Capture, Kind, Settings};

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
        rack.logic()?;
        settings.validate()?;
        self.analyzer = Some(Box::new(Analyzer {
            settings,
            mode: Mode::Stop,
            capture: None,
            nets: self.logic_nets()?,
        }));
        Ok(())
    }
}

impl Analyzer {
    fn check(&self) -> Result<(), String> {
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
                .checked_sub(transitions + words)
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
            let span = if device.settings.trigger.kind == Kind::Auto {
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
