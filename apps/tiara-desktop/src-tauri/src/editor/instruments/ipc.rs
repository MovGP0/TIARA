//! Typed requests and reports for the Tauri instrument bridge.

use super::{
    ChannelId, Editor, Engine, InstrumentChannel, InstrumentId, InstrumentMode, InstrumentPort,
    InstrumentSession, Rack, Terminal,
};
use crate::{ComponentLibrary, InstrumentSetup, Workspace};
use serde::{Deserialize, Serialize};
use tiara_circuit::schematic_document::Id;
use tiara_simulation::instrument::{DcElement, MAX_BATCH_FRAMES, MAX_BATCH_READINGS};

mod readings;
use super::scope::{Control, Panel};
pub use readings::{ReadJob, Reply};

#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Action {
    AddXy {
        target: Target,
        channels: Vec<Channel>,
        settings: tiara_instrument_xy_recorder::Settings,
    },
    Xy {
        target: Target,
        instance: String,
        control: super::xy::Control,
    },
    AddSignal {
        target: Target,
        channels: Vec<Channel>,
        settings: tiara_instrument_signal_analyzer::Settings,
    },
    Signal {
        target: Target,
        instance: String,
        control: super::signal::Control,
    },
    AddNetwork {
        target: Target,
        channels: Vec<Channel>,
        settings: tiara_instrument_network_analyzer::Settings,
    },
    Network {
        target: Target,
        instance: String,
        control: super::network::Control,
    },
    AddSpectrum {
        target: Target,
        channels: Vec<Channel>,
        settings: tiara_instrument_spectrum_analyzer::Settings,
    },
    Spectrum {
        target: Target,
        instance: String,
        control: super::spectrum::Control,
    },
    AddRf {
        target: Target,
        channels: Vec<Channel>,
        settings: Box<tiara_instrument_rf_generator::Settings>,
    },
    Rf {
        target: Target,
        instance: String,
        control: super::rf::Control,
    },
    Status {
        owner: String,
    },
    Start {
        owner: String,
        revision: String,
        mode: InstrumentMode,
    },
    Add {
        target: Target,
        channels: Vec<Channel>,
    },
    AddScope {
        target: Target,
        channels: Vec<Channel>,
        settings: Box<tiara_instrument_oscilloscope::Settings>,
    },
    AddSupply {
        target: Target,
        channels: Vec<Channel>,
        settings: tiara_instrument_power_supply::Settings,
    },
    Supply {
        target: Target,
        instance: String,
        control: super::power::Control<tiara_instrument_power_supply::Settings>,
    },
    AddLoad {
        target: Target,
        channels: Vec<Channel>,
        settings: tiara_instrument_electronic_load::Settings,
    },
    AddPattern {
        target: Target,
        channels: Vec<Channel>,
        settings: Box<tiara_instrument_pattern_generator::Settings>,
    },
    Pattern {
        target: Target,
        instance: String,
        control: super::logic::Control,
    },
    AddAnalyzer {
        target: Target,
        channels: Vec<Channel>,
        settings: Box<tiara_instrument_logic_analyzer::Settings>,
    },
    Analyzer {
        target: Target,
        instance: String,
        control: super::logic::analyzer::Control,
    },
    Load {
        target: Target,
        instance: String,
        control: super::power::Control<tiara_instrument_electronic_load::Settings>,
    },
    AddMeter {
        target: Target,
        channels: Vec<Channel>,
        settings: tiara_instrument_multimeter::Settings,
    },
    Meter {
        target: Target,
        instance: String,
        channels: Vec<Channel>,
        settings: tiara_instrument_multimeter::Settings,
    },
    AddGenerator {
        target: Target,
        channels: Vec<Channel>,
        settings: tiara_instrument_waveform_generator::Settings,
    },
    Generator {
        target: Target,
        instance: String,
        control: super::generator::Control,
    },
    Scope {
        target: Target,
        instance: String,
        control: Control,
    },
    AdvancePower {
        target: Target,
        instance: String,
        #[serde(deserialize_with = "tiara_simulation::instrument::dc_time::deserialize")]
        delta_ps: u64,
    },
    Acquire {
        target: Target,
        instance: String,
    },
    Update {
        target: Target,
        instance: String,
        channels: Vec<Channel>,
    },
    Lcr {
        target: Target,
        instance: String,
        channel: u16,
        control: tiara_instrument_lcr_meter::Control,
    },
    MeterTrigger {
        target: Target,
        instance: String,
        arm: bool,
    },
    MeterStatistics {
        target: Target,
        instance: String,
        control: tiara_instrument_multimeter::StatisticsControl,
    },
    QuickStatistics {
        target: Target,
        instance: String,
        channel: u16,
        control: tiara_simulation::instrument::QuickControl,
    },
    Hold {
        target: Target,
        instance: String,
        channel: u16,
        hold: bool,
    },
    Remove {
        target: Target,
        instance: String,
    },
    Stop {
        target: Target,
    },
    Read {
        target: Target,
        #[serde(deserialize_with = "tiara_simulation::instrument::dc_time::deserialize_batch")]
        ticks: Vec<u64>,
    },
    Measure {
        target: Target,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    session: String,
    revision: String,
}

