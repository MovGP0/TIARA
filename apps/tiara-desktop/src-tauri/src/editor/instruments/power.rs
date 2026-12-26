//! Snapshot DC sources and meter loads together. Only the converged operating
//! point and its matching device states can be installed in the live rack.
use super::{
    AcquisitionJob, AcquisitionReply, ChannelId, DcDrive, Device, Editor, InstrumentId,
    InstrumentMode, InstrumentSession, Rack,
};
use serde::{Deserialize, Serialize};
use tiara_instrument_electronic_load::{
    Load, ProgramState, Reading as LoadReading, Settings as LoadSettings, TestState, Trigger,
};
use tiara_instrument_power_supply::{
    Channel, Cursor, DelayCursor, Reading, Settings, Supply, monitor, recorder, trigger,
};
use tiara_simulation::instrument::{DcSolution, dc_time, picoseconds};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Control<T> {
    Settings(T),
    Output { channel: u16, enabled: bool },
    Delayer { channel: u16, enabled: bool },
    Recorder(recorder::Control),
    Timer { channel: u16, enabled: bool },
    Trigger(Trigger),
    Short(bool),
    Display(tiara_instrument_electronic_load::waveform::Control),
    All(bool),
    Reset,
}

#[derive(Serialize)]
pub(super) struct SupplyPanel {
    settings: Settings,
    applied: [Channel; 3],
    timers: [Cursor; 3],
    delayers: [DelayCursor; 3],
    monitors: [monitor::Status; 3],
    recorder: recorder::Report,
    triggers: [trigger::Status; 4],
    enabled: [bool; 3],
    readings: [Reading; 3],
}

impl From<&Supply> for SupplyPanel {
    fn from(device: &Supply) -> Self {
        Self {
            settings: device.settings(),
            applied: device.applied(),
            timers: device.timers(),
            delayers: device.delayers(),
            monitors: device.monitors(),
            recorder: device.recorder(),
            triggers: device.triggers(),
            enabled: device.enabled(),
            readings: device.readings(),
        }
    }
}

#[derive(Serialize)]
pub(super) struct LoadPanel {
    settings: LoadSettings,
    enabled: [bool; 1],
    readings: [LoadReading; 1],
    program: ProgramState,
    test: TestState,
    short: bool,
    waveform: tiara_instrument_electronic_load::waveform::Panel,
}

impl From<&Load> for LoadPanel {
    fn from(device: &Load) -> Self {
        Self {
            program: device.program(),
            test: device.test(),
            short: device.shorted(),
            waveform: device.waveform(),
            settings: device.settings(),
            enabled: device.enabled(),
            readings: device.readings(),
        }
    }
}

impl Device {
    pub(super) const fn regulated(&self) -> bool {
        self.supply.is_some() || self.load.is_some()
    }

    pub(super) fn attach_load(
        &mut self,
        mode: InstrumentMode,
        id: InstrumentId,
        settings: LoadSettings,
    ) -> Result<(), String> {
        if !matches!(mode, InstrumentMode::Dc) {
            return Err("The electronic load needs a DC session".into());
        }
        let [power, sense] = self.voltage_connections(id)?;
        let mut load = Load::new([power])?;
        load.set_sense(sense)?;
        load.configure(settings)?;
        self.load = Some(Box::new(load));
        Ok(())
    }

    pub(super) fn reconnect_load(&mut self, id: InstrumentId, prior: &Load) -> Result<(), String> {
        let mut load = prior.clone();
        let [power, sense] = self.voltage_connections(id)?;
        load.reconnect([power])?;
        load.set_sense(sense)?;
        self.load = Some(Box::new(load));
        Ok(())
    }

    pub(super) fn attach_supply(
        &mut self,
        mode: InstrumentMode,
        id: InstrumentId,
        settings: Settings,
    ) -> Result<(), String> {
        if !matches!(mode, InstrumentMode::Dc) {
            return Err("The power supply needs a DC session".into());
        }
        let [a, b, c, d0, d1, d2, d3] = self.voltage_connections(id)?;
        let mut supply = Supply::new([a, b, c])?;
        supply.set_digital([d0, d1, d2, d3])?;
        supply.configure(settings)?;
        self.supply = Some(Box::new(supply));
        Ok(())
    }

    pub(super) fn reconnect_supply(
        &mut self,
        id: InstrumentId,
        prior: &Supply,
    ) -> Result<(), String> {
        let mut supply = prior.clone();
        let [a, b, c, d0, d1, d2, d3] = self.voltage_connections(id)?;
        supply.reconnect([a, b, c])?;
        supply.set_digital([d0, d1, d2, d3])?;
        self.supply = Some(Box::new(supply));
        Ok(())
    }
}

