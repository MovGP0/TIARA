//! Active meters share one passive network per frequency. Include the
//! schematic's own meters when checking whether their drives can interfere.

use super::{
    Arc, BTreeMap, ChannelId, CircuitId, Device, Editor, Engine, ImpedanceTest, InstrumentId,
    InstrumentSession, Rack,
};
use crate::editor::{analysis::single_ac_point, context::meter_channel};
use std::sync::Weak;
use tiara_circuit::{
    schematic_document::{Document, Id},
    spice_netlist::{self, Netlist},
};
use tiara_formats::numeric_format::parse_engineering_number;
use tiara_instrument_impedance_meter::{Meter, Settings};
use tiara_instrument_lcr_meter as lcr;
use tiara_simulation::{
    ac_solver::PortImpedance,
    instrument::{ImpedanceError, Port},
};

pub type ImpedanceReadings = BTreeMap<ChannelId, PortImpedance>;

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::editor) struct MeterInfo {
    id: Id,
    supports_dc: bool,
    connected: bool,
    settings: Option<Settings>,
}

fn settings(
    document: &Document,
    native: bool,
    id: Id,
    port: &spice_netlist::ImpedancePort,
) -> Result<Settings, String> {
    let component = document
        .parts()
        .iter()
        .find(|part| part.id == id)
        .ok_or("Missing schematic impedance meter")?;
    if !native && component.value.trim().is_empty() {
        return Ok(if port.supports_dc {
            Settings::Resistance {}
        } else {
            Settings::default()
        });
    }
    let frequency_hz = parse_engineering_number(&component.value)
        .ok()
        .filter(|hz| hz.is_finite() && *hz > 0.0)
        .ok_or_else(|| format!("{} requires a positive test frequency", port.name))?;
    Ok(Settings::Impedance { frequency_hz })
}

pub(in crate::editor) fn meter_info(document: &Document, native: bool) -> Vec<MeterInfo> {
    spice_netlist::impedance_ports(document)
        .into_iter()
        .map(|(id, port)| MeterInfo {
            id,
            supports_dc: port.supports_dc,
            connected: port.terminals.iter().all(Option::is_some),
            settings: settings(document, native, id, &port).ok(),
        })
        .collect()
}

#[derive(Debug)]
struct Source {
    circuit: CircuitId,
    document: Document,
    native: bool,
    stock: BTreeMap<ChannelId, Stock>,
}

#[derive(Debug)]
struct Stock {
    meter: Meter,
    supports_dc: bool,
}

#[derive(Debug, Clone)]
pub(super) struct Display {
    pub(super) target: ChannelId,
    model: Model,
    supports_dc: bool,
}

#[derive(Debug, Clone)]
enum Model {
    Quick(Box<Compact>),
    Lcr(Box<Lcr>),
}

/// Stability belongs to each display even when two displays share one test
/// port. An abandoned or failed batch cannot establish the next baseline.
#[derive(Debug, Clone, Copy, Default)]
struct Stability {
    previous: Option<PortImpedance>,
    settled: bool,
}

impl Stability {
    // A stationary passive solve is deterministic. Require the same raw
    // result on two consecutive successful solves, before display rounding,
    // with no assumed hardware tolerance or wall-clock settling interval.
    fn next(self, raw: PortImpedance) -> Self {
        Self {
            previous: Some(raw),
            settled: self.previous == Some(raw),
        }
    }
}

#[derive(Debug, Clone)]
struct Compact {
    meter: Meter,
    stability: Stability,
    sample: u32,
}

impl Compact {
    fn new(meter: Meter) -> Self {
        Self {
            meter,
            stability: Stability::default(),
            sample: 0,
        }
    }

    fn observe(
        &mut self,
        request: &ImpedanceTest,
        readings: &ImpedanceReadings,
    ) -> Result<(), &'static str> {
        self.meter.measurement(request, readings)?;
        // A connected open circuit is a valid result. A missing lead also
        // solves as Open, but it must never refresh a held measurement.
        if matches!(
            request.connection.port(),
            Port::Terminals([Some(_), Some(_)])
        ) {
            self.stability = self.stability.next(readings[&request.connection.channel()]);
            self.sample = self.sample.wrapping_add(1).max(1);
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct Lcr {
    meter: lcr::Meter,
    stability: Stability,
}

impl Lcr {
    fn new(meter: lcr::Meter) -> Self {
        Self {
            meter,
            stability: Stability::default(),
        }
    }

    fn observe(
        &mut self,
        request: &ImpedanceTest,
        readings: &ImpedanceReadings,
    ) -> Result<(), &'static str> {
        if self.meter.calibration_prompt().is_some() {
            return Ok(());
        }
        let raw = *readings
            .get(&request.connection.channel())
            .ok_or("Missing LCR test result")?;
        // Live and frozen readings also seed the next Hold or Rec acquisition.
        let next = self.stability.next(raw);
        self.meter
            .update_with_stability(request, readings, next.settled)?;
        self.stability = next;
        Ok(())
    }

    #[cfg(any(feature = "desktop", test))]
    fn press(&mut self, control: lcr::Control) -> Result<(), &'static str> {
        let threshold = self.meter.threshold();
        self.meter.press(control)?;
        // Changing function, frequency, model or secondary clears the meter
        // display. Rec locking an already resolved auto range does not.
        if self.meter.display().is_none()
            || self.meter.calibration_prompt().is_some()
            || self.meter.threshold() != threshold
        {
            self.stability = Stability::default();
        }
        Ok(())
    }

