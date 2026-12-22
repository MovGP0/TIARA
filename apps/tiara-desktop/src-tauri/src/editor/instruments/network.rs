use super::{
    Device, Editor, InstrumentId, InstrumentMode, InstrumentSession,
    analysis::{Job, Update},
};
use serde::{Deserialize, Serialize};
pub(super) use tiara_instrument_network_analyzer::Analyzer as DeviceState;
use tiara_instrument_network_analyzer::{Settings, Trace};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Control {
    Settings(Settings),
    Calibrate,
    Reset,
}

#[derive(Serialize)]
pub(super) struct Panel {
    settings: Settings,
    trace: Option<Trace>,
}

impl From<&DeviceState> for Panel {
    fn from(device: &DeviceState) -> Self {
        Self {
            settings: device.settings(),
            trace: device.trace().cloned(),
        }
    }
}

impl Device {
    pub(super) fn attach_network(
        &mut self,
        mode: InstrumentMode,
        id: InstrumentId,
        settings: Settings,
    ) -> Result<(), String> {
        if !matches!(mode, InstrumentMode::Waveform) {
            return Err("Use waveform mode for network acquisition".into());
        }
        let mut analyzer = DeviceState::new(self.voltage_connections(id)?)?;
        analyzer.configure(settings)?;
        self.network = Some(Box::new(analyzer));
        Ok(())
    }

    pub(super) fn reconnect_network(
        &mut self,
        id: InstrumentId,
        previous: &DeviceState,
    ) -> Result<(), String> {
        let mut analyzer = previous.clone();
        analyzer.reconnect(self.voltage_connections(id)?)?;
        self.network = Some(Box::new(analyzer));
        Ok(())
    }
}

impl Editor {
    pub(super) fn control_network(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
        control: Control,
    ) -> Result<(), String> {
        let rack = self.rack(session)?;
        let analyzer = rack
            .devices
            .get_mut(&id)
            .and_then(|d| d.network.as_deref_mut())
            .ok_or("Unknown network analyzer")?;
        match control {
            Control::Settings(settings) => analyzer.configure(settings)?,
            Control::Calibrate => analyzer.calibrate()?,
            Control::Reset => analyzer.reset(),
        }
        rack.cancel()?;
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(())
    }

    pub(super) fn prepare_network(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
    ) -> Result<Job, String> {
        let rack = self.rack(session)?;
        let mut analyzer = rack
            .devices
            .get(&id)
            .and_then(|d| d.network.clone())
            .ok_or("Unknown network analyzer")?;
        Job::passive(rack, id, move |deck| {
            analyzer.sweep(deck)?;
            Ok(Update::Network(analyzer))
        })
    }
}
