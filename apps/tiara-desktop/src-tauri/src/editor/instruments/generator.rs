//! DG1022Z source and shunt pairs join every waveform solve. Only controls
//! belong to preferences. Outputs are armed explicitly on the live circuit.
use super::{
    AcquisitionJob, Binding, Connection, DcDrive, Device, Editor, InstrumentChannel, InstrumentId,
    InstrumentMode, InstrumentSession, Rack,
};
#[cfg(feature = "desktop")]
use tiara_instrument_waveform_generator::{Axis, Channel, Entry, Relation, Timing, Track};
use tiara_instrument_waveform_generator::{Generator, Settings};
use tiara_simulation::instrument::{DriveSchedule, LAST_TICK, MAX_SOURCE_STEPS};

impl Device {
    pub(super) fn attach_generator(
        &mut self,
        mode: InstrumentMode,
        id: InstrumentId,
        settings: Settings,
    ) -> Result<(), String> {
        if !matches!(mode, InstrumentMode::Waveform) {
            return Err("The function generator requires a waveform instrument session".into());
        }
        let mut generator = Generator::new(self.voltage_connections(id)?)?;
        generator.configure(settings, 0)?;
        self.generator = Some(Box::new(generator));
        Ok(())
    }

    pub(super) fn reconnect_generator(
        &mut self,
        id: InstrumentId,
        previous: &Generator,
    ) -> Result<(), String> {
        let mut generator = previous.clone();
        generator.reconnect(self.voltage_connections(id)?)?;
        self.generator = Some(Box::new(generator));
        Ok(())
    }

    pub(super) fn driving(&self) -> bool {
        #[cfg(feature = "desktop")]
        if self.active_pod() || self.rf.as_ref().is_some_and(|source| source.driving()) {
            return true;
        }
        self.generator
            .as_ref()
            .is_some_and(|g| g.enabled().contains(&true))
    }
}

impl Rack {
    pub(super) fn prepare_waveforms(
        &mut self,
        ticks: &[u64],
        drives: Vec<DcDrive>,
        probes: Vec<Connection>,
    ) -> Result<AcquisitionJob, String> {
        let start = self.clock_mut()?.last().map_or(0, super::Frame::at_ps);
        let end = *ticks.last().ok_or("Missing waveform ticks")?;
        let mut stops = std::collections::BTreeSet::new();
        let mut sources = Vec::new();
        let mut step_ps = LAST_TICK;
        #[cfg(feature = "desktop")]
        let carriers: Vec<_> = self.carriers().cloned().collect();
        #[cfg(feature = "desktop")]
        for source in &carriers {
            if let Some(step) = source.max_step_ps()? {
                // Use two integration steps per carrier sample to limit
                // backward Euler attenuation through reactive RF loads.
                step_ps = step_ps.min((step / 2).max(1));
            }
        }
        for source in self
            .devices
            .values()
            .filter(|d| d.driving())
            .filter_map(|d| d.generator.as_deref())
        {
            if let Some(step) = source.max_step_ps()? {
                step_ps = step_ps.min(step);
            }
            stops.extend(source.integration_ticks(start, end)?);
            if stops.len() as u64 > MAX_SOURCE_STEPS {
                return Err("Too many generator transitions. Reduce the observation window".into());
            }
            sources.push(source.clone());
        }
        #[cfg(feature = "desktop")]
        let held = self.pod_steps(end)?;
        #[cfg(not(feature = "desktop"))]
        let held = Vec::new();
        let schedule = DriveSchedule {
            max_step_ps: step_ps,
            held,
            stops: stops.into_iter().collect(),
        };
        self.clock_mut()?
            .prepare_scheduled_batch(ticks, drives, probes, schedule, move |tick| {
                let mut outputs = Vec::new();
                #[cfg(feature = "desktop")]
                for source in &carriers {
                    outputs.extend(source.drives(tick)?);
                }
                for source in &sources {
                    outputs.extend(source.drives(tick)?);
                }
                Ok(outputs)
            })
    }
}

impl Editor {
    /// Connect two independently switched generator outputs to a waveform session.
    ///
    /// # Errors
    /// Rejects invalid settings, ports, channels and stale sessions.
    pub fn add_generator(
        &mut self,
        session: InstrumentSession,
        channels: &[InstrumentChannel],
        settings: Settings,
    ) -> Result<InstrumentId, String> {
        self.bind_device(session, channels, Binding::AddGenerator(Box::new(settings)))
    }

    #[cfg(feature = "desktop")]
    pub(super) fn control_generator(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
        control: Control,
    ) -> Result<(), String> {
        let rack = self.rack(session)?;
        let at_ps = rack.clock_mut()?.last().map_or(0, super::Frame::at_ps);
        let source = rack
            .devices
            .get_mut(&id)
            .and_then(|d| d.generator.as_deref_mut())
            .ok_or("Unknown function generator")?;
        let mut updated = source.clone();
        match control {
            Control::Settings(settings) => updated.configure(*settings, at_ps)?,
            Control::Entry { channel, value } => {
                let mut settings = updated.settings().clone();
                settings.channels[channel_index(channel)?].apply_entry(value)?;
                updated.configure(settings, at_ps)?;
            }
            Control::Couple { axis, relation } => updated.couple(axis, relation, at_ps)?,
            Control::Track(mode) => updated.track(mode, at_ps)?,
            Control::Copy { from } => updated.copy_channel(channel_index(from)?, at_ps)?,
            Control::Output { channel, enabled } => {
                updated.set_enabled(channel_index(channel)?, enabled, at_ps)?;
            }
            Control::Trigger { channel } => updated.trigger(channel_index(channel)?, at_ps)?,
            Control::External { channel, high } => {
                updated.set_external(channel_index(channel)?, high, at_ps)?;
            }
            Control::Sync => updated.sync(at_ps)?,
            Control::Reset => updated.reset(),
        }
        updated.max_step_ps()?;
        let affects_signal = source.enabled().contains(&true) || updated.enabled().contains(&true);
        *source = updated;
        if affects_signal {
            rack.restart_live_scopes();
        }
        rack.cancel()?;
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(())
    }
}

#[cfg(feature = "desktop")]
fn channel_index(channel: u16) -> Result<usize, String> {
    match channel {
        1 | 2 => Ok(usize::from(channel - 1)),
        _ => Err("Use generator channel 1 or 2".into()),
    }
}

#[cfg(feature = "desktop")]
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Control {
    Settings(Box<Settings>),
    Entry { channel: u16, value: Entry },
    Couple { axis: Axis, relation: Relation },
    Track(Track),
    Copy { from: u16 },
    Output { channel: u16, enabled: bool },
    Trigger { channel: u16 },
    External { channel: u16, high: bool },
    Sync,
    Reset,
}

#[cfg(feature = "desktop")]
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Panel {
    settings: Settings,
    rms_volts: [Option<f64>; 2],
    dbm: [Option<f64>; 2],
    enabled: [bool; 2],
    timing: [Timing; 2],
    preview: [tiara_instrument_waveform_generator::Preview; 2],
}

#[cfg(feature = "desktop")]
impl Panel {
    pub(super) fn new(source: &Generator, at_ps: u64) -> Self {
        Self {
            settings: source.settings().clone(),
            rms_volts: source
                .settings()
                .channels
                .each_ref()
                .map(Channel::rms_volts),
            dbm: source.settings().channels.each_ref().map(Channel::dbm),
            enabled: source.enabled(),
            timing: source.timing(at_ps),
            preview: source.preview(),
        }
    }
}