impl Editor {
    pub(super) fn control_load(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
        control: Control<LoadSettings>,
    ) -> Result<(), String> {
        let rack = self.rack(session)?;
        let load = rack
            .devices
            .get_mut(&id)
            .and_then(|d| d.load.as_deref_mut())
            .ok_or("Unknown electronic load")?;
        match control {
            Control::Settings(settings) => load.configure(settings)?,
            Control::Output { channel, enabled } => {
                let index = channel.checked_sub(1).ok_or("Use load channel 1")?;
                load.set_enabled(usize::from(index), enabled)?;
            }
            Control::Trigger(source) => load.trigger(source)?,
            Control::Short(enabled) => load.set_short(enabled)?,
            Control::Display(display) => load.display(display)?,
            Control::All(enabled) => load.set_all(enabled)?,
            Control::Timer { .. } | Control::Delayer { .. } | Control::Recorder(_) => {
                return Err("Select a power supply for this control".into());
            }
            Control::Reset => load.reset(),
        }
        rack.cancel()?;
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(())
    }

    pub(super) fn control_supply(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
        control: Control<Settings>,
    ) -> Result<(), String> {
        let rack = self.rack(session)?;
        let supply = rack
            .devices
            .get_mut(&id)
            .and_then(|d| d.supply.as_deref_mut())
            .ok_or("Unknown power supply")?;
        match control {
            Control::Settings(settings) => supply.configure(settings)?,
            Control::Output { channel, enabled } => {
                let index = channel
                    .checked_sub(1)
                    .ok_or("Use supply channel 1, 2 or 3")?;
                supply.set_enabled(usize::from(index), enabled)?;
            }
            Control::Trigger(_) | Control::Short(_) | Control::Display(_) => {
                return Err("Select an electronic load for this control".into());
            }
            Control::All(enabled) => supply.set_all(enabled)?,
            Control::Timer { channel, enabled } => {
                let index = channel
                    .checked_sub(1)
                    .ok_or("Use supply channel 1, 2 or 3")?;
                supply.set_timer(usize::from(index), enabled)?;
            }
            Control::Delayer { channel, enabled } => {
                let index = channel
                    .checked_sub(1)
                    .ok_or("Use supply channel 1, 2 or 3")?;
                supply.set_delayer(usize::from(index), enabled)?;
            }
            Control::Recorder(control) => supply.record(control)?,
            Control::Reset => supply.reset(),
        }
        rack.cancel()?;
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(())
    }
}

#[derive(Default)]
struct Devices {
    supplies: Vec<(InstrumentId, Box<Supply>)>,
    loads: Vec<(InstrumentId, Box<Load>)>,
}

pub struct Job {
    acquisition: AcquisitionJob,
    held: Vec<DcDrive>,
    tick: u64,
    devices: Devices,
}

pub struct Completed {
    reply: AcquisitionReply,
    devices: Devices,
}

impl Rack {
    pub(super) fn prepare_power(
        &mut self,
        id: InstrumentId,
        advance_ps: Option<u64>,
    ) -> Result<Job, String> {
        let owner = self.devices.get(&id).ok_or("Unknown DC instrument")?;
        if !owner.regulated()
            && owner
                .bench
                .as_ref()
                .and_then(|b| b.meter.as_ref())
                .and_then(tiara_instrument_multimeter::Meter::next_trigger)
                .is_none()
        {
            return Err("Select a connected instrument and release Hold".into());
        }
        let (held, mut probes) = self.connections()?;
        let mut devices = Devices::default();
        let mut step_ps = 1_000_000_000;
        let mut dynamic = false;
        for (&key, d) in &self.devices {
            if let Some(load) = &d.load {
                let settings = load.settings();
                if load.enabled()[0] && settings.dynamic {
                    dynamic = true;
                    step_ps = step_ps.min(picoseconds(
                        settings.low_seconds.min(settings.high_seconds) / 10.0,
                    )?);
                }
                devices.loads.push((key, load.clone()));
            }
            if let Some(supply) = &d.supply {
                devices.supplies.push((key, supply.clone()));
            }
            if d.regulated() {
                // Keep a high-impedance sense input across each physical lead.
                // A protection trip can remove the last branch while settling.
                for lead in &d.probes {
                    probes.push(key.circuit.connect(
                        ChannelId {
                            instrument: key,
                            channel: 100 + lead.channel().channel,
                        },
                        lead.port().clone(),
                    )?);
                }
            }
        }
        let last = self
            .clock_mut()?
            .last()
            .map(tiara_simulation::instrument::Frame::at_ps);
        // Manual advances cap the next acquisition instead of skipping
        // earlier timer edges, load transitions or meter conversions.
        if let Some(delta) = advance_ps {
            if delta == 0 || delta > dc_time::LAST_TICK - last.unwrap_or(0) {
                return Err("Step must advance the DC clock within 1000000 seconds".into());
            }
            step_ps = if dynamic { step_ps.min(delta) } else { delta };
        }
        let tick = devices
            .next_tick(
                last,
                step_ps,
                dynamic || advance_ps.is_some(),
                self.next_bench_trigger(last.unwrap_or(0)),
            )
            .min(dc_time::LAST_TICK);
        let drives = devices.drives(tick, &held)?;
        if drives.is_empty() && probes.is_empty() {
            return Err("Connect a DC instrument before acquiring".into());
        }
        let acquisition = self.clock_mut()?.prepare_batch(&[tick], drives, probes)?;
        Ok(Job {
            acquisition,
            held,
            tick,
            devices,
        })
    }
}

