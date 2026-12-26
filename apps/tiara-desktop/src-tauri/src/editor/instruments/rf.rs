//! An RF output is another sampled source on the shared waveform clock.
use super::{Device, Editor, Engine, Frame, InstrumentId, InstrumentMode, InstrumentSession, Rack};
use serde::{Deserialize, Serialize};
pub(super) use tiara_instrument_rf_generator::Generator as DeviceState;
use tiara_instrument_rf_generator::{Event, PulseStatus, Settings, scan};

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Control {
    Settings(Box<Settings>),
    LfOutput(bool),
    Scan(scan::Event),
    Event(Event),
    Output(bool),
    Reset,
    Sync,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Panel {
    enabled: bool,
    lf_enabled: bool,
    scan: Option<scan::Status>,
    settings: Settings,
    frequency_hz: Option<f64>,
    level_dbm: Option<f64>,
    point: Option<usize>,
    pulse: Option<PulseStatus>,
}

impl Panel {
    pub(super) fn new(source: &DeviceState, tick: u64) -> Self {
        Self {
            enabled: source.enabled(),
            lf_enabled: source.lf_enabled(),
            scan: source.scan_status(tick).ok(),
            settings: source.settings().clone(),
            frequency_hz: source.frequency_hz(tick).ok(),
            level_dbm: source.level_dbm(tick).ok(),
            point: source.point(tick).ok().flatten(),
            pulse: source.pulse_status(tick).ok(),
        }
    }
}

impl Device {
    pub(super) fn attach_rf(
        &mut self,
        mode: InstrumentMode,
        id: InstrumentId,
        settings: Settings,
    ) -> Result<(), String> {
        if !matches!(mode, InstrumentMode::Waveform) {
            return Err("Use waveform mode for RF".into());
        }
        let [lead, lf] = self.voltage_connections(id)?;
        let mut source = DeviceState::new(lead)?;
        source.configure(settings, 0)?;
        source.reconnect_lf(lf)?;
        self.rf = Some(Box::new(source));
        Ok(())
    }

    pub(super) fn reconnect_rf(
        &mut self,
        id: InstrumentId,
        previous: &DeviceState,
    ) -> Result<(), String> {
        let [lead, lf] = self.voltage_connections(id)?;
        let mut source = previous.clone();
        source.reconnect(lead)?;
        source.reconnect_lf(lf)?;
        self.rf = Some(Box::new(source));
        Ok(())
    }
}

impl Rack {
    pub(super) fn waveform_ps(&self) -> u64 {
        match &self.engine {
            Some(Engine::Waveform(clock, _)) => clock.last().map_or(0, Frame::at_ps),
            _ => 0,
        }
    }

    pub(super) fn carriers(&self) -> impl Iterator<Item = &DeviceState> {
        self.devices
            .values()
            .filter_map(|d| d.rf.as_deref())
            .filter(|source| source.driving())
    }
}

impl Editor {
    pub(super) fn control_rf(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
        control: Control,
    ) -> Result<(), String> {
        let rack = self.rack(session)?;
        let tick = rack.waveform_ps();
        let radio = rack
            .devices
            .get_mut(&id)
            .and_then(|d| d.rf.as_deref_mut())
            .ok_or("Unknown RF source")?;
        let mut updated = radio.clone();
        match control {
            Control::Settings(settings) => updated.configure(*settings, tick)?,
            Control::LfOutput(enabled) => updated.set_lf_enabled(enabled, tick)?,
            Control::Scan(event) => updated.scan_event(event, tick)?,
            Control::Event(event) => updated.event(event, tick)?,
            Control::Output(enabled) => updated.set_enabled(enabled, tick)?,
            Control::Sync => updated.sync(tick)?,
            Control::Reset => updated.reset(),
        }
        updated.max_step_ps()?;
        *radio = updated;
        rack.cancel()?;
        rack.restart_live_scopes();
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(())
    }
}
