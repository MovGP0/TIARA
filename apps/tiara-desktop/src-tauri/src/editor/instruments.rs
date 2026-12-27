//! Each document owns an instrument clock and the devices attached to it.
//! Workers receive snapshots. Only the matching circuit and scope accept results.

use std::{
    collections::BTreeMap,
    sync::Arc,
    sync::atomic::{AtomicU64, Ordering},
};
use tiara_simulation::instrument::{
    Acquisition, AcquisitionJob, AcquisitionReply, ChannelId, CircuitId, Connection, DcDrive,
    Frame, ImpedanceTest, InstrumentId,
};

use super::{Editor, context::DocumentContext};

#[cfg(feature = "desktop")]
mod analysis;
mod bench;
mod generator;
mod impedance;
#[cfg(feature = "desktop")]
mod logic;
#[cfg(feature = "desktop")]
mod network;
#[cfg(feature = "desktop")]
mod power;
mod quick;
#[cfg(feature = "desktop")]
mod rf;
mod scope;
#[cfg(feature = "desktop")]
mod signal;
#[cfg(feature = "desktop")]
mod spectrum;
#[cfg(feature = "desktop")]
mod xy;
pub(super) use impedance::{MeterInfo, meter_info};
pub(super) use quick::{QuickInfo, quick_info};
#[cfg(feature = "desktop")]
pub mod ipc;
pub use impedance::{ImpedanceJob, ImpedanceReadings, ImpedanceReply};
mod ports;
mod setup;
pub use ports::{InstrumentChannel, InstrumentPort, Terminal};
pub use setup::{InstrumentMode, InstrumentSetup, PreparedInstruments};

/// Keep the same pin order as the symbol, independent of rotation and mirroring.
/// A floating signal or reference must never silently become a ground lead.
pub(super) fn connected_terminals(
    document: &tiara_circuit::schematic_document::Document,
) -> BTreeMap<u32, Vec<bool>> {
    let mut instruments = document
        .parts()
        .iter()
        .filter(|part| !part.hidden && tiara_circuit::draft_symbols::is_instrument(&part.kind))
        .peekable();
    if instruments.peek().is_none() {
        return BTreeMap::new();
    }
    let connected = tiara_circuit::netlist::nets(document)
        .into_iter()
        .filter(|net| !net.is_a_bus)
        .flat_map(|net| net.pins)
        .collect::<std::collections::BTreeSet<_>>();
    instruments
        .map(|part| {
            let pins = part
                .pins
                .iter()
                .map(|pin| connected.contains(&(part.id, pin.name.clone())))
                .collect();
            (part.id.number(), pins)
        })
        .collect()
}