impl Devices {
    // Visit every timer edge, including submillisecond groups. Between
    // edges, dynamic loads and pending meter triggers still get their turns.
    fn next_tick(&self, last: Option<u64>, step: u64, bounded: bool, trigger: Option<u64>) -> u64 {
        let start = last.map_or(0, |t| t + 1);
        let normal = last.map_or(0, |t| t + step);
        let boundary = self
            .supplies
            .iter()
            .filter_map(|(_, s)| s.next_event(start))
            .chain(
                self.loads
                    .iter()
                    .filter_map(|(_, load)| load.next_event(start)),
            )
            .min();
        let Some(at) = boundary else {
            return if bounded {
                trigger.map_or(normal, |t| t.min(normal))
            } else {
                normal.max(trigger.unwrap_or(0))
            };
        };
        let due = trigger.map_or(at, |t| t.min(at));
        if bounded { due.min(normal) } else { due }
    }

    fn drives(&self, tick: u64, held: &[DcDrive]) -> Result<Vec<DcDrive>, String> {
        let mut drives = held.to_vec();
        for (_, supply) in &self.supplies {
            drives.extend(supply.drives(tick)?);
        }
        for (_, load) in &self.loads {
            drives.extend(load.drives(tick)?);
        }
        Ok(drives)
    }

    fn feedback(&mut self, tick: u64, point: &DcSolution) -> Result<bool, String> {
        let mut retry = false;
        let mut shutdown = false;
        for (_, supply) in &mut self.supplies {
            let before = supply.readings();
            retry |= supply.regulate(tick, |channel| point.terminal(channel))?;
            shutdown |= before
                .into_iter()
                .zip(supply.readings())
                .any(|(old, new)| old.trip.is_none() && new.trip.is_some());
        }
        if shutdown {
            for (_, load) in &mut self.loads {
                load.source_shutdown(tick, |channel| point.terminal(channel));
            }
        }
        // A supply can move into current limit. Only a settled source
        // voltage should count towards the load's power protection.
        if !retry {
            for (_, load) in &mut self.loads {
                retry |= load.regulate(tick, |channel| point.terminal(channel))?;
            }
        }
        if !retry {
            for (_, supply) in &mut self.supplies {
                retry |= supply.commit_monitors() || supply.commit_delays();
            }
        }
        // A shared digital net must be solved with the new output voltage
        // before any receiver can classify it as a level or an edge.
        if !retry {
            for (_, supply) in &mut self.supplies {
                retry |= supply.drive_triggers(tick)?;
            }
        }
        if !retry {
            for (_, supply) in &mut self.supplies {
                retry |= supply.sample_triggers(tick, |channel| point.terminal(channel))?;
            }
        }
        // Do not advance a test while a neighboring load is still iterating.
        if !retry {
            for (_, load) in &mut self.loads {
                retry |= load.commit();
            }
        }
        if !retry {
            for (_, load) in &mut self.loads {
                load.capture(tick);
            }
            for (_, supply) in &mut self.supplies {
                supply.capture(tick)?;
            }
        }
        Ok(retry)
    }
}

impl Job {
    pub(super) fn execute(self) -> Completed {
        let Self {
            acquisition,
            held,
            tick,
            mut devices,
        } = self;
        let reply = acquisition.execute_regulated(|point| {
            if devices.feedback(tick, point)? {
                Ok(Some(devices.drives(tick, &held)?))
            } else {
                Ok(None)
            }
        });
        Completed { reply, devices }
    }
}

impl Completed {
    pub(super) fn accept(
        self,
        editor: &mut Editor,
        session: InstrumentSession,
    ) -> Result<(), String> {
        editor.finish_instrument_batch(session, self.reply)?;
        let rack = editor.rack(session)?;
        for (id, supply) in self.devices.supplies {
            rack.devices
                .get_mut(&id)
                .ok_or("Power supply removed")?
                .supply = Some(supply);
        }
        for (id, load) in self.devices.loads {
            rack.devices
                .get_mut(&id)
                .ok_or("Electronic load removed")?
                .load = Some(load);
        }
        Ok(())
    }
}