impl Target {
    fn control<T>(
        &self,
        workspace: &mut Workspace,
        id: &str,
        value: T,
        apply: impl FnOnce(&mut Editor, InstrumentSession, InstrumentId, T) -> Result<(), String>,
    ) -> Result<Reply, String> {
        let (editor, session) = self.resolve(workspace)?;
        apply(editor, session, instance(session, id)?, value)?;
        Ok(editor.instrument_report(None))
    }
    fn bench(
        &self,
        workspace: &mut Workspace,
        existing: Option<&str>,
        channels: Vec<Channel>,
        settings: tiara_instrument_multimeter::Settings,
    ) -> Result<Reply, String> {
        let (editor, session) = self.resolve(workspace)?;
        let id = existing.map(|value| instance(session, value)).transpose()?;
        let channels: Vec<_> = channels.into_iter().map(InstrumentChannel::from).collect();
        let bound = editor.bind_bench_meter(session, id, &channels, settings)?;
        Ok(editor.instrument_report(id.is_none().then_some(bound)))
    }

    fn bind(
        &self,
        workspace: &mut Workspace,
        channels: Vec<Channel>,
        binding: super::Binding,
    ) -> Result<Reply, String> {
        let (editor, session) = self.resolve(workspace)?;
        let channels: Vec<_> = channels.into_iter().map(InstrumentChannel::from).collect();
        let added = !matches!(binding, super::Binding::Update(_));
        let id = editor.bind_device(session, &channels, binding)?;
        Ok(editor.instrument_report(added.then_some(id)))
    }

    fn session(&self) -> Result<InstrumentSession, String> {
        let (circuit, serial) = self
            .session
            .split_once('/')
            .ok_or("Invalid instrument session")?;
        Ok(InstrumentSession {
            circuit: super::CircuitId(circuit.parse().map_err(|_| "Invalid circuit")?),
            serial: serial.parse().map_err(|_| "Invalid session")?,
        })
    }

    fn resolve<'a>(
        &self,
        workspace: &'a mut Workspace,
    ) -> Result<(&'a mut Editor, InstrumentSession), String> {
        let session = self.session()?;
        let editor = workspace.instrument_editor(session)?;
        editor.rack(session)?;
        if self.revision != editor.instrument_revision.to_string() {
            return Err("Instrument settings changed. Refresh the session.".into());
        }
        Ok((editor, session))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Channel {
    number: u16,
    port: Port,
}

#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Port {
    Voltage {
        leads: [Terminal; 2],
    },
    Current {
        meter: Id,
    },
    SchematicVoltmeter {
        meter: Id,
        settings: tiara_instrument_voltmeter::Settings,
    },
    SchematicAmmeter {
        meter: Id,
        settings: tiara_instrument_ammeter::Settings,
    },
    SchematicLcr {
        meter: Id,
        profile: tiara_instrument_lcr_meter::Profile,
    },
    SchematicImpedance {
        meter: Id,
        settings: Option<tiara_instrument_impedance_meter::Settings>,
    },
    Logic {
        terminal: Terminal,
    },
    Drive {
        leads: [Terminal; 2],
        element: Element,
    },
    Impedance {
        leads: [Option<Terminal>; 2],
        frequency_hz: Option<f64>,
    },
}