    #[cfg(any(feature = "desktop", test))]
    fn panel(&self) -> lcr::Panel {
        let mut panel = self.meter.panel();
        panel.pending |= panel.recording.is_some() && !self.stability.settled;
        panel
    }
}

#[cfg(test)]
mod stability_tests;

#[cfg(feature = "desktop")]
pub enum DisplayReading {
    Compact { sample: u32, settled: bool },
    Lcr(Box<lcr::Panel>),
}

impl Display {
    pub(super) fn request(&self) -> ImpedanceTest {
        match &self.model {
            Model::Quick(compact) => compact.meter.request(),
            Model::Lcr(lcr) => lcr.meter.request(),
        }
    }

    #[cfg(feature = "desktop")]
    pub(super) fn reading(&self) -> DisplayReading {
        match &self.model {
            Model::Quick(compact) => DisplayReading::Compact {
                sample: compact.sample,
                settled: compact.stability.settled,
            },
            Model::Lcr(meter) => DisplayReading::Lcr(Box::new(meter.panel())),
        }
    }

    #[cfg(feature = "desktop")]
    pub(super) fn panel(&self) -> Option<Box<lcr::Panel>> {
        match self.reading() {
            DisplayReading::Compact { .. } => None,
            DisplayReading::Lcr(panel) => Some(panel),
        }
    }
}

impl Device {
    pub(super) fn check_displays(&self, rack: &Rack, id: InstrumentId) -> Result<(), String> {
        if self.displays.is_empty() {
            return Ok(());
        }
        let mut controls = BTreeMap::new();
        let others = rack
            .devices
            .iter()
            .filter(|(other, _)| **other != id)
            .flat_map(|(_, device)| &device.displays);
        for display in others.chain(&self.displays) {
            let test = display.request();
            if !display.supports_dc && test.frequency_hz.is_none() {
                return Err("This impedance meter is open at DC. Select an ohmmeter.".into());
            }
            if controls
                .insert(test.connection.channel(), test.frequency_hz)
                .is_some_and(|prior| prior != test.frequency_hz)
            {
                return Err("Displays of the same schematic meter must use the same test frequency and mode".into());
            }
        }
        Ok(())
    }
}

#[derive(Debug)]
pub(super) struct Bridge {
    last_test_ps: u64,
    source: Arc<Source>,
    pending: Option<Arc<()>>,
}

#[derive(Debug)]
pub struct ImpedanceJob {
    owner: Weak<()>,
    source: Arc<Source>,
    tests: Vec<ImpedanceTest>,
    diodes: Vec<super::Connection>,
    displays: Vec<Display>,
}

#[derive(Debug)]
pub struct ImpedanceReply {
    owner: Weak<()>,
    readings: Result<ImpedanceReadings, String>,
    drops: BTreeMap<ChannelId, Option<f64>>,
    displays: Vec<Display>,
}

impl Bridge {
    pub(super) fn new(
        circuit: CircuitId,
        document: Document,
        native: bool,
    ) -> Result<Self, String> {
        let mut stock = BTreeMap::new();
        for (id, port) in spice_netlist::checked_impedance_ports(&document)? {
            let controls = settings(&document, native, id, &port)?;
            let key = meter_channel(circuit, id);
            let mut meter = Meter::new(circuit.connect(key, Port::Terminals(port.terminals))?)?;
            meter.configure(controls)?;
            stock.insert(
                key,
                Stock {
                    meter,
                    supports_dc: port.supports_dc,
                },
            );
        }
        Ok(Self {
            last_test_ps: 0,
            source: Arc::new(Source {
                circuit,
                document,
                native,
                stock,
            }),
            pending: None,
        })
    }

