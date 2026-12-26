//! DG1022Z source and shunt pairs join every waveform solve. Only controls
//! belong to preferences. Outputs are armed explicitly on the live circuit.
use super::{
    AcquisitionJob, Binding, Connection, DcDrive, Device, Editor, InstrumentChannel, InstrumentId,
    InstrumentMode, InstrumentSession, Rack,
};
use tiara_instrument_waveform_generator::{Generator, Settings};
use tiara_simulation::instrument::LAST_TICK;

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
        if self.active_pod() || self.rf.as_ref().is_some_and(|source| source.enabled()) {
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
            sources.push(source.clone());
        }
        #[cfg(feature = "desktop")]
        let held = self.pod_steps(*ticks.last().ok_or("Missing waveform ticks")?)?;
        #[cfg(not(feature = "desktop"))]
        let held = Vec::new();
        self.clock_mut()?
            .prepare_stepped_batch(ticks, drives, probes, step_ps, held, move |tick| {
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
            Control::Output { channel, enabled } => {
                let index = channel
                    .checked_sub(1)
                    .ok_or("Use generator channel 1 or 2")?;
                updated.set_enabled(usize::from(index), enabled, at_ps)?;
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
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Control {
    Settings(Box<Settings>),
    Output { channel: u16, enabled: bool },
    Sync,
    Reset,
}

#[cfg(feature = "desktop")]
#[derive(serde::Serialize)]
pub struct Panel {
    settings: Settings,
    enabled: [bool; 2],
    preview: [tiara_instrument_waveform_generator::Preview; 2],
}

#[cfg(feature = "desktop")]
impl From<&Generator> for Panel {
    fn from(source: &Generator) -> Self {
        Self {
            settings: source.settings().clone(),
            enabled: source.enabled(),
            preview: source.preview(),
        }
    }
}
