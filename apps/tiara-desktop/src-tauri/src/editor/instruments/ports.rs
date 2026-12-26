use super::{
    Binding, ChannelId, DcDrive, Device, Engine, ImpedanceTest, InstrumentId, InstrumentMode, Rack,
};
use std::collections::BTreeSet;
use tiara_circuit::{
    netlist,
    schematic_document::{Document, Id, Point, WireKind},
    spice_netlist::{self, MeterBinding},
};
use tiara_simulation::instrument::{DcElement, Port};

/// A physical attachment survives renumbering of the solver deck.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "camelCase",
    deny_unknown_fields
)]
pub enum Terminal {
    Ground,
    Wire(Id),
    Pin { part: Id, name: String },
}

impl Terminal {
    fn place(&self, document: &Document) -> Result<Point, String> {
        match self {
            Self::Wire(id) => document
                .wires()
                .iter()
                .find(|wire| wire.id == *id && wire.kind == WireKind::Wire)
                .map(|wire| wire.from)
                .ok_or_else(|| "Instrument wire no longer exists".into()),
            Self::Pin { part, name } => {
                let part = document
                    .parts()
                    .iter()
                    .find(|p| p.id == *part && !p.hidden)
                    .ok_or("Instrument component no longer exists")?;
                let pins = part.pin_places();
                let mut selected = pins.iter().filter(|(pin, _)| pin == name);
                let (_, at) = selected.next().ok_or("Missing instrument pin")?;
                if selected.next().is_some() {
                    return Err("Ambiguous instrument pin".into());
                }
                Ok(*at)
            }
            Self::Ground => Err("A logic probe needs a physical connection".into()),
        }
    }

    fn node(&self, document: &Document) -> Result<String, String> {
        if matches!(self, Self::Ground) {
            return Ok(spice_netlist::GROUND.to_owned());
        }
        let at = self.place(document)?;
        spice_netlist::probe_node(document, at, None)
            .ok_or_else(|| "Instrument terminal is disconnected".into())
    }
}

#[derive(Debug, Clone)]
pub enum InstrumentPort {
    Voltage([Terminal; 2]),
    Drive([Terminal; 2], DcElement),
    SeriesMeter(Id),
    SchematicVoltmeter {
        meter: Id,
        settings: tiara_instrument_voltmeter::Settings,
    },
    SchematicAmmeter {
        meter: Id,
        settings: tiara_instrument_ammeter::Settings,
    },
    /// Reuse a physical schematic test. An absent override follows the part setting.
    SchematicLcr {
        meter: Id,
        profile: tiara_instrument_lcr_meter::Profile,
    },
    SchematicImpedance {
        meter: Id,
        settings: Option<tiara_instrument_impedance_meter::Settings>,
    },
    Logic(Terminal),
    /// An absent lead is open. An absent frequency selects DC resistance.
    Impedance {
        leads: [Option<Terminal>; 2],
        frequency_hz: Option<f64>,
    },
}

#[derive(Debug, Clone)]
pub struct InstrumentChannel {
    pub number: u16,
    pub port: InstrumentPort,
}

impl InstrumentPort {
    const fn quick(&self) -> bool {
        matches!(
            self,
            Self::SchematicVoltmeter { .. } | Self::SchematicAmmeter { .. }
        )
    }

    const fn supported(&self, mode: InstrumentMode) -> bool {
        match mode {
            InstrumentMode::Quick => self.quick(),
            InstrumentMode::Digital { .. } => matches!(self, Self::Logic(_)),
            InstrumentMode::Impedance => matches!(
                self,
                Self::Impedance { .. }
                    | Self::SchematicImpedance { .. }
                    | Self::SchematicLcr { .. }
            ),
            InstrumentMode::Waveform if self.quick() => true,
            InstrumentMode::Dc | InstrumentMode::Transient | InstrumentMode::Waveform => matches!(
                self,
                Self::Voltage(_) | Self::Drive(..) | Self::SeriesMeter(_)
            ),
        }
    }