#[derive(Deserialize)]
#[serde(tag = "unit", content = "value", deny_unknown_fields)]
enum Element {
    V(f64),
    A(f64),
    Ohm(f64),
}

impl From<Channel> for InstrumentChannel {
    fn from(channel: Channel) -> Self {
        let port = match channel.port {
            Port::Voltage { leads } => InstrumentPort::Voltage(leads),
            Port::Current { meter } => InstrumentPort::SeriesMeter(meter),
            Port::SchematicVoltmeter { meter, settings } => {
                InstrumentPort::SchematicVoltmeter { meter, settings }
            }
            Port::SchematicAmmeter { meter, settings } => {
                InstrumentPort::SchematicAmmeter { meter, settings }
            }
            Port::SchematicLcr { meter, profile } => {
                InstrumentPort::SchematicLcr { meter, profile }
            }
            Port::SchematicImpedance { meter, settings } => {
                InstrumentPort::SchematicImpedance { meter, settings }
            }
            Port::Logic { terminal } => InstrumentPort::Logic(terminal),
            Port::Impedance {
                leads,
                frequency_hz,
            } => InstrumentPort::Impedance {
                leads,
                frequency_hz,
            },
            Port::Drive { leads, element } => InstrumentPort::Drive(
                leads,
                match element {
                    Element::V(value) => DcElement::Volts(value),
                    Element::A(value) => DcElement::Amperes(value),
                    Element::Ohm(value) => DcElement::Ohms(value),
                },
            ),
        };
        Self {
            number: channel.number,
            port,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    owner: String,
    revision: String,
    session: Option<String>,
    mode: Option<InstrumentMode>,
    ready: bool,
    #[serde(serialize_with = "tiara_simulation::instrument::dc_time::serialize_optional")]
    last_ps: Option<u64>,
    devices: Vec<DeviceStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    editable_inputs: Option<Vec<super::logic::Input>>,
    max_frames: usize,
    max_readings: usize,
    ports: &'static [&'static str],
}

#[derive(Serialize)]
struct DeviceStatus {
    #[serde(skip_serializing_if = "Option::is_none")]
    xy: Option<Box<super::xy::Panel>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    signal: Option<Box<super::signal::Panel>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    network: Option<Box<super::network::Panel>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    spectrum: Option<Box<super::spectrum::Panel>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rf: Option<Box<super::rf::Panel>>,
    instance: String,
    channels: Vec<Capability>,
    #[serde(skip_serializing_if = "Option::is_none")]
    scope: Option<Box<Panel>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    meter: Option<super::bench::Panel>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    quick: Vec<readings::Reading>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pattern: Option<Box<super::logic::Pattern>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    analyzer: Option<Box<super::logic::analyzer::Analyzer>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    supply: Option<Box<super::power::SupplyPanel>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    load: Option<Box<super::power::LoadPanel>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    generator: Option<Box<super::generator::Panel>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Capability {
    number: u16,
    kind: &'static str,
    units: &'static [&'static str],
    frequency_hz: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lcr: Option<Box<tiara_instrument_lcr_meter::Panel>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    held: Option<bool>,
}

impl super::Device {
    fn capabilities(&self) -> Vec<Capability> {
        let mut channels = Vec::new();
        for probe in &self.probes {
            let (kind, units): (_, &[_]) = match probe.port() {
                tiara_simulation::instrument::Port::Terminals(_) => ("voltage", &["V"]),
                tiara_simulation::instrument::Port::Branch(_) => ("current", &["A"]),
                tiara_simulation::instrument::Port::Digital(_) => ("logic", &[]),
            };
            channels.push(Capability {
                number: probe.channel().channel,
                kind,
                units,
                frequency_hz: None,
                lcr: None,
                held: None,
            });
        }
        for drive in &self.drives {
            channels.push(Capability {
                number: drive.connection.channel().channel,
                kind: "drive",
                units: &["V", "A"],
                frequency_hz: None,
                lcr: None,
                held: None,
            });
        }
        for test in &self.tests {
            channels.push(Capability {
                number: test.connection.channel().channel,
                kind: "impedance",
                units: &["Ohm", "S"],
                frequency_hz: test.frequency_hz,
                lcr: None,
                held: None,
            });
        }
        for display in &self.displays {
            let lcr = display.panel();
            channels.push(Capability {
                number: display.target.channel,
                kind: if lcr.is_some() {
                    "schematicLcr"
                } else {
                    "schematicImpedance"
                },
                units: if lcr.is_some() {
                    &["Ohm", "H", "F", "deg"]
                } else {
                    &["Ohm", "S"]
                },
                frequency_hz: display.request().frequency_hz,
                lcr,
                held: None,
            });
        }
        for meter in &self.quick {
            let (kind, units): (_, &[_]) = match meter {
                super::quick::Meter::Voltage(_) => ("schematicVoltmeter", &["V"]),
                super::quick::Meter::Current(_) => ("schematicAmmeter", &["A"]),
            };
            channels.push(Capability {
                number: meter.target().channel,
                kind,
                units,
                frequency_hz: None,
                lcr: None,
                held: Some(meter.held()),
            });
        }
        channels.sort_by_key(|channel| channel.number);
        channels
    }
}

impl Rack {
    fn instances(&self) -> Vec<DeviceStatus> {
        self.devices
            .iter()
            .map(|(id, device)| {
                let channels = device.capabilities();
                DeviceStatus {
                    instance: id.instance.to_string(),
                    xy: device
                        .xy
                        .as_deref()
                        .map(super::xy::Panel::from)
                        .map(Box::new),
                    signal: device
                        .signal
                        .as_deref()
                        .map(super::signal::Panel::from)
                        .map(Box::new),
                    network: device
                        .network
                        .as_deref()
                        .map(super::network::Panel::from)
                        .map(Box::new),
                    spectrum: device
                        .spectrum
                        .as_deref()
                        .map(super::spectrum::Panel::from)
                        .map(Box::new),
                    rf: device
                        .rf
                        .as_deref()
                        .map(|source| Box::new(super::rf::Panel::new(source, self.waveform_ps()))),
                    channels,
                    scope: device
                        .scope
                        .as_deref()
                        .map(|scope| Box::new(Panel::from((scope, device.monitor.as_deref())))),
                    quick: device.quick.iter().map(readings::quick_reading).collect(),
                    meter: device.bench.as_ref().map(super::bench::Bench::panel),
                    pattern: device.pattern.clone(),
                    analyzer: device.analyzer.clone(),
                    load: device
                        .load
                        .as_deref()
                        .map(super::power::LoadPanel::from)
                        .map(Box::new),
                    supply: device
                        .supply
                        .as_deref()
                        .map(super::power::SupplyPanel::from)
                        .map(Box::new),
                    generator: device
                        .generator
                        .as_deref()
                        .map(super::generator::Panel::from)
                        .map(Box::new),
                }
            })
            .collect()
    }
}

impl Editor {
    pub(crate) fn instrument_report(&mut self, added: Option<InstrumentId>) -> Reply {
        self.reconcile_instruments();
        let rack = self.instruments.as_deref();
        let mode = rack.map(|r| r.mode);
        let last_ps = rack.and_then(|r| match &r.engine {
            Some(Engine::Logic(logic)) => logic.last_ps(),
            Some(Engine::Samples(clock) | Engine::Quick(clock, _) | Engine::Waveform(clock, _)) => {
                clock.last().map(super::Frame::at_ps)
            }
            _ => None,
        });
        let status = Status {
            owner: self.interactive_owner(),
            revision: self.instrument_revision.to_string(),
            session: rack.map(|r| format!("{}/{}", r.session.circuit.0, r.session.serial)),
            mode,
            ready: rack.is_some_and(|r| r.engine.is_some()),
            last_ps,
            editable_inputs: rack.and_then(|r| r.logic().ok()).map(|c| c.inputs.clone()),
            devices: rack.map_or_default(Rack::instances),
            max_frames: MAX_BATCH_FRAMES,
            max_readings: MAX_BATCH_READINGS,
            ports: match mode {
                Some(InstrumentMode::Quick) => &["schematicVoltmeter", "schematicAmmeter"],
                Some(InstrumentMode::Digital { .. }) => &["logic"],
                Some(InstrumentMode::Impedance) => {
                    &["impedance", "schematicImpedance", "schematicLcr"]
                }
                Some(InstrumentMode::Waveform) => &[
                    "voltage",
                    "current",
                    "drive",
                    "schematicVoltmeter",
                    "schematicAmmeter",
                ],
                Some(InstrumentMode::Dc | InstrumentMode::Transient) => {
                    &["voltage", "current", "drive"]
                }
                None => &[],
            },
        };
        Reply::Status {
            status,
            added: added.map(|id| id.instance.to_string()),
        }
    }

