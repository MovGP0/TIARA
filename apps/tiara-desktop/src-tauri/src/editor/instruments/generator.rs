//! DG1022Z source and shunt pairs join every waveform solve. Only controls
//! belong to preferences. Outputs are armed explicitly on the live circuit.
use super::{
    AcquisitionJob, Binding, Connection, DcDrive, Device, Editor, InstrumentChannel, InstrumentId,
    InstrumentMode, InstrumentSession, Rack,
};
#[cfg(feature = "desktop")]
use tiara_instrument_waveform_generator::{
    Axis, Channel, CounterControl, CounterPanel, CounterSettings, Entry, Relation, SyncOutput,
    Timing, Track,
};
use tiara_instrument_waveform_generator::{Counter, Generator, Settings};
use tiara_simulation::instrument::{DriveSchedule, LAST_TICK, MAX_SOURCE_STEPS};

mod counter;

#[derive(Debug, Clone)]
pub(super) struct DeviceState {
    pub(super) source: Generator,
    pub(super) input: Connection,
    pub(super) counter: Counter,
}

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
        let [one, two, input, sync_one, sync_two] = self.voltage_connections(id)?;
        let mut source = Generator::new([one, two])?;
        source.connect_sync([sync_one, sync_two])?;
        let mut counter = Counter::default();
        counter.configure(settings.counter)?;
        counter.connect(counter::connected(&input));
        source.configure(settings, 0)?;
        self.generator = Some(Box::new(DeviceState {
            source,
            input,
            counter,
        }));
        Ok(())
    }

    pub(super) fn reconnect_generator(
        &mut self,
        id: InstrumentId,
        previous: &DeviceState,
    ) -> Result<(), String> {
        let [one, two, input, sync_one, sync_two] = self.voltage_connections(id)?;
        let mut state = previous.clone();
        state.source.reconnect([one, two])?;
        state.source.connect_sync([sync_one, sync_two])?;
        if state.input != input {
            state.counter.connect(false);
            state.counter.connect(counter::connected(&input));
            state.input = input;
            state.source.set_counter_enabled(state.counter.enabled());
        }
        self.generator = Some(Box::new(state));
        Ok(())
    }

    pub(super) fn driving(&self) -> bool {
        #[cfg(feature = "desktop")]
        if self.active_pod() || self.rf.as_ref().is_some_and(|source| source.driving()) {
            return true;
        }
        self.generator
            .as_ref()
            .is_some_and(|g| g.source.enabled().contains(&true))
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
            .filter_map(|d| d.generator.as_ref().map(|g| &g.source))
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
        let state = rack
            .devices
            .get_mut(&id)
            .and_then(|d| d.generator.as_deref_mut())
            .ok_or("Unknown function generator")?;
        let source = &mut state.source;
        let mut updated = source.clone();
        let mut counter = state.counter.clone();
        let counter_only = matches!(control, Control::Counter(_) | Control::CounterSettings(_));
        match control {
            Control::Counter(action) => counter.control(action)?,
            Control::CounterSettings(settings) => {
                let mut next = source.settings().clone();
                next.counter = settings;
                updated.configure(next, at_ps)?;
            }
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
            Control::SyncOutput { channel, output } => {
                updated.set_sync_output(channel_index(channel)?, output)?;
            }
            Control::Sync => updated.sync(at_ps)?,
            Control::Reset => {
                updated.reset();
                counter.control(CounterControl::Off)?;
            }
        }
        counter.configure(updated.settings().counter)?;
        updated.set_counter_enabled(counter.enabled());
        updated.max_step_ps()?;
        // The counter borrows CH2's auxiliary connector, even while stopped.
        let affects_signal = if counter_only {
            source.enabled()[1]
                && source.sync_connected()[1]
                && source.sync_available()[1] != updated.sync_available()[1]
        } else {
            source.enabled().contains(&true) || updated.enabled().contains(&true)
        };
        state.counter = counter;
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
    Counter(CounterControl),
    CounterSettings(CounterSettings),
    Entry { channel: u16, value: Entry },
    Couple { axis: Axis, relation: Relation },
    Track(Track),
    Copy { from: u16 },
    Output { channel: u16, enabled: bool },
    Trigger { channel: u16 },
    External { channel: u16, high: bool },
    SyncOutput { channel: u16, output: SyncOutput },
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
    sync_connected: [bool; 2],
    sync_available: [bool; 2],
    sync_delay_allowed: [bool; 2],
    counter: CounterPanel,
    preview: [tiara_instrument_waveform_generator::Preview; 2],
}

#[cfg(feature = "desktop")]
impl Panel {
    pub(super) fn new(state: &DeviceState, at_ps: u64) -> Self {
        let source = &state.source;
        Self {
            counter: state.counter.panel(),
            settings: source.settings().clone(),
            rms_volts: source
                .settings()
                .channels
                .each_ref()
                .map(Channel::rms_volts),
            dbm: source.settings().channels.each_ref().map(Channel::dbm),
            enabled: source.enabled(),
            timing: source.timing(at_ps),
            sync_connected: source.sync_connected(),
            sync_available: source.sync_available(),
            sync_delay_allowed: source
                .settings()
                .channels
                .each_ref()
                .map(Channel::sync_delay_allowed),
            preview: source.preview(),
        }
    }
}