    pub(super) fn resolve(&self, document: &Document) -> Result<Port, String> {
        match self {
            Self::SchematicImpedance { .. }
            | Self::SchematicLcr { .. }
            | Self::SchematicVoltmeter { .. }
            | Self::SchematicAmmeter { .. } => {
                Err("Resolve the schematic meter through its existing test".into())
            }
            Self::Impedance {
                leads,
                frequency_hz,
            } => {
                if frequency_hz.is_some_and(|hz| !hz.is_finite() || hz <= 0.0) {
                    return Err("Invalid impedance frequency".into());
                }
                let [a, b] = leads
                    .each_ref()
                    .map(|lead| lead.as_ref().map(|t| t.node(document)).transpose());
                Ok(Port::Terminals([a?, b?]))
            }
            Self::Drive([a, b], _) | Self::Voltage([a, b]) => Ok(Port::Terminals([
                Some(a.node(document)?),
                Some(b.node(document)?),
            ])),
            Self::SeriesMeter(id) => match spice_netlist::meter_at(document, *id).transpose()? {
                Some(MeterBinding::Current { branch, .. } | MeterBinding::Power { branch, .. }) => {
                    Ok(Port::Branch(branch))
                }
                _ => Err("Select a connected series current meter".into()),
            },
            Self::Logic(terminal) => {
                let at = terminal.place(document)?;
                netlist::nets(document)
                    .iter()
                    .find(|net| !net.is_a_bus && net.holds(at))
                    .map(|net| Port::Digital(net.number))
                    .ok_or_else(|| "Logic probe is disconnected".into())
            }
        }
    }
}

impl Device {
    pub(super) fn resolve(
        rack: &Rack,
        id: InstrumentId,
        channels: &[InstrumentChannel],
        binding: &Binding,
    ) -> Result<Self, String> {
        let mut device = Self::default();
        let mut seen = BTreeSet::new();
        for channel in channels {
            if !seen.insert(channel.number) {
                return Err("Duplicate instrument channel".into());
            }
            if !channel.port.supported(rack.mode) {
                return Err("Channel does not match the instrument simulation mode".into());
            }
            let target = ChannelId {
                instrument: id,
                channel: channel.number,
            };
            if channel.port.quick() {
                device.attach_meter(rack.context.document(), target, &channel.port)?;
                continue;
            }
            if let InstrumentPort::SchematicLcr { meter, profile } = channel.port {
                let Some(Engine::Impedance(bridge)) = &rack.engine else {
                    return Err("The schematic meter is unavailable".into());
                };
                device.displays.push(bridge.lcr(target, meter, profile)?);
                continue;
            }
            if let InstrumentPort::SchematicImpedance { meter, settings } = channel.port {
                let Some(Engine::Impedance(bridge)) = &rack.engine else {
                    return Err("The schematic meter is unavailable".into());
                };
                device
                    .displays
                    .push(bridge.display(target, meter, settings)?);
                continue;
            }
            let connection = id
                .circuit
                .connect(target, channel.port.resolve(rack.context.document())?)?;
            if let InstrumentPort::Impedance { frequency_hz, .. } = &channel.port {
                device.tests.push(ImpedanceTest {
                    method: tiara_simulation::instrument::ImpedanceMethod::TwoWire,
                    connection,
                    frequency_hz: *frequency_hz,
                });
            } else if let InstrumentPort::Drive(_, element) = &channel.port {
                let drive = DcDrive {
                    connection,
                    element: *element,
                };
                drive.validate()?;
                device.drives.push(drive);
            } else {
                device.probes.push(connection);
            }
        }
        if !device.quick.is_empty()
            && (device.quick.len() != channels.len()
                || !matches!(binding, Binding::Add | Binding::Update(_))
                || rack
                    .devices
                    .get(&id)
                    .is_some_and(|prior| prior.quick.is_empty()))
        {
            return Err("Attach schematic meters as separate devices".into());
        }
        device.check_displays(rack, id)?;
        Ok(device)
    }
}