    pub(super) fn display(
        &self,
        target: ChannelId,
        id: Id,
        settings: Option<Settings>,
    ) -> Result<Display, String> {
        let key = meter_channel(self.source.circuit, id);
        let stock = self
            .source
            .stock
            .get(&key)
            .ok_or("Select an impedance meter or ohmmeter")?;
        let mut meter = stock.meter.clone();
        let selected = settings.unwrap_or_else(|| meter.settings());
        if matches!(selected, Settings::Resistance {}) && !stock.supports_dc {
            return Err("This impedance meter is open at DC. Select an ohmmeter.".into());
        }
        meter.configure(selected)?;
        Ok(Display {
            target,
            model: Model::Quick(Box::new(Compact::new(meter))),
            supports_dc: stock.supports_dc,
        })
    }

    pub(super) fn lcr(
        &self,
        target: ChannelId,
        id: Id,
        profile: lcr::Profile,
    ) -> Result<Display, String> {
        let key = meter_channel(self.source.circuit, id);
        let stock = self
            .source
            .stock
            .get(&key)
            .ok_or("Select an impedance meter or ohmmeter")?;
        let mut meter = lcr::Meter::new(stock.meter.request().connection)?;
        meter.restore_profile(profile)?;
        Ok(Display {
            target,
            model: Model::Lcr(Box::new(Lcr::new(meter))),
            supports_dc: stock.supports_dc,
        })
    }

    pub(super) fn cancel(&mut self) {
        self.pending = None;
    }
}

impl Editor {
    #[cfg(feature = "desktop")]
    pub(super) fn control_lcr(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
        channel: u16,
        control: lcr::Control,
    ) -> Result<(), String> {
        let rack = self.rack(session)?;
        let mut device = rack.devices.get(&id).ok_or("Unknown instrument")?.clone();
        let display = device
            .displays
            .iter_mut()
            .find(|d| d.target.channel == channel)
            .ok_or("Unknown display channel")?;
        let Model::Lcr(meter) = &mut display.model else {
            return Err("Select an LCR meter".into());
        };
        meter.press(control)?;
        device.check_displays(rack, id)?;
        rack.cancel()?;
        rack.devices.insert(id, device);
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(())
    }

    /// Snapshot all connected virtual meters in the owning scope.
    ///
    /// # Errors
    /// Refuses stale sessions, incompatible modes or no enabled virtual ports.
    pub fn prepare_impedance_tests(
        &mut self,
        session: InstrumentSession,
    ) -> Result<ImpedanceJob, String> {
        let rack = self.rack(session)?;
        let diodes: Vec<_> = rack
            .devices
            .values()
            .filter_map(|device| {
                let meter = device.bench.as_ref()?.meter.as_ref()?;
                (meter.settings().mode == tiara_instrument_multimeter::Mode::Diode
                    && meter.next_trigger().is_some())
                .then(|| meter.connection().clone())
            })
            .collect();
        let mut tests: Vec<_> = rack
            .devices
            .values()
            .filter(|device| {
                device
                    .bench
                    .as_ref()
                    .and_then(|b| b.meter.as_ref())
                    .is_none_or(|m| m.schedule().armed)
            })
            .flat_map(|device| device.tests.iter().cloned())
            .collect();
        let displays: Vec<_> = rack
            .devices
            .values()
            .flat_map(|device| device.displays.iter().cloned())
            .collect();
        let Engine::Impedance(bridge) = rack.engine_mut()? else {
            return Err("Select impedance mode for active tests".into());
        };
        if tests.is_empty() && displays.is_empty() && diodes.is_empty() {
            return Err("No connected virtual impedance meters".into());
        }
        // A schematic meter has one drive even when several panels watch it.
        let mut stock: BTreeMap<_, _> = bridge
            .source
            .stock
            .iter()
            .map(|(key, stock)| (*key, stock.meter.request()))
            .collect();
        for display in &displays {
            let test = display.request();
            stock.insert(test.connection.channel(), test);
        }
        tests.extend(stock.into_values());
        let owner = bridge.pending.insert(Arc::new(()));
        Ok(ImpedanceJob {
            owner: Arc::downgrade(owner),
            source: Arc::clone(&bridge.source),
            tests,
            diodes,
            displays,
        })
    }

