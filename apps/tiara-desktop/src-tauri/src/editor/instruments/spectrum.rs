use super::{
    Connection, DcDrive, Device, Editor, Engine, Frame, InstrumentId, InstrumentMode,
    InstrumentSession,
    analysis::{Job, Mode, Update},
};
use serde::{Deserialize, Serialize};
use tiara_instrument_spectrum_analyzer::{Analyzer, Settings, Trace};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Control {
    Settings(Settings),
    Run,
    Stop,
    Single,
    Reset,
}

#[derive(Clone, Debug)]
pub(super) struct DeviceState {
    receiver: Analyzer,
    source: Connection,
    mode: Mode,
}

#[derive(Serialize)]
pub(super) struct Panel {
    settings: Settings,
    mode: Mode,
    trace: Option<Trace>,
}

impl From<&DeviceState> for Panel {
    fn from(device: &DeviceState) -> Self {
        Self {
            settings: device.receiver.settings(),
            mode: device.mode,
            trace: device.receiver.trace().cloned(),
        }
    }
}

impl DeviceState {
    pub(super) fn input_load(&self) -> Option<DcDrive> {
        self.receiver.input_load()
    }

    fn finish(mut self) -> Update {
        if self.mode == Mode::Single {
            self.mode = Mode::Stop;
        }
        Update::Spectrum(Box::new(self))
    }
}

impl Device {
    pub(super) fn attach_spectrum(
        &mut self,
        mode: InstrumentMode,
        id: InstrumentId,
        settings: Settings,
    ) -> Result<(), String> {
        if !matches!(mode, InstrumentMode::Waveform) {
            return Err("Use waveform mode for spectrum acquisition".into());
        }
        let [input, source] = self.voltage_connections(id)?;
        let mut receiver = Analyzer::new(input)?;
        receiver.configure(settings)?;
        self.spectrum = Some(Box::new(DeviceState {
            receiver,
            source,
            mode: Mode::Stop,
        }));
        Ok(())
    }

    pub(super) fn reconnect_spectrum(
        &mut self,
        id: InstrumentId,
        previous: &DeviceState,
    ) -> Result<(), String> {
        let [input, source] = self.voltage_connections(id)?;
        let mut receiver = previous.receiver.clone();
        receiver.reconnect(input)?;
        receiver.reset();
        self.spectrum = Some(Box::new(DeviceState {
            receiver,
            source,
            mode: Mode::Stop,
        }));
        Ok(())
    }
}

impl Editor {
    pub(super) fn control_spectrum(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
        control: Control,
    ) -> Result<(), String> {
        let rack = self.rack(session)?;
        let panel = rack
            .devices
            .get_mut(&id)
            .and_then(|d| d.spectrum.as_deref_mut())
            .ok_or("Unknown spectrum analyzer")?;
        match control {
            Control::Settings(settings) => panel.receiver.configure(settings)?,
            Control::Run => panel.mode = Mode::Run,
            Control::Single => panel.mode = Mode::Single,
            Control::Stop => panel.mode = Mode::Stop,
            Control::Reset => {
                panel.mode = Mode::Stop;
                panel.receiver.reset();
            }
        }
        rack.cancel()?;
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(())
    }

    pub(super) fn prepare_spectrum_window(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
    ) -> Result<Job, String> {
        let rack = self.rack(session)?;
        let mut panel = rack
            .devices
            .get(&id)
            .and_then(|d| d.spectrum.as_deref())
            .filter(|p| p.mode != Mode::Stop)
            .cloned()
            .ok_or("Arm the spectrum analyzer before acquiring")?;
        let settings = panel.receiver.settings();
        if settings.tracking {
            return Job::passive(rack, id, move |deck| {
                panel.receiver.tracking(deck, &panel.source)?;
                Ok(panel.finish())
            });
        }
        if panel.receiver.input_load().is_none() {
            return Err("Connect both spectrum receiver leads".into());
        }
        let Engine::Waveform(clock, _) = rack.engine.as_ref().ok_or("Pending setup")? else {
            return Err("Select waveform mode".into());
        };
        let ticks = settings.ticks(clock.last().map(Frame::at_ps))?;
        let job = self.prepare_instrument_batch(session, &ticks)?;
        Ok(Job::samples(id, job, move |frames| {
            panel.receiver.update(frames)?;
            Ok(panel.finish())
        }))
    }
}
