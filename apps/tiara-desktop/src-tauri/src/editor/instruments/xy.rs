use super::{
    Device, Editor, Engine, Frame, InstrumentId, InstrumentMode, InstrumentSession,
    analysis::{Job, Update},
};
use serde::{Deserialize, Serialize};
pub(super) use tiara_instrument_xy_recorder::Recorder as DeviceState;
use tiara_instrument_xy_recorder::{Axis, Point, Settings};
use tiara_simulation::instrument::Port;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Control {
    Settings(Settings),
    Pause(bool),
    Clear,
    Reset,
}

#[derive(Serialize)]
pub(super) struct Panel {
    settings: Settings,
    paused: bool,
    points: Vec<Point>,
}

impl From<&DeviceState> for Panel {
    fn from(device: &DeviceState) -> Self {
        Self {
            settings: device.settings(),
            paused: device.paused(),
            points: device.points().to_vec(),
        }
    }
}

impl Device {
    pub(super) fn attach_xy(
        &mut self,
        mode: InstrumentMode,
        id: InstrumentId,
        settings: Settings,
    ) -> Result<(), String> {
        if !matches!(mode, InstrumentMode::Waveform) {
            return Err("Use waveform mode for XY recording".into());
        }
        let mut recorder = DeviceState::new(self.voltage_connections(id)?)?;
        recorder.configure(settings)?;
        recorder.pause(true);
        self.xy = Some(Box::new(recorder));
        Ok(())
    }

    pub(super) fn reconnect_xy(
        &mut self,
        id: InstrumentId,
        previous: &DeviceState,
    ) -> Result<(), String> {
        let mut recorder = previous.clone();
        recorder.reconnect(self.voltage_connections(id)?)?;
        self.xy = Some(Box::new(recorder));
        Ok(())
    }
}

impl Editor {
    pub(super) fn control_xy(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
        control: Control,
    ) -> Result<(), String> {
        let rack = self.rack(session)?;
        let recorder = rack
            .devices
            .get_mut(&id)
            .and_then(|d| d.xy.as_deref_mut())
            .ok_or("Unknown XY recorder")?;
        match control {
            Control::Settings(settings) => recorder.configure(settings)?,
            Control::Pause(value) => recorder.pause(value),
            Control::Clear => recorder.clear(),
            Control::Reset => recorder.reset(),
        }
        rack.cancel()?;
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(())
    }

    pub(super) fn prepare_xy(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
    ) -> Result<Job, String> {
        let rack = self.rack(session)?;
        let mut recorder = rack
            .devices
            .get(&id)
            .and_then(|d| d.xy.clone())
            .filter(|r| !r.paused())
            .ok_or("Resume the XY recorder before acquiring")?;
        let settings = recorder.settings();
        let [x, y] = recorder
            .connections()
            .each_ref()
            .map(|lead| matches!(lead.port(), Port::Terminals([Some(_), Some(_)])));
        if !y || (!x && settings.axis == Axis::Signal) {
            return Err("Connect Y and, for signal mode, X".into());
        }
        let Engine::Waveform(clock, _) = rack.engine.as_ref().ok_or("Pending setup")? else {
            return Err("Select waveform mode".into());
        };
        let ticks = settings.ticks(clock.last().map(Frame::at_ps))?;
        let job = self.prepare_instrument_batch(session, &ticks)?;
        Ok(Job::samples(id, job, move |frames| {
            recorder.update(frames)?;
            Ok(Update::Xy(recorder))
        }))
    }
}