    /// # Errors
    /// Rejects superseded results, changed documents and failed tests as a unit.
    pub fn finish_impedance_tests(
        &mut self,
        session: InstrumentSession,
        reply: ImpedanceReply,
    ) -> Result<ImpedanceReadings, String> {
        let rack = self.rack(session)?;
        let Engine::Impedance(bridge) = rack.engine_mut()? else {
            return Err("The instrument mode changed".into());
        };
        if !bridge
            .pending
            .as_ref()
            .is_some_and(|owner| Weak::ptr_eq(&reply.owner, &Arc::downgrade(owner)))
        {
            return Err("Stale impedance measurement".into());
        }
        bridge.cancel();
        let readings = reply.readings?;
        let previous = bridge.last_test_ps;
        let time = rack
            .devices
            .values()
            .filter_map(|device| device.bench.as_ref()?.meter.as_ref()?.next_trigger())
            .min()
            .unwrap_or(previous)
            .max(previous);
        let mut updates = Vec::new();
        for meter in rack
            .devices
            .values_mut()
            .filter_map(|device| device.bench.as_mut()?.meter.as_mut())
        {
            let mut next = meter.clone();
            if next.settings().mode == tiara_instrument_multimeter::Mode::Diode {
                next.observe_diode(time, &reply.drops)?;
            } else {
                next.observe_test(time, &readings)?;
            }
            updates.push((meter, next));
        }
        // The pending token covers all bindings. Commit memory only after
        // every channel has succeeded and the snapshot is still current.
        for (meter, updated) in updates {
            *meter = updated;
        }
        for (current, updated) in rack
            .devices
            .values_mut()
            .flat_map(|device| &mut device.displays)
            .zip(reply.displays)
        {
            debug_assert_eq!(current.target, updated.target);
            *current = updated;
        }
        if let Engine::Impedance(bridge) = rack.engine_mut()? {
            bridge.last_test_ps = time;
        }
        Ok(readings)
    }
}

impl ImpedanceJob {
    #[cfg(feature = "desktop")]
    pub(super) fn bench_only(mut self) -> Self {
        // All excitation ports still participate in interference checks.
        // Sampling a bench meter must not advance LCR statistics or records.
        self.displays.clear();
        self
    }

    fn deck(&self, hz: Option<f64>) -> Result<Netlist, String> {
        if self.owner.strong_count() == 0 {
            return Err("Cancelled impedance measurement".into());
        }
        let title = "TIARA active impedance";
        let document = &self.source.document;
        if self.tests.iter().any(|test| {
            !matches!(
                test.method,
                tiara_simulation::instrument::ImpedanceMethod::TwoWire
            )
        }) {
            spice_netlist::require_discharged(document)?;
        }
        if self.source.native {
            return hz.map_or_else(
                || spice_netlist::native_operating_point(document, title),
                |frequency| spice_netlist::native_ac(document, title, single_ac_point(frequency)),
            );
        }
        let deck = spice_netlist::of(document, title);
        if !deck.wanting.is_empty() {
            return Err(deck.wanting.join("\n"));
        }
        Ok(deck)
    }

    fn execute_diodes(self) -> ImpedanceReply {
        let solve = || {
            if self.owner.strong_count() == 0 {
                return Err("Cancelled diode measurement".into());
            }
            if !self.tests.is_empty() || !self.displays.is_empty() {
                return Err("Disconnect other test sources before driving a diode".into());
            }
            let junctions = spice_netlist::diode_test_ports(&self.source.document)?;
            self.source.circuit.test_diodes(&junctions, &self.diodes)
        };
        let (readings, drops) = match solve() {
            Ok(drops) => (Ok(BTreeMap::new()), drops),
            Err(error) => (Err(error), BTreeMap::new()),
        };
        ImpedanceReply {
            owner: self.owner,
            readings,
            drops,
            displays: self.displays,
        }
    }

    /// Run outside the workspace lock. Stock meter channels participate in
    /// interference checks and stay out of the virtual device readout.
    #[must_use]
    pub fn execute(mut self) -> ImpedanceReply {
        if !self.diodes.is_empty() {
            return self.execute_diodes();
        }
        let readings = self
            .source
            .circuit
            .test_impedances(&self.tests, |hz| self.deck(hz))
            .map_err(|why| match why {
                ImpedanceError::Deck(message) => message,
                ImpedanceError::Network(error) => {
                    format!("Active meters require a passive network. {error}")
                }
                ImpedanceError::Coupled(channel) => format!(
                    "Test signal interference at meter {}, channel {}. Isolate the meter ports.",
                    channel.instrument.instance, channel.channel
                ),
                ImpedanceError::Channel(channel, message) => format!(
                    "Meter {}, channel {}. {message}",
                    channel.instrument.instance, channel.channel
                ),
            })
            .and_then(|mut readings| {
                for display in &mut self.displays {
                    let request = display.request();
                    match &mut display.model {
                        Model::Quick(meter) => meter.observe(&request, &readings)?,
                        Model::Lcr(meter) => meter.observe(&request, &readings)?,
                    }
                    readings.insert(display.target, readings[&request.connection.channel()]);
                }
                for key in self.source.stock.keys() {
                    readings.remove(key);
                }
                Ok(readings)
            });
        ImpedanceReply {
            owner: self.owner,
            readings,
            drops: BTreeMap::new(),
            displays: self.displays,
        }
    }
}