    pub(crate) fn start_instrument_command(
        &mut self,
        owner: &str,
        revision: &str,
        mode: InstrumentMode,
        library: &ComponentLibrary,
    ) -> Result<InstrumentSetup, String> {
        self.reconcile_instruments();
        if self.interactive_owner() != owner || self.instrument_revision.to_string() != revision {
            return Err("The instrument owner or revision changed".into());
        }
        if self.instruments.is_some() {
            return Err("Stop the existing instrument session before changing modes".into());
        }
        self.prepare_instruments(mode, library)
    }
}

fn instance(session: InstrumentSession, value: &str) -> Result<InstrumentId, String> {
    Ok(InstrumentId {
        circuit: session.circuit,
        instance: value.parse().map_err(|_| "Invalid instrument instance")?,
    })
}

impl Action {
    pub(crate) fn apply(self, workspace: &mut Workspace) -> Result<Reply, String> {
        match self {
            Self::Status { owner } => {
                let editor = workspace.active_mut();
                if editor.interactive_owner() != owner {
                    return Err("The active circuit or scope changed".into());
                }
                Ok(editor.instrument_report(None))
            }
            Self::AddMeter {
                target,
                channels,
                settings,
            } => target.bench(workspace, None, channels, settings),
            Self::Meter {
                target,
                instance: id,
                channels,
                settings,
            } => target.bench(workspace, Some(&id), channels, settings),
            Self::Add { target, channels } => target.bind(workspace, channels, super::Binding::Add),
            Self::AddScope {
                target,
                channels,
                settings,
            } => target.bind(workspace, channels, super::Binding::AddScope(settings)),
            Self::AddGenerator {
                target,
                channels,
                settings,
            } => target.bind(
                workspace,
                channels,
                super::Binding::AddGenerator(Box::new(settings)),
            ),
            Self::AddSupply {
                target,
                channels,
                settings,
            } => target.bind(workspace, channels, super::Binding::AddSupply(settings)),
            Self::AddLoad {
                target,
                channels,
                settings,
            } => target.bind(workspace, channels, super::Binding::AddLoad(settings)),
            Self::AddPattern {
                target,
                channels,
                settings,
            } => target.bind(workspace, channels, super::Binding::AddPattern(settings)),
            Self::AddAnalyzer {
                target,
                channels,
                settings,
            } => target.bind(workspace, channels, super::Binding::AddAnalyzer(settings)),
            Self::AddRf {
                target,
                channels,
                settings,
            } => target.bind(workspace, channels, super::Binding::AddRf(settings)),
            Self::AddSpectrum {
                target,
                channels,
                settings,
            } => target.bind(workspace, channels, super::Binding::AddSpectrum(settings)),
            Self::AddNetwork {
                target,
                channels,
                settings,
            } => target.bind(workspace, channels, super::Binding::AddNetwork(settings)),
            Self::AddSignal {
                target,
                channels,
                settings,
            } => target.bind(workspace, channels, super::Binding::AddSignal(settings)),
            Self::AddXy {
                target,
                channels,
                settings,
            } => target.bind(workspace, channels, super::Binding::AddXy(settings)),
            other => other.controls(workspace),
        }
    }