// Stock meters use the u32 part number as their instance.
static NEXT_INSTANCE: AtomicU64 = AtomicU64::new(1 << 32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstrumentSession {
    pub(super) circuit: CircuitId,
    serial: u64,
}

#[derive(Debug, Clone, Default)]
struct Device {
    #[cfg(feature = "desktop")]
    xy: Option<Box<xy::DeviceState>>,
    #[cfg(feature = "desktop")]
    signal: Option<Box<signal::DeviceState>>,
    #[cfg(feature = "desktop")]
    network: Option<Box<network::DeviceState>>,
    #[cfg(feature = "desktop")]
    spectrum: Option<Box<spectrum::DeviceState>>,
    #[cfg(feature = "desktop")]
    rf: Option<Box<rf::DeviceState>>,
    #[cfg(feature = "desktop")]
    pattern: Option<Box<logic::Pattern>>,
    #[cfg(feature = "desktop")]
    analyzer: Option<Box<logic::analyzer::Analyzer>>,
    #[cfg(feature = "desktop")]
    supply: Option<Box<tiara_instrument_power_supply::Supply>>,
    #[cfg(feature = "desktop")]
    load: Option<Box<tiara_instrument_electronic_load::Load>>,
    bench: Option<bench::Bench>,
    generator: Option<Box<generator::DeviceState>>,
    scope: Option<Box<tiara_instrument_oscilloscope::Scope>>,
    monitor: Option<Box<scope::Monitor>>,
    quick: Vec<quick::Meter>,
    displays: Vec<impedance::Display>,
    drives: Vec<DcDrive>,
    probes: Vec<Connection>,
    tests: Vec<ImpedanceTest>,
}

enum Binding {
    #[cfg(feature = "desktop")]
    AddXy(tiara_instrument_xy_recorder::Settings),
    #[cfg(feature = "desktop")]
    AddSignal(tiara_instrument_signal_analyzer::Settings),
    #[cfg(feature = "desktop")]
    AddNetwork(tiara_instrument_network_analyzer::Settings),
    #[cfg(feature = "desktop")]
    AddSpectrum(tiara_instrument_spectrum_analyzer::Settings),
    #[cfg(feature = "desktop")]
    AddRf(Box<tiara_instrument_rf_generator::Settings>),
    #[cfg(feature = "desktop")]
    AddPattern(Box<tiara_instrument_pattern_generator::Settings>),
    #[cfg(feature = "desktop")]
    AddAnalyzer(Box<tiara_instrument_logic_analyzer::Settings>),
    #[cfg(feature = "desktop")]
    AddSupply(tiara_instrument_power_supply::Settings),
    #[cfg(feature = "desktop")]
    AddLoad(tiara_instrument_electronic_load::Settings),
    Add,
    AddGenerator(Box<tiara_instrument_waveform_generator::Settings>),
    AddScope(Box<tiara_instrument_oscilloscope::Settings>),
    Update(InstrumentId),
}

#[derive(Debug)]
enum Engine {
    #[cfg(feature = "desktop")]
    Logic(Box<logic::Circuit>),
    Samples(Acquisition),
    Waveform(Acquisition, Waveform),
    Quick(Acquisition, u64),
    Impedance(impedance::Bridge),
}

#[derive(Debug)]
struct Waveform {
    interval: Result<u64, String>,
    #[cfg(feature = "desktop")]
    counter_interval: Result<Option<u64>, String>,
    #[cfg(feature = "desktop")]
    sweep: analysis::Sweep,
}

#[derive(Debug)]
pub(super) struct Rack {
    session: InstrumentSession,
    context: DocumentContext,
    mode: InstrumentMode,
    engine: Option<Engine>,
    devices: BTreeMap<InstrumentId, Device>,
}

impl Editor {
    pub(super) fn clear_instruments(&mut self) {
        self.instruments = None;
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
    }

    fn reconcile_instruments(&mut self) {
        if self
            .instruments
            .as_ref()
            .is_some_and(|rack| !rack.context.is_current(self))
        {
            self.clear_instruments();
        }
    }

    fn rack(&mut self, session: InstrumentSession) -> Result<&mut Rack, String> {
        self.reconcile_instruments();
        self.instruments
            .as_deref_mut()
            .filter(|rack| rack.session == session)
            .ok_or_else(|| "The instrument circuit, scope or session changed".into())
    }

    /// # Errors
    /// Refuses a late setup or a failed deck. A setup can only be installed once.
    pub fn finish_instruments(
        &mut self,
        setup: PreparedInstruments,
    ) -> Result<InstrumentSession, String> {
        let rack = self.rack(setup.session)?;
        match setup.engine {
            Ok(engine) => rack.engine = Some(engine),
            Err(why) => {
                self.clear_instruments();
                return Err(why);
            }
        }
        Ok(setup.session)
    }

    /// # Errors
    /// Refuses stale sessions and disconnected or ambiguous channels.
    pub fn add_instrument(
        &mut self,
        session: InstrumentSession,
        channels: &[InstrumentChannel],
    ) -> Result<InstrumentId, String> {
        self.bind_device(session, channels, Binding::Add)
    }

    /// Attach differential voltage probes to CH1 through CH4. Omitted probes are open.
    ///
    /// # Errors
    /// Rejects non-waveform sessions, invalid probes or invalid scope settings.
    pub fn add_scope(
        &mut self,
        session: InstrumentSession,
        channels: &[InstrumentChannel],
        settings: tiara_instrument_oscilloscope::Settings,
    ) -> Result<InstrumentId, String> {
        self.bind_device(session, channels, Binding::AddScope(Box::new(settings)))
    }

    /// Replace all connections for one instrument. An empty set disconnects it.
    ///
    /// # Errors
    /// Refuses a stale device or invalid port without replacing working connections.
    pub fn update_instrument(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
        channels: &[InstrumentChannel],
    ) -> Result<(), String> {
        self.bind_device(session, channels, Binding::Update(id))?;
        Ok(())
    }

    fn bind_device(
        &mut self,
        session: InstrumentSession,
        channels: &[InstrumentChannel],
        binding: Binding,
    ) -> Result<InstrumentId, String> {
        let rack = self.rack(session)?;
        let new = !matches!(binding, Binding::Update(_));
        let id = match binding {
            Binding::Update(id) => id,
            _ => InstrumentId {
                circuit: session.circuit,
                instance: NEXT_INSTANCE.fetch_add(1, Ordering::Relaxed),
            },
        };
        if id.circuit != session.circuit || rack.devices.contains_key(&id) == new {
            return Err("Unknown or duplicate instrument".into());
        }
        if rack
            .devices
            .get(&id)
            .is_some_and(|device| device.bench.is_some())
        {
            return Err("Update the multimeter function and leads together".into());
        }
        let mut device = Device::resolve(rack, id, channels, &binding)?;
        match binding {
            #[cfg(feature = "desktop")]
            Binding::AddXy(settings) => device.attach_xy(rack.mode, id, settings)?,
            #[cfg(feature = "desktop")]
            Binding::AddSignal(settings) => device.attach_signal(rack.mode, id, settings)?,
            #[cfg(feature = "desktop")]
            Binding::AddNetwork(settings) => device.attach_network(rack.mode, id, settings)?,
            #[cfg(feature = "desktop")]
            Binding::AddSpectrum(settings) => device.attach_spectrum(rack.mode, id, settings)?,
            #[cfg(feature = "desktop")]
            Binding::AddRf(settings) => device.attach_rf(rack.mode, id, *settings)?,
            #[cfg(feature = "desktop")]
            Binding::AddPattern(settings) => device.attach_pattern(rack, settings)?,
            #[cfg(feature = "desktop")]
            Binding::AddAnalyzer(settings) => device.attach_analyzer(rack, *settings)?,
            #[cfg(feature = "desktop")]
            Binding::AddSupply(settings) => device.attach_supply(rack.mode, id, settings)?,
            #[cfg(feature = "desktop")]
            Binding::AddLoad(settings) => device.attach_load(rack.mode, id, settings)?,
            Binding::AddScope(settings) => device.attach_scope(rack.mode, id, &settings)?,
            Binding::AddGenerator(settings) => device.attach_generator(rack.mode, id, *settings)?,
            Binding::Update(_) => {
                #[cfg(feature = "desktop")]
                if let Some(previous) = &rack.devices[&id].xy {
                    device.reconnect_xy(id, previous)?;
                }
                #[cfg(feature = "desktop")]
                if let Some(previous) = &rack.devices[&id].signal {
                    device.reconnect_signal(id, previous)?;
                }
                #[cfg(feature = "desktop")]
                if let Some(previous) = &rack.devices[&id].network {
                    device.reconnect_network(id, previous)?;
                }
                #[cfg(feature = "desktop")]
                if let Some(previous) = &rack.devices[&id].spectrum {
                    device.reconnect_spectrum(id, previous)?;
                }
                #[cfg(feature = "desktop")]
                if let Some(previous) = &rack.devices[&id].rf {
                    device.reconnect_rf(id, previous)?;
                }
                #[cfg(feature = "desktop")]
                if let Some(analyzer) = &rack.devices[&id].analyzer {
                    device.attach_analyzer(rack, analyzer.settings.clone())?;
                }
                #[cfg(feature = "desktop")]
                if let Some(pattern) = &rack.devices[&id].pattern {
                    device.attach_pattern(rack, pattern.settings.clone())?;
                }
                #[cfg(feature = "desktop")]
                if let Some(supply) = &rack.devices[&id].supply {
                    device.reconnect_supply(id, supply)?;
                }
                #[cfg(feature = "desktop")]
                if let Some(load) = &rack.devices[&id].load {
                    device.reconnect_load(id, load)?;
                }
                if let Some(scope) = &rack.devices[&id].scope {
                    device.reconnect_scope(id, scope)?;
                    device.monitor = rack.devices[&id]
                        .monitor
                        .as_deref()
                        .map(scope::Monitor::empty)
                        .map(Box::new);
                }
                if let Some(generator) = &rack.devices[&id].generator {
                    device.reconnect_generator(id, generator)?;
                }
            }
            Binding::Add => {}
        }
        rack.cancel()?;
        if let Some(previous) = rack.devices.insert(id, device) {
            rack.changed(&previous);
        }
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(id)
    }

    /// # Errors
    /// Refuses a stale device. Closing one device keeps the clock and its other devices.
    pub fn remove_instrument(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
    ) -> Result<(), String> {
        let rack = self.rack(session)?;
        let previous = rack.devices.remove(&id).ok_or("Unknown instrument")?;
        rack.changed(&previous);
        rack.cancel()?;
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(())
    }

    /// Run the returned job outside the workspace lock.
    ///
    /// # Errors
    /// Refuses stale sessions, pending setup or an entirely disconnected rack.
    pub fn prepare_instrument_tick(
        &mut self,
        session: InstrumentSession,
        at_ps: u64,
    ) -> Result<AcquisitionJob, String> {
        self.prepare_instrument_batch(session, &[at_ps])
    }

    /// Capture all enabled connections for one worker batch.
    ///
    /// # Errors
    /// Refuses stale sessions, invalid time sequences and missing channels.
    pub fn prepare_instrument_batch(
        &mut self,
        session: InstrumentSession,
        ticks: &[u64],
    ) -> Result<AcquisitionJob, String> {
        let rack = self.rack(session)?;
        if rack.devices.values().any(|device| device.bench.is_some())
            && ticks
                .windows(3)
                .any(|t| t[1].saturating_sub(t[0]) != t[2].saturating_sub(t[1]))
        {
            return Err("Multimeter samples require a uniform time interval".into());
        }
        #[cfg(feature = "desktop")]
        if matches!(rack.mode, InstrumentMode::Digital { .. }) && rack.has_patterns() {
            return Err("Sample active pattern outputs on the digital timing worker".into());
        }
        #[cfg(feature = "desktop")]
        if rack.devices.values().any(Device::regulated) {
            return Err("Use acquire to settle DC regulation before reading".into());
        }
        let (drives, probes) = rack.connections()?;
        if rack.devices.values().any(Device::driving) {
            return rack.prepare_waveforms(ticks, drives, probes);
        }
        if probes.is_empty() && drives.is_empty() {
            return Err("No connected instrument channels".into());
        }
        rack.clock_mut()?.prepare_batch(ticks, drives, probes)
    }

    /// # Errors
    /// Rejects all frames together if the worker failed or lost ownership.
    pub fn finish_instrument_batch(
        &mut self,
        session: InstrumentSession,
        reply: AcquisitionReply,
    ) -> Result<Arc<[Frame]>, String> {
        let rack = self.rack(session)?;
        let frames = rack.clock_mut()?.finish_batch(reply)?;
        if matches!(rack.mode, InstrumentMode::Quick) {
            rack.update_meters(&frames)?;
        } else if matches!(rack.mode, InstrumentMode::Waveform | InstrumentMode::Dc) {
            rack.update_bench(&frames)?;
            rack.update_receivers(&frames)?;
        }
        Ok(frames)
    }

    /// # Errors
    /// Rejects superseded work, failed solves and edits made while calculating.
    pub fn finish_instrument_tick(
        &mut self,
        session: InstrumentSession,
        reply: AcquisitionReply,
    ) -> Result<&Frame, String> {
        let rack = self.rack(session)?;
        if !matches!(rack.mode, InstrumentMode::Waveform | InstrumentMode::Dc) {
            return rack.clock_mut()?.finish(reply);
        }
        let frames = rack.clock_mut()?.finish_batch(reply)?;
        rack.update_bench(&frames)?;
        rack.update_receivers(&frames)?;
        rack.clock_mut()?
            .last()
            .ok_or_else(|| "Missing instrument frame".into())
    }

    /// # Errors
    /// A delayed stop cannot detach a newer session.
    pub fn stop_instruments(&mut self, session: InstrumentSession) -> Result<(), String> {
        self.rack(session)?;
        self.clear_instruments();
        Ok(())
    }
}

impl Rack {
    fn changed(&mut self, previous: &Device) {
        if previous.driving() {
            self.restart_live_scopes();
        }
        #[cfg(feature = "desktop")]
        if previous.pattern.is_some() {
            self.reset_logic();
        }
    }

    fn connections(&self) -> Result<(Vec<DcDrive>, Vec<Connection>), String> {
        let mut drives = Vec::new();
        let mut probes = Vec::new();
        for device in self.devices.values() {
            #[cfg(feature = "desktop")]
            if device.regulated() {
                continue;
            }
            #[cfg(feature = "desktop")]
            if device.rf.is_some() || device.network.is_some() || device.active_pod() {
                continue;
            }
            #[cfg(feature = "desktop")]
            if let Some(receiver) = &device.spectrum {
                drives.extend(receiver.input_load());
                continue;
            }
            drives.extend_from_slice(&device.drives);
            if let Some(bench) = &device.bench {
                bench.append(&mut probes, &mut drives);
            } else if let Some(generator) = &device.generator {
                if generator.counter.active() {
                    probes.push(generator.input.clone());
                }
            } else {
                device.append_probes(&mut probes, &mut drives);
            }
            for meter in &device.quick {
                match meter {
                    quick::Meter::Voltage(v) if v.settings().ideal => {
                        probes.push(v.connection().clone());
                    }
                    quick::Meter::Voltage(v) => {
                        drives.push(v.input_load().ok_or("Disconnected voltmeter")?);
                    }
                    quick::Meter::Current(a) => probes.push(a.connection().clone()),
                }
            }
        }
        Ok((drives, probes))
    }

    fn engine_mut(&mut self) -> Result<&mut Engine, String> {
        self.engine
            .as_mut()
            .ok_or_else(|| "Instrument setup still pending".into())
    }

    fn cancel(&mut self) -> Result<(), String> {
        #[cfg(feature = "desktop")]
        self.cancel_sweep();
        match self.engine_mut()? {
            Engine::Samples(clock) | Engine::Quick(clock, _) | Engine::Waveform(clock, _) => {
                clock.cancel();
            }
            Engine::Impedance(bridge) => bridge.cancel(),
            #[cfg(feature = "desktop")]
            Engine::Logic(circuit) => circuit.cancel(),
        }
        Ok(())
    }

    fn clock_mut(&mut self) -> Result<&mut Acquisition, String> {
        #[cfg(feature = "desktop")]
        self.cancel_sweep();
        match self.engine_mut()? {
            Engine::Samples(clock) | Engine::Quick(clock, _) | Engine::Waveform(clock, _) => {
                Ok(clock)
            }
            Engine::Impedance(_) => Err("Use an impedance test for this session".into()),
            #[cfg(feature = "desktop")]
            Engine::Logic(circuit) => Ok(&mut circuit.clock),
        }
    }
}

#[cfg(test)]
mod tests;