    fn controls(self, workspace: &mut Workspace) -> Result<Reply, String> {
        match self {
            Self::Xy {
                target,
                instance: id,
                control,
            } => target.control(workspace, &id, control, Editor::control_xy),
            Self::Signal {
                target,
                instance: id,
                control,
            } => target.control(workspace, &id, control, Editor::control_signal),
            Self::Network {
                target,
                instance: id,
                control,
            } => target.control(workspace, &id, control, Editor::control_network),
            Self::Spectrum {
                target,
                instance: id,
                control,
            } => target.control(workspace, &id, control, Editor::control_spectrum),
            Self::Rf {
                target,
                instance: id,
                control,
            } => target.control(workspace, &id, control, Editor::control_rf),
            Self::Analyzer {
                target,
                instance: id,
                control,
            } => target.control(workspace, &id, control, Editor::control_analyzer),
            Self::Pattern {
                target,
                instance: id,
                control,
            } => target.control(workspace, &id, control, Editor::control_pattern),
            Self::Load {
                target,
                instance: id,
                control,
            } => target.control(workspace, &id, control, Editor::control_load),
            Self::Supply {
                target,
                instance: id,
                control,
            } => target.control(workspace, &id, control, Editor::control_supply),
            Self::Generator {
                target,
                instance: id,
                control,
            } => target.control(workspace, &id, control, Editor::control_generator),
            Self::Scope {
                target,
                instance: id,
                control,
            } => target.control(workspace, &id, control, Editor::control_scope),
            other => other.lifecycle(workspace),
        }
    }
    fn lifecycle(self, workspace: &mut Workspace) -> Result<Reply, String> {
        let editor = match self {
            Self::Update {
                target,
                instance: id,
                channels,
            } => {
                let id = instance(target.session()?, &id)?;
                return target.bind(workspace, channels, super::Binding::Update(id));
            }
            Self::Lcr {
                target,
                instance: id,
                channel,
                control,
            } => {
                let (editor, session) = target.resolve(workspace)?;
                editor.control_lcr(session, instance(session, &id)?, channel, control)?;
                editor
            }
            Self::MeterTrigger {
                target,
                instance: id,
                arm,
            } => {
                let (editor, session) = target.resolve(workspace)?;
                editor.trigger_meter(session, instance(session, &id)?, arm)?;
                editor
            }
            Self::MeterStatistics {
                target,
                instance: id,
                control,
            } => {
                let (editor, session) = target.resolve(workspace)?;
                editor.control_meter_statistics(session, instance(session, &id)?, control)?;
                editor
            }
            Self::QuickStatistics {
                target,
                instance: id,
                channel,
                control,
            } => {
                let (editor, session) = target.resolve(workspace)?;
                let target = ChannelId {
                    instrument: instance(session, &id)?,
                    channel,
                };
                editor.quick_statistics(session, target, control)?;
                editor
            }
            Self::Hold {
                target,
                instance: id,
                channel,
                hold,
            } => {
                let (editor, session) = target.resolve(workspace)?;
                let target = ChannelId {
                    instrument: instance(session, &id)?,
                    channel,
                };
                editor.hold_meter(session, target, hold)?;
                editor
            }
            Self::Remove {
                target,
                instance: id,
            } => {
                let (editor, session) = target.resolve(workspace)?;
                editor.remove_instrument(session, instance(session, &id)?)?;
                editor
            }
            Self::Stop { target } => {
                let (editor, session) = target.resolve(workspace)?;
                editor.stop_instruments(session)?;
                editor
            }
            _ => {
                return Err("Instrument calculation requires a worker".into());
            }
        };
        Ok(editor.instrument_report(None))
    }
}
