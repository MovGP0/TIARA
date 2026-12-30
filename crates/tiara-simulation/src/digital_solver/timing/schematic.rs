use std::collections::{BTreeMap, BTreeSet};

use tiara_circuit::ddb_device::Facing;
use tiara_circuit::logic_gate::{self, Gate, Logic};
use tiara_circuit::schematic_document::{Document, Id, Part};
use tiara_circuit::schematic_file::digital::{self, Device, GateModel};
use tiara_circuit::spice_netlist::is_reference;

use super::{
    Counter, Delay, Driver, Signal, TimedGate, Transition, Waveforms, Wired, run_network,
    storage::{
        HC112_DELAY, Inputs, LATCH_DATA, LATCH_ENABLE, LS112_DELAY, Register, TTL76_DELAY, Trigger,
        propagation,
    },
};

#[derive(Debug)]
pub struct Lane {
    pub name: String,
    pub net: u32,
}

#[derive(Debug)]
pub struct Bus {
    pub name: String,
    /// Local bit names and resolved, global net numbers in declaration order.
    pub members: Vec<(String, u32)>,
}

#[derive(Debug)]
pub struct TimingResult {
    pub end_ps: u64,
    pub nets: Waveforms,
    pub lanes: Vec<Lane>,
    /// Explicit groups only. Similar scalar names alone never form a bus.
    pub buses: Vec<Bus>,
    /// External pulses and switches that may be changed during stepping.
    pub inputs: BTreeMap<u32, String>,
    /// First undisplayed event time, only present in step-by-step mode.
    pub next_ps: Option<u64>,
}

pub const LAST_TICK: u64 = (1 << 53) - 1;

/// Convert a time in seconds to the nearest digital simulation tick.
///
/// # Errors
/// Rejects negative or nonfinite times and ticks beyond exact diagram precision.
pub fn picoseconds(seconds: f64) -> Result<u64, String> {
    let ticks = (seconds * 1e12).round();
    // Bound the conversion to the exact integer range of binary64 so that
    // adjacent ticks remain distinguishable on export to the diagram.
    if !(0.0..=9_007_199_254_740_991.0).contains(&ticks) || seconds < 0.0 {
        return Err("Time exceeds the digital simulator's picosecond range".into());
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Ok(ticks as u64)
}

// The two General propagation fields in clcf.cat correspond to UGATE
// TPLHTY and TPHLTY in examples/Spice/HALF_ADD.CIR and 74190.CIR.
// These are the saved digital model defaults, including the fixed 4082
// delay in 74190.CIR. There is no analog supply input to these gates.
const fn model(kind: GateModel) -> (Gate, Delay) {
    let (logic, inputs, rise_ps, fall_ps) = match kind {
        // Release and sink paths. TI SDLS147 (non-LS 74136) and
        // onsemi MM74HCT05, 4.5 V, 1 kΩ, 50 pF, 25 °C maxima.
        GateModel::Sn74136 => (Logic::OpenCollectorXor, 2, 30_000, 32_000),
        GateModel::Sn74hct05 => (Logic::OpenDrainNot, 1, 20_000, 22_000),
        // Fixed HCT typical tpd and ALS maximum (TI SN74HCT00/04/08/32
        // and SN74ALS04B switching characteristics).
        GateModel::Sn74hct00 | GateModel::Sn74ls00 => (Logic::Nand, 2, 10_000, 10_000),
        GateModel::Sn74hct04 => (Logic::Not, 1, 13_000, 13_000),
        GateModel::Sn74hct08 => (Logic::And, 2, 13_000, 13_000),
        GateModel::Sn74hct32 => (Logic::Or, 2, 13_000, 13_000),
        GateModel::Sn74als04 => (Logic::Not, 1, 11_000, 11_000),
        // Non-ideal UGATE defaults. The 40106 operates on resolved
        // digital levels only. CD4081B uses TI SCHS054C, 5 V maximum.
        GateModel::Cmos40106 => (Logic::Not, 1, 50_000, 50_000),
        GateModel::Cmos4069 => (Logic::Not, 1, 70_000, 70_000),
        GateModel::Cmos4001 => (Logic::Nor, 2, 10_000, 10_000),
        GateModel::Cmos4081 => (Logic::And, 2, 200_000, 200_000),
        GateModel::Sn74hc00 => (Logic::Nand, 2, 15_000, 15_000),
        GateModel::Sn74hc02 => (Logic::Nor, 2, 15_000, 15_000),
        GateModel::Sn74hc04 => (Logic::Not, 1, 15_000, 15_000),
        GateModel::Sn74hc08 => (Logic::And, 2, 15_000, 20_000),
        GateModel::Sn74hc10 => (Logic::Nand, 3, 15_000, 15_000),
        GateModel::Sn74hc11 => (Logic::And, 3, 20_000, 20_000),
        GateModel::Sn74hc20 => (Logic::Nand, 4, 15_000, 15_000),
        GateModel::Sn74hc21 => (Logic::And, 4, 18_000, 18_000),
        GateModel::Sn74hc32 => (Logic::Or, 2, 18_000, 18_000),
        GateModel::Sn74hc86 => (Logic::Xor, 2, 20_000, 20_000),
        GateModel::Sn74ls04 => (Logic::Not, 1, 10_000, 10_000),
        GateModel::Sn74ls08 => (Logic::And, 2, 13_000, 11_000),
        GateModel::Sn7421 => (Logic::And, 4, 27_000, 19_000),
        GateModel::Sn7400 => (Logic::Nand, 2, 22_000, 15_000),
        GateModel::Sn7402 => (Logic::Nor, 2, 22_000, 15_000),
        GateModel::Sn7404 => (Logic::Not, 1, 22_000, 15_000),
        GateModel::Sn7408 => (Logic::And, 2, 27_000, 19_000),
        GateModel::Sn7410 => (Logic::Nand, 3, 22_000, 15_000),
        GateModel::Sn7411 => (Logic::And, 3, 27_000, 19_000),
        GateModel::Sn7420 => (Logic::Nand, 4, 22_000, 15_000),
        GateModel::Sn7486 => (Logic::Xor, 2, 30_000, 22_000),
        GateModel::Cmos4082 => (Logic::And, 4, 210_000, 210_000),
        GateModel::Sn7432 => (Logic::Or, 2, 15_000, 22_000),
    };
    (Gate { logic, inputs }, Delay { rise_ps, fall_ps })
}

fn title(part: &Part) -> String {
    if part.label.is_empty() {
        format!("{} #{}", part.kind, part.id.number())
    } else {
        part.label.clone()
    }
}

#[derive(Clone, Copy)]
enum Storage {
    D(digital::DFlipFlop),
    Sn74ls112,
    Sn74hc112(Option<[f64; 2]>),
    Sn7476(Option<[f64; 2]>),
    Sn74100,
}

struct Connections {
    buses: BTreeMap<Id, digital::BusOutput>,
    pins: BTreeMap<(Id, String), u32>,
    grounds: BTreeSet<u32>,
}

impl Connections {
    fn new(document: &Document) -> Result<Self, String> {
        if let Some(message) = document.virtual_connection_errors().into_iter().next() {
            return Err(message);
        }
        let mut pins = BTreeMap::new();
        let nets = crate::netlist::nets(document);
        let buses = digital::bus_outputs(document, &nets)?;
        for net in nets.into_iter().filter(|net| !net.is_a_bus) {
            for (id, name) in net.pins {
                if pins.insert((id, name.clone()), net.number).is_some() {
                    return Err(format!("Part #{} has ambiguous pin {name}", id.number()));
                }
            }
        }
        let mut result = Self {
            buses,
            pins,
            grounds: BTreeSet::new(),
        };
        for part in document
            .parts()
            .iter()
            .filter(|part| !part.hidden && is_reference(document, part))
        {
            let net = result.single(part)?;
            result.grounds.insert(net);
        }
        Ok(result)
    }

    fn net(&self, part: &Part, pin: &str) -> Result<u32, String> {
        self.pins
            .get(&(part.id, pin.to_owned()))
            .copied()
            .ok_or_else(|| format!("{} has unconnected pin {pin}", title(part)))
    }

    fn single(&self, part: &Part) -> Result<u32, String> {
        let [pin] = part.pins.as_slice() else {
            return Err(format!("{} needs a single terminal", title(part)));
        };
        self.net(part, &pin.name)
    }

    fn gate(&self, part: &Part, gate: Gate, delay: Delay) -> Result<TimedGate, String> {
        let facings: Vec<_> = part.pins.iter().map(|pin| pin.facing).collect();
        let which = match facings.as_slice() {
            [Facing::Left, Facing::Right] => Some(1),
            [Facing::Right, Facing::Left] => Some(0),
            _ => logic_gate::output_pin(&facings),
        }
        .filter(|_| facings.len() == gate.inputs + 1)
        .ok_or_else(|| format!("{} has missing or ambiguous gate pins", title(part)))?;
        let mut inputs = part
            .pins
            .iter()
            .map(|pin| self.net(part, &pin.name))
            .collect::<Result<Vec<_>, _>>()?;
        let output = inputs.remove(which);
        Ok(TimedGate {
            wired: Wired {
                part: part.id,
                gate,
                inputs,
                output,
            },
            delay,
        })
    }

    fn register(&self, part: &Part, model: Storage, ideal: bool) -> Result<Register, String> {
        let (name, pins, delay) = match model {
            Storage::D(d) => (
                "D flip-flop",
                &["D", ">", "~C~", "~Q~", "Q", "~P~"][..],
                propagation(d),
            ),
            Storage::Sn74ls112 | Storage::Sn74hc112(_) | Storage::Sn7476(_) => (
                "JK flip-flop",
                &["J", ">", "K", "~C~", "~Q~", "Q", "~P~"][..],
                match model {
                    Storage::Sn74hc112(Some([rise, fall]))
                    | Storage::Sn7476(Some([rise, fall])) => Delay {
                        rise_ps: picoseconds(rise)?,
                        fall_ps: picoseconds(fall)?,
                    },
                    Storage::Sn74hc112(None) => HC112_DELAY,
                    Storage::Sn7476(None) => TTL76_DELAY,
                    _ => LS112_DELAY,
                },
            ),
            Storage::Sn74100 => ("D latch", &["D", "E", "Q"][..], LATCH_DATA),
        };
        if part
            .pins
            .iter()
            .map(|pin| pin.name.as_str())
            .ne(pins.iter().copied())
        {
            return Err(format!(
                "{} has missing or ambiguous {name} pins",
                title(part)
            ));
        }
        let outputs = ["Q", "~Q~"].map(|name| self.pins.get(&(part.id, name.to_owned())).copied());
        let (trigger, clock) = if matches!(model, Storage::Sn74100) {
            (
                Trigger::Transparent {
                    data: self.net(part, "D")?,
                    enable_delay: if ideal {
                        Delay::default()
                    } else {
                        LATCH_ENABLE
                    },
                },
                self.net(part, "E")?,
            )
        } else {
            let inputs = if matches!(model, Storage::D(_)) {
                Inputs::D(self.net(part, "D")?)
            } else {
                let j = self.net(part, "J")?;
                let k = self.net(part, "K")?;
                if matches!(model, Storage::Sn7476(_)) {
                    Inputs::MasterSlave { j, k }
                } else {
                    Inputs::Jk { j, k }
                }
            };
            (
                Trigger::Edge {
                    inputs,
                    clear: self.net(part, "~C~")?,
                    preset: self.net(part, "~P~")?,
                },
                self.net(part, ">")?,
            )
        };
        Ok(Register {
            trigger,
            clock,
            outputs,
            delay: if ideal { Delay::default() } else { delay },
        })
    }

    fn counter(&self, part: &Part, ideal: bool) -> Result<Counter, String> {
        // Package numbers are stable across drawing order and rotation.
        let mut pins = part
            .pins
            .iter()
            .map(|pin| pin.name.as_str())
            .collect::<BTreeSet<_>>();
        let input = |name| self.net(part, name);
        let output = |name: &str| self.pins.get(&(part.id, name.to_owned())).copied();
        let inputs = ["4", "5", "14", "11", "15", "1", "10", "9"];
        let outputs = ["3", "2", "6", "7", "12", "13"];
        if part.pins.len() != 14 || !inputs.iter().chain(&outputs).all(|name| pins.remove(*name)) {
            return Err(format!(
                "{} has missing or ambiguous SN74190 terminals",
                title(part)
            ));
        }
        let [en, dir, clk, load, a, b, c, d] = inputs.map(input);
        Ok(Counter {
            inputs: [en?, dir?, clk?, load?, a?, b?, c?, d?],
            outputs: outputs.map(output),
            ideal,
        })
    }

    fn digital_pin(&self, part: &Part, terminal: &str) -> Result<u32, String> {
        if !matches!(part.pins.as_slice(), [pin] if pin.name == terminal) {
            return Err(format!(
                "{} needs a single digital pin {terminal}",
                title(part)
            ));
        }
        self.net(part, terminal)
    }

    fn source_net(&self, part: &Part, class: Option<u16>) -> Result<u32, String> {
        // Only a verified native single-terminal class can omit ground.
        let net = if class.is_some_and(digital::single_terminal) {
            let terminal = if class == Some(digital::HIGH_LOW_SWITCH) {
                "3"
            } else {
                "1"
            };
            self.digital_pin(part, terminal)?
        } else {
            let reference = self.net(part, "1")?;
            if !self.grounds.contains(&reference) {
                return Err(format!("{} needs a ground reference at pin 1", title(part)));
            }
            self.net(part, "2")?
        };
        if self.grounds.contains(&net) {
            return Err(format!("{} drives a grounded net N{net}", title(part)));
        }
        Ok(net)
    }
}

#[allow(
    clippy::float_cmp,
    reason = "Only identical source times can share a sample"
)]
fn pulse_driver(
    net: u32,
    pulse: &digital::PulseSequence,
    manual: Option<&[Transition]>,
) -> Result<Driver, String> {
    // FUN_00de9350 and FUN_00de94b0 read through the last row due at
    // the sample time. Group before rounding so Driver still rejects
    // distinct physical times that collide at picosecond precision.
    let edges = pulse
        .rows
        .chunk_by(|a, b| a.0 == b.0)
        .filter_map(|group| group.last())
        .map(|&(time, level)| {
            Ok(Transition {
                at_ps: picoseconds(time)?,
                level,
            })
        })
        .collect::<Result<_, String>>()?;
    // In a repeating table only the initial default and first event can
    // coincide. Their shared sample moves later repeat indices back by one.
    let mut repeat_from = pulse.repeat_from;
    if repeat_from > 1 && pulse.rows.get(1).is_some_and(|row| row.0 == 0.0) {
        repeat_from -= 1;
    }
    Driver::new(Signal { net, edges }, repeat_from, manual)
}

fn fixed_source(net: u32, level: digital::PulseLevel) -> Result<Driver, String> {
    level_driver(net, level, None)
}

fn level_driver(
    net: u32,
    level: digital::PulseLevel,
    manual: Option<&[Transition]>,
) -> Result<Driver, String> {
    Driver::new(
        Signal {
            net,
            edges: vec![Transition { at_ps: 0, level }],
        },
        0,
        manual,
    )
}

fn probe(part: &Part, net: u32) -> (u32, Lane) {
    let (index, name) = probe_name(part);
    (index, Lane { name, net })
}

fn probe_name(part: &Part) -> (u32, String) {
    let label = title(part);
    let (index, name) = label
        .rsplit_once(':')
        .and_then(|(name, number)| {
            (!name.is_empty()).then_some((number.parse::<u32>().ok()?, name))
        })
        .unwrap_or((u32::MAX, &label));
    (index, name.to_owned())
}

/// Resolve a schematic and plot its numbered Output probes in channel order.
/// Without probes, show each gate output in schematic order.
///
/// # Errors
/// Returns the responsible part or net for an unknown digital model, invalid
/// time, disconnected pin, unsupported bus, missing stimulus or conflict.
pub fn analyze(
    document: &Document,
    class_of: &impl Fn(&str) -> Option<String>,
    end_seconds: f64,
    ideal: bool,
) -> Result<TimingResult, String> {
    analyze_with_inputs(document, class_of, end_seconds, ideal, &Waveforms::new())
}

/// Run a bounded acquisition with virtual pattern-generator inputs.
///
/// On each selected pulse or switch input the first supplied edge takes over from the
/// schematic stimulus. The schematic itself is unchanged. The generator and
/// analyzer share the exact same picosecond event times, including the end tick.
///
/// # Errors
/// In addition to [`analyze`] failures, rejects unordered or empty
/// overrides, edges beyond the acquisition window, shared drivers and
/// changes to nets outside [`TimingResult::inputs`].
pub fn analyze_with_inputs(
    document: &Document,
    class_of: &impl Fn(&str) -> Option<String>,
    end_seconds: f64,
    ideal: bool,
    changes: &Waveforms,
) -> Result<TimingResult, String> {
    let end_ps = picoseconds(end_seconds)?;
    if end_ps == 0 {
        return Err("Digital end time must be at least one picosecond".into());
    }
    let mut budget = super::MAX_TRANSITIONS;
    for (net, edges) in changes {
        budget = budget
            .checked_sub(edges.len())
            .ok_or("Too many digital pattern transitions")?;
        if edges.iter().any(|edge| edge.at_ps > end_ps) {
            return Err(format!(
                "N{net} has a pattern transition after the acquisition window"
            ));
        }
    }
    run(document, class_of, end_ps, ideal, changes, None, None)
}

/// Run digital timing and record source-level evaluations when HDL is present.
///
/// # Errors
/// In addition to [`analyze`] failures, rejects untraceable feedback and
/// runs that would exceed the debugger's recording budget.
pub fn analyze_debug(
    document: &Document,
    class_of: &impl Fn(&str) -> Option<String>,
    end_seconds: f64,
    ideal: bool,
) -> Result<(TimingResult, Option<super::DebugTrace>), String> {
    let end_ps = picoseconds(end_seconds)?;
    let mut recorder = super::Recorder::new(end_ps, ideal);
    let result = run(
        document,
        class_of,
        end_ps,
        ideal,
        &Waveforms::new(),
        None,
        Some(&mut recorder),
    )?;
    Ok((result, recorder.finish()?))
}

/// Simulate a page of digital steps from the specified tick (inclusive).
///
/// The first manual level replaces the scheduled stimulus from that tick on.
/// Replaying the prefix preserves in-flight and cancelled gate transitions.
///
/// # Errors
/// Rejects changes to internal nets, out-of-order manual changes and the
/// same unsupported circuit states as [`analyze`].
pub fn step_sequence(
    document: &Document,
    class_of: &impl Fn(&str) -> Option<String>,
    changes: &Waveforms,
    start_ps: u64,
) -> Result<TimingResult, String> {
    step_sequence_with_mode(document, class_of, changes, start_ps, false)
}

/// Replay a page with the same model delay selection as Digital Timing.
///
/// # Errors
/// Rejects invalid inputs, unsupported devices and unstable feedback at
/// or before the requested tick.
pub fn step_sequence_with_mode(
    document: &Document,
    class_of: &impl Fn(&str) -> Option<String>,
    changes: &Waveforms,
    start_ps: u64,
    ideal: bool,
) -> Result<TimingResult, String> {
    if start_ps > LAST_TICK {
        return Err("The digital step time is out of range.".into());
    }
    run(
        document,
        class_of,
        LAST_TICK,
        ideal,
        changes,
        Some(start_ps),
        None,
    )
}

fn unmodelled_gate(
    part: &Part,
    class_of: &impl Fn(&str) -> Option<String>,
    ideal: bool,
) -> Result<Gate, String> {
    let gate = class_of(&part.kind)
        .and_then(|name| logic_gate::of_class(&name))
        .ok_or_else(|| format!("{} is unsupported in digital timing", title(part)))?;
    if !ideal {
        return Err(format!(
            "{} has no known propagation delay. Select ideal components.",
            title(part)
        ));
    }
    Ok(gate)
}

fn passive(
    has_device: bool,
    document: &Document,
    part: &Part,
    connections: &Connections,
    probes: &mut Vec<(u32, Lane)>,
) -> Result<bool, String> {
    let class = document.native_component_class(part.id);
    if !has_device && class.is_none() && crate::draft_symbols::is_bench_instrument(part) {
        return Ok(true);
    }
    // Jumpers have already joined their nets. Like a test point,
    // they neither drive the net nor add a duplicate Output trace.
    if document.is_jumper(part)
        || document.is_power_marker(part)
        || class == Some(tiara_circuit::stock_components::TEST_POINT_TAG)
    {
        connections.single(part)?;
        return Ok(true);
    }
    if !has_device
        && class.map_or_else(
            || part.kind.eq_ignore_ascii_case("Output"),
            |tag| tiara_circuit::stock_components::kind_for_native_tag(tag) == Some("Output"),
        )
        && part.catalogue.is_none()
        && part.registry.is_none()
    {
        probes.push(probe(part, connections.single(part)?));
        return Ok(true);
    }
    // Digital timing can display a logic level relative to ground, but
    // cannot interpret a differential voltage or simulate analog loading.
    if !has_device && class == Some(tiara_circuit::stock_components::VOLTMETER_TAG) {
        let reference = connections.net(part, "-")?;
        if part.pins.len() != 2 || !connections.grounds.contains(&reference) {
            return Err(format!("{} needs a ground reference at pin -", title(part)));
        }
        probes.push(probe(part, connections.net(part, "+")?));
        return Ok(true);
    }
    // Unknown native components may have a gate's name as their caption.
    // Never let a label or the ideal-gate fallback hide a mixed-signal part.
    if !has_device && let Some(tag) = class {
        return Err(format!(
            "{} (native class 0x{tag:04X}) is unsupported in digital timing",
            title(part)
        ));
    }
    Ok(false)
}

fn validate_inputs(
    inputs: &mut BTreeMap<u32, String>,
    shared: BTreeSet<u32>,
    changes: &Waveforms,
) -> Result<(), String> {
    // A net-level override cannot identify one driver on a shared line.
    for net in shared {
        inputs.remove(&net);
    }
    if let Some(net) = changes.keys().find(|net| !inputs.contains_key(net)) {
        return Err(format!(
            "N{net} is not a digital pulse input or high-low switch"
        ));
    }
    Ok(())
}

mod hdl;
mod hierarchy;
#[cfg(test)]
mod native_macro_tests;

#[cfg(test)]
#[test]
fn bus_output_orders_bits_and_preserves_four_levels_without_installed_symbols() {
    use digital::PulseLevel::{DontCare, High, HighImpedance, Low};
    use tiara_circuit::{schematic_file, symbol_library::SymbolLibrary};
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/bus-output.tsc");
    let doc = schematic_file::read_with_symbols(&path, &mut SymbolLibrary::default()).unwrap();
    for ideal in [true, false] {
        let run = analyze(&doc, &|_| None, 50e-9, ideal).unwrap();
        assert_eq!(run.inputs.len(), 4);
        assert_eq!(run.buses.len(), 1);
        assert_eq!(run.buses[0].name, "Q");
        assert_eq!(run.lanes.len(), 4);
        for (i, lane) in run.lanes.iter().enumerate() {
            assert_eq!(lane.name, format!("Q{i}"));
            assert_eq!(run.buses[0].members[i], (lane.name.clone(), lane.net));
            assert_eq!(run.inputs[&lane.net], format!("Drive{i}"));
            let events = &run.nets[&lane.net];
            for step in 0..4 {
                let edge = events
                    .iter()
                    .rev()
                    .find(|e| e.at_ps <= step * 10_000)
                    .unwrap();
                assert_eq!(edge.level, if step == i as u64 { High } else { Low });
            }
            assert_eq!(
                events.last().unwrap().level,
                [High, Low, DontCare, HighImpedance][i]
            );
        }
    }
}

#[derive(Default)]
struct Network {
    gates: Vec<TimedGate>,
    registers: Vec<Register>,
    counters: Vec<Counter>,
    sources: Vec<Driver>,
    inputs: BTreeMap<u32, String>,
    shared: BTreeSet<u32>,
    probes: Vec<(u32, Lane)>,
    buses: Vec<Bus>,
    board_pins: Vec<(u32, String)>,
}

impl Network {
    fn add_stimulus(
        &mut self,
        path: &str,
        part: &Part,
        signal: Result<Driver, String>,
    ) -> Result<(), String> {
        let signal = signal.map_err(|why| format!("{}: {why}", title(part)))?;
        let net = signal.net;
        if self
            .inputs
            .insert(net, format!("{path}{}", title(part)))
            .is_some()
        {
            self.shared.insert(net);
        }
        self.sources.push(signal);
        Ok(())
    }

    fn add_scope(
        &mut self,
        scope: &hierarchy::Scope<'_>,
        class_of: &impl Fn(&str) -> Option<String>,
        ideal: bool,
        changes: &Waveforms,
    ) -> Result<(), String> {
        let document = scope.document;
        let connections = &scope.connections;
        let devices = digital::devices(document)?;
        let first = self.probes.len();
        for part in document.parts().iter().filter(|part| {
            !part.hidden
                && !is_reference(document, part)
                && !scope.ports.contains(&part.id)
                && document.macro_body(part.id).is_none()
        }) {
            if passive(
                devices.contains_key(&part.id),
                document,
                part,
                connections,
                &mut self.probes,
            )? {
                continue;
            }
            self.add_part(scope, part, devices.get(&part.id), class_of, ideal, changes)?;
        }
        for (_, lane) in &mut self.probes[first..] {
            lane.name.insert_str(0, &scope.path);
        }
        Ok(())
    }

    fn add_bus(&mut self, scope: &hierarchy::Scope<'_>, part: &Part) -> Result<(), String> {
        let bus = scope
            .connections
            .buses
            .get(&part.id)
            .ok_or_else(|| format!("{} has no bus assignment", title(part)))?;
        let (index, name) = probe_name(part);
        self.buses.push(Bus {
            name: format!("{}{name}", scope.path),
            members: bus.members.clone(),
        });
        for (name, net) in &bus.members {
            self.probes.push((
                index,
                Lane {
                    name: name.clone(),
                    net: *net,
                },
            ));
        }
        Ok(())
    }

    fn add_part(
        &mut self,
        scope: &hierarchy::Scope<'_>,
        part: &Part,
        device: Option<&Device>,
        class_of: &impl Fn(&str) -> Option<String>,
        ideal: bool,
        changes: &Waveforms,
    ) -> Result<(), String> {
        let document = scope.document;
        let connections = &scope.connections;
        let class = document.native_component_class(part.id);
        let (gate, delay) = match device {
            Some(Device::Sn74190) => {
                self.counters.push(connections.counter(part, ideal)?);
                return Ok(());
            }
            Some(Device::BusOutput) => return self.add_bus(scope, part),
            // FUN_015232c0 routes registry codes 1120 and 1121 alike
            // to a passive observation of pin 1, independent of the option.
            Some(
                Device::LogicIndicator
                | Device::LogicIndicatorDisplay { .. }
                | Device::LogicIndicator2 { .. },
            ) => {
                self.probes
                    .push(probe(part, connections.digital_pin(part, "1")?));
                return Ok(());
            }
            Some(Device::FpgaPin(_)) => {
                let net = connections.digital_pin(part, "1")?;
                if part.pins[0].offset != tiara_circuit::schematic_document::Point::new(0, 0) {
                    return Err(format!("{} needs a board pin at its origin", title(part)));
                }
                self.board_pins
                    .push((net, format!("{}{}", scope.path, title(part))));
                return Ok(());
            }
            // A fixed low drives its net independently of ground. TDVS (1119)
            // stays high regardless of its stored voltage (FUN_01521af0).
            Some(
                device @ (Device::DigitalLow | Device::DigitalHigh | Device::DigitalSupply { .. }),
            ) => {
                let net = connections.source_net(part, class)?;
                let level = if matches!(device, Device::DigitalLow) {
                    digital::PulseLevel::Low
                } else {
                    digital::PulseLevel::High
                };
                self.sources.push(fixed_source(net, level)?);
                self.shared.insert(net);
                return Ok(());
            }
            // FUN_015232c0 binds codes 1200/1201 to pin 1. FUN_01521af0
            // evaluates only their table or clock fields (FUN_00de9350,
            // FUN_014f7dd0). A named reference does not add another input.
            Some(Device::Clock(clock) | Device::ReferencedClock(clock, _)) => {
                let net = connections.source_net(part, class)?;
                self.sources.push(
                    Driver::clock(net, *clock).map_err(|why| format!("{}: {why}", title(part)))?,
                );
                // Manual edits identify pulse generators by their net.
                // A clock cannot be edited as if it were a pulse table.
                self.shared.insert(net);
                return Ok(());
            }
            Some(Device::Pulse(pulse) | Device::ReferencedPulse(pulse, _)) => {
                let net = connections.source_net(part, class)?;
                self.add_stimulus(
                    &scope.path,
                    part,
                    pulse_driver(net, pulse, changes.get(&net).map(Vec::as_slice)),
                )?;
                return Ok(());
            }
            Some(Device::HighLowSwitch(switch)) => {
                let net = connections.source_net(part, class)?;
                self.add_stimulus(
                    &scope.path,
                    part,
                    level_driver(
                        net,
                        switch.high.into(),
                        changes.get(&net).map(Vec::as_slice),
                    ),
                )?;
                return Ok(());
            }
            Some(Device::DFlipFlop(model)) => {
                self.registers
                    .push(connections.register(part, Storage::D(*model), ideal)?);
                return Ok(());
            }
            Some(Device::Sn74100) => {
                self.registers
                    .push(connections.register(part, Storage::Sn74100, ideal)?);
                return Ok(());
            }
            Some(device @ (Device::Sn74ls112 | Device::Sn74hc112(_) | Device::Sn7476(_))) => {
                let model = match device {
                    Device::Sn74hc112(delays) => Storage::Sn74hc112(*delays),
                    Device::Sn7476(delays) => Storage::Sn7476(*delays),
                    _ => Storage::Sn74ls112,
                };
                self.registers
                    .push(connections.register(part, model, ideal)?);
                return Ok(());
            }
            Some(Device::Gate(kind)) => model(*kind),
            None => (unmodelled_gate(part, class_of, ideal)?, Delay::default()),
        };
        self.gates.push(connections.gate(
            part,
            gate,
            if ideal { Delay::default() } else { delay },
        )?);

        Ok(())
    }
}

fn run(
    document: &Document,
    class_of: &impl Fn(&str) -> Option<String>,
    end_ps: u64,
    ideal: bool,
    changes: &Waveforms,
    after: Option<u64>,
    mut debug: Option<&mut super::Recorder>,
) -> Result<TimingResult, String> {
    let (mut scopes, last_net) = hierarchy::scopes(document)?;
    let grounds: BTreeSet<_> = scopes
        .iter()
        .flat_map(|s| s.connections.grounds.iter().copied())
        .collect();
    let mut network = Network::default();
    for &net in &grounds {
        network
            .sources
            .push(fixed_source(net, digital::PulseLevel::Low)?);
    }
    for scope in &mut scopes {
        scope.connections.grounds.extend(grounds.iter().copied());
        network
            .add_scope(scope, class_of, ideal, changes)
            .map_err(|why| format!("{}{why}", scope.path))?;
    }
    let outputs = hdl::instantiate(&mut network, &scopes, last_net, ideal, debug.as_deref_mut())?;
    let Network {
        gates,
        registers,
        counters,
        sources,
        mut inputs,
        shared,
        probes,
        buses,
        board_pins,
    } = network;
    validate_inputs(&mut inputs, shared, changes)?;
    // A probe wired directly to an active source needs no logic gate.
    // Ground references alone do not form a timing experiment.
    if gates.is_empty()
        && registers.is_empty()
        && counters.is_empty()
        && (probes.is_empty() || sources.len() == grounds.len())
    {
        return Err(super::Error::NothingDigital.to_string());
    }
    let (nets, next_ps) = run_network(
        &gates,
        &registers,
        &counters,
        sources,
        end_ps,
        after,
        debug.filter(|d| d.has_modules()),
    )?;
    for (net, label) in board_pins {
        if !nets.contains_key(&net) {
            return Err(format!("{label} has no independent driver on N{net}"));
        }
    }
    let lanes = output_lanes(probes, &gates, &registers, &counters, &nets, &outputs)?;
    Ok(TimingResult {
        end_ps,
        nets,
        lanes,
        buses,
        inputs,
        next_ps,
    })
}

fn output_lanes(
    mut probes: Vec<(u32, Lane)>,
    gates: &[TimedGate],
    registers: &[Register],
    counters: &[Counter],
    nets: &Waveforms,
    outputs: &hdl::Outputs,
) -> Result<Vec<Lane>, String> {
    if probes.is_empty() {
        let pins = registers
            .iter()
            .flat_map(|part| part.outputs.into_iter().flatten());
        for net in gates
            .iter()
            .map(|gate| gate.wired.output)
            .chain(pins)
            .chain(
                counters
                    .iter()
                    .flat_map(|part| part.outputs.into_iter().flatten()),
            )
            .filter(|net| !outputs.internal.contains(net))
        {
            probes.push((
                net,
                Lane {
                    name: outputs
                        .labels
                        .get(&net)
                        .cloned()
                        .unwrap_or_else(|| format!("N{net}")),
                    net,
                },
            ));
        }
    } else {
        probes.sort_by_key(|(index, _)| *index);
    }
    let mut lanes = Vec::new();
    for (_, lane) in probes {
        if !nets.contains_key(&lane.net) {
            return Err(format!(
                "{} probes an undriven net N{}",
                lane.name, lane.net
            ));
        }
        lanes.push(lane);
    }
    Ok(lanes)
}

#[cfg(test)]
mod gate_tests;

#[cfg(test)]
mod fixture {
    include!(concat!(env!("TIARA_TEST_FIXTURES"), "/digital/symbols.rs"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use tiara_circuit::{schematic_file, symbol_library::SymbolLibrary};

    #[test]
    fn gate_delays_match_installed_general_models() {
        let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
            return;
        };
        let catalogue = std::fs::read(Path::new(&home).join("clcf.cat")).unwrap();
        let mut verified = BTreeSet::new();
        let models = [
            ("SN7400", GateModel::Sn7400),
            ("SN7402", GateModel::Sn7402),
            ("SN7404", GateModel::Sn7404),
            ("SN7410", GateModel::Sn7410),
            ("SN7411", GateModel::Sn7411),
            ("SN74LS00", GateModel::Sn74ls00),
            ("SN74HC00", GateModel::Sn74hc00),
            ("SN74HC02", GateModel::Sn74hc02),
            ("SN74HC04", GateModel::Sn74hc04),
            ("SN74HC08", GateModel::Sn74hc08),
            ("SN74HC10", GateModel::Sn74hc10),
            ("SN74HC11", GateModel::Sn74hc11),
            ("SN74HC20", GateModel::Sn74hc20),
            ("SN74HC21", GateModel::Sn74hc21),
            ("SN74HC32", GateModel::Sn74hc32),
            ("SN74HC86", GateModel::Sn74hc86),
            ("SN74LS04", GateModel::Sn74ls04),
            ("SN74LS08", GateModel::Sn74ls08),
            ("SN7421", GateModel::Sn7421),
            ("SN7408", GateModel::Sn7408),
            ("SN7432", GateModel::Sn7432),
            ("SN7420", GateModel::Sn7420),
            ("SN7486", GateModel::Sn7486),
            ("4082", GateModel::Cmos4082),
        ];
        // The catalogue index stores a length-prefixed name and a pointer
        // at byte 22. Check every matching General record, including aliases.
        for (i, &length) in catalogue.iter().enumerate() {
            if !matches!(length, 4 | 6 | 8) {
                continue;
            }
            let Some(entry) = catalogue.get(i..i + 26) else {
                break;
            };
            let name = &entry[1..=usize::from(length)];
            let Some(&(label, kind)) = models.iter().find(|(s, _)| s.as_bytes() == name) else {
                continue;
            };
            let offset = u32::from_le_bytes(entry[22..26].try_into().unwrap()) as usize;
            let Some(record) = catalogue.get(offset..).and_then(|tail| tail.get(..47)) else {
                continue;
            };
            if !record.starts_with(b"\x07General") {
                continue;
            }
            let ticks = |start: usize| {
                picoseconds(f64::from_le_bytes(
                    record[start..start + 8].try_into().unwrap(),
                ))
                .unwrap()
            };
            let (_, delay) = model(kind);
            assert_eq!(delay.rise_ps, ticks(31), "{label} low to high");
            assert_eq!(delay.fall_ps, ticks(39), "{label} high to low");
            verified.insert(label);
        }
        for (label, _) in models {
            assert!(verified.contains(label), "missing model {label}");
        }
    }

    #[test]
    fn gate_delays_follow_the_output_direction_for_each_input() {
        use super::super::simulate;
        // Independently drive each pin while the other inputs are at
        // their non-controlling levels. Also exercise both XOR parities.
        for (kind, count, other, initial, rise, fall) in [
            (GateModel::Sn74hc08, 2, true, false, 15_000, 20_000),
            (GateModel::Sn74ls08, 2, true, false, 13_000, 11_000),
            (GateModel::Sn74ls04, 1, true, true, 10_000, 10_000),
            (GateModel::Sn7421, 4, true, false, 27_000, 19_000),
            (GateModel::Sn74ls00, 2, true, true, 10_000, 10_000),
            (GateModel::Sn7400, 2, true, true, 22_000, 15_000),
            (GateModel::Sn7402, 2, false, true, 22_000, 15_000),
            (GateModel::Sn7410, 3, true, true, 22_000, 15_000),
            (GateModel::Sn7411, 3, true, false, 27_000, 19_000),
            (GateModel::Sn7420, 4, true, true, 22_000, 15_000),
            (GateModel::Sn7486, 2, false, false, 30_000, 22_000),
            (GateModel::Sn7486, 2, true, true, 30_000, 22_000),
            (GateModel::Cmos4082, 4, true, false, 210_000, 210_000),
        ] {
            let (gate, delay) = model(kind);
            let wired = Wired {
                part: Id::none(),
                gate,
                inputs: (1..=count).collect(),
                output: count + 1,
            };
            let event = |at_ps, high: bool| Transition {
                at_ps,
                level: high.into(),
            };
            for input in 1..=count {
                let sources: Vec<_> = (1..=count)
                    .map(|net| Signal {
                        net,
                        edges: if net == input {
                            vec![event(0, false), event(300_000, true), event(600_000, false)]
                        } else {
                            vec![event(0, other)]
                        },
                    })
                    .collect();
                for ideal in [true, false] {
                    let stage = TimedGate {
                        wired: wired.clone(),
                        delay: if ideal { Delay::default() } else { delay },
                    };
                    let waves = simulate(&[stage], &sources, 900_000).unwrap();
                    let lag = |high| {
                        if ideal {
                            0
                        } else if high {
                            rise
                        } else {
                            fall
                        }
                    };
                    assert_eq!(
                        waves[&(count + 1)],
                        [
                            event(0, initial),
                            event(300_000 + lag(!initial), !initial),
                            event(600_000 + lag(initial), initial),
                        ],
                        "{kind:?}, input {input}, ideal {ideal}"
                    );
                }
            }
        }
    }

    #[test]
    fn installed_storage_pins_follow_their_roles_in_every_pose() {
        use tiara_circuit::schematic_document::{Point, Sheet, WireKind};
        use tiara_circuit::symbol_library::{
            D_FLIP_FLOP_TAG, JK_FLIP_FLOP_TAG, LATCH_TAG, stock_symbol_for_native_tag,
        };
        let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
            return;
        };
        let mut library = SymbolLibrary::at(Some(home.into()));
        for (tag, model) in [
            (D_FLIP_FLOP_TAG, Storage::D(digital::DFlipFlop::Sn7474)),
            (JK_FLIP_FLOP_TAG, Storage::Sn74ls112),
            (JK_FLIP_FLOP_TAG, Storage::Sn74hc112(None)),
            (JK_FLIP_FLOP_TAG, Storage::Sn7476(None)),
            (LATCH_TAG, Storage::Sn74100),
        ] {
            let symbol = stock_symbol_for_native_tag(tag).unwrap();
            for turns in 0..4 {
                for mirror in [false, true] {
                    let mut sheet = Sheet::default();
                    let id = sheet.place_pinned("U", Point::new(30, 30), library.pins_of(&symbol));
                    sheet.select(id, false);
                    for _ in 0..turns {
                        sheet.rotate_selection(true);
                    }
                    if mirror {
                        sheet.mirror_selection();
                    }
                    for at in sheet.document().parts()[0].joins() {
                        let end = if turns % 2 == 0 {
                            Point::new(at.x + 1, at.y)
                        } else {
                            Point::new(at.x, at.y + 1)
                        };
                        sheet.draw_wire(at, end, WireKind::Wire);
                    }
                    let connections = Connections::new(sheet.document()).unwrap();
                    let part = &sheet.document().parts()[0];
                    let bound = connections.register(part, model, true).unwrap();
                    let net = |name| connections.net(part, name).unwrap();
                    if let Trigger::Transparent { data, enable_delay } = bound.trigger {
                        assert!(matches!(model, Storage::Sn74100));
                        assert_eq!(bound.outputs, [Some(net("Q")), None]);
                        assert_eq!([data, bound.clock], ["D", "E"].map(net));
                        assert_eq!(BTreeSet::from([data, bound.clock, net("Q")]).len(), 3);
                        assert_eq!(enable_delay, Delay::default());
                        let mut wrong = part.clone();
                        wrong.pins.swap(0, 1);
                        assert!(connections.register(&wrong, model, true).is_err());
                        continue;
                    }
                    let Trigger::Edge {
                        inputs,
                        clear,
                        preset,
                    } = bound.trigger
                    else {
                        unreachable!()
                    };
                    let mut actual = vec![
                        bound.clock,
                        clear,
                        preset,
                        bound.outputs[0].unwrap(),
                        bound.outputs[1].unwrap(),
                    ];
                    assert_eq!(actual, [">", "~C~", "~P~", "Q", "~Q~"].map(net));
                    match model {
                        Storage::Sn74100 => panic!("missing latch"),
                        Storage::D(_) => {
                            assert_eq!(inputs, Inputs::D(net("D")));
                            actual.push(net("D"));
                        }
                        Storage::Sn74ls112 | Storage::Sn74hc112(_) => {
                            assert_eq!(
                                inputs,
                                Inputs::Jk {
                                    j: net("J"),
                                    k: net("K")
                                }
                            );
                            actual.extend([net("J"), net("K")]);
                        }
                        Storage::Sn7476(_) => {
                            assert_eq!(
                                inputs,
                                Inputs::MasterSlave {
                                    j: net("J"),
                                    k: net("K")
                                }
                            );
                            actual.extend([net("J"), net("K")]);
                        }
                    }
                    assert_eq!(actual.iter().collect::<BTreeSet<_>>().len(), actual.len());
                }
            }
        }
    }

    #[test]
    fn installed_gate_pins_keep_their_roles_when_turned_or_mirrored() {
        use tiara_circuit::schematic_document::{Point, Sheet, WireKind};
        let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
            return;
        };
        let mut library = SymbolLibrary::at(Some(home.into()));
        for (tag, kind, output) in [
            (0x05ea, GateModel::Sn74hc04, "1"),
            (0x05eb, GateModel::Sn74hc08, "2"),
            (0x05ec, GateModel::Sn74hc32, "2"),
            (0x05ee, GateModel::Sn7400, "2"),
            (0x05f2, GateModel::Sn7402, "2"),
            (0x05f4, GateModel::Sn7410, "3"),
            (0x05f3, GateModel::Sn7411, "3"),
            (0x05f9, GateModel::Sn7420, "4"),
            (0x05fa, GateModel::Sn7486, "2"),
            (0x0aee, GateModel::Cmos4082, "4"),
        ] {
            let symbol = tiara_circuit::symbol_library::stock_symbol_for_native_tag(tag).unwrap();
            for turns in 0..4 {
                for mirror in [false, true] {
                    let mut sheet = Sheet::default();
                    let id = sheet.place_pinned("U", Point::new(30, 30), library.pins_of(&symbol));
                    sheet.select(id, false);
                    for _ in 0..turns {
                        sheet.rotate_selection(true);
                    }
                    if mirror {
                        sheet.mirror_selection();
                    }
                    for at in sheet.document().parts()[0].joins() {
                        let end = if turns % 2 == 0 {
                            Point::new(at.x + 1, at.y)
                        } else {
                            Point::new(at.x, at.y + 1)
                        };
                        sheet.draw_wire(at, end, WireKind::Wire);
                    }
                    let connections = Connections::new(sheet.document()).unwrap();
                    let part = &sheet.document().parts()[0];
                    let (gate, delay) = model(kind);
                    let mut short = part.clone();
                    short.pins.pop();
                    assert!(connections.gate(&short, gate, delay).is_err());
                    let bound = connections.gate(part, gate, delay).unwrap();
                    assert_eq!(bound.wired.output, connections.net(part, output).unwrap());
                    assert_eq!(bound.wired.inputs.len(), gate.inputs);
                    for (i, input) in bound.wired.inputs.iter().enumerate() {
                        assert_eq!(*input, connections.net(part, &i.to_string()).unwrap());
                    }
                }
            }
        }
    }

    fn check_switch_terminal(doc: &Document) {
        let mut invalid = doc
            .parts()
            .iter()
            .find(|p| doc.native_component_class(p.id) == Some(digital::HIGH_LOW_SWITCH))
            .unwrap()
            .clone();
        invalid.pins[0].name = "1".into();
        assert!(
            Connections::new(doc)
                .unwrap()
                .source_net(&invalid, Some(digital::HIGH_LOW_SWITCH))
                .is_err()
        );
    }

    #[test]
    fn switch_inputs_drive_gates_and_half_adder_without_editing_saved_state() {
        use super::super::{High, Low};
        use tiara_circuit::schematic_document::{Point, Sheet, WireKind};
        let mut library = super::fixture::symbols();
        let edge = |at_ps, level| Transition { at_ps, level };
        for (name, initial) in [("board-gates.tsc", High), ("board-adder.tsc", Low)] {
            let path = Path::new(env!("TIARA_TEST_FIXTURES"))
                .join("digital")
                .join(name);
            let doc = schematic_file::read_with_symbols(&path, &mut library).unwrap();
            let mut sheet = Sheet::holding(doc);
            let doc = sheet.document();
            let run = analyze(doc, &|_| None, 4e-6, true).unwrap();
            assert_eq!(run.inputs.len(), 2);
            let net = |label| {
                *run.inputs
                    .iter()
                    .find(|(_, s)| s.as_str() == label)
                    .unwrap()
                    .0
            };
            let (a, b) = (net("A"), net("B"));
            for n in [a, b] {
                assert_eq!(run.nets[&n], [edge(0, initial)]);
            }
            let changes = Waveforms::from([
                (a, vec![edge(0, Low), edge(2_000_000, High)]),
                (
                    b,
                    vec![
                        edge(0, Low),
                        edge(1_000_000, High),
                        edge(2_000_000, Low),
                        edge(3_000_000, High),
                    ],
                ),
            ]);
            let pattern = analyze_with_inputs(doc, &|_| None, 4e-6, true, &changes).unwrap();
            let stepped = step_sequence(doc, &|_| None, &changes, 0).unwrap();
            assert_eq!(pattern.lanes.len(), if initial == High { 3 } else { 2 });
            for lane in &pattern.lanes {
                for i in 0..4 {
                    let (x, y) = (i & 2 != 0, i & 1 != 0);
                    let expected = match lane.name.as_str() {
                        "NOT A" => !x,
                        "A AND B" | "L3" => x && y,
                        "A OR B" => x || y,
                        "L1" => x ^ y,
                        other => panic!("unexpected indicator {other}"),
                    };
                    for result in [&pattern, &stepped] {
                        let sample = result.nets[&lane.net]
                            .iter()
                            .rev()
                            .find(|e| e.at_ps <= i * 1_000_000 + 900_000)
                            .unwrap();
                        assert_eq!(sample.level, expected.into(), "{} row {i}", lane.name);
                    }
                }
            }
            assert_eq!(analyze(doc, &|_| None, 4e-6, true).unwrap().nets, run.nets);
            check_switch_terminal(doc);
            if initial == Low {
                let mut grounded = Sheet::holding(doc.clone());
                grounded.place_with_pins(
                    "GND",
                    Point::new(28, 21),
                    tiara_circuit::schematic_document::Rotation::default(),
                    false,
                    "GND",
                    vec![tiara_circuit::schematic_document::Pin::new(
                        "1",
                        Point::new(0, 0),
                    )],
                );
                assert!(
                    analyze(grounded.document(), &|_| None, 1e-6, true)
                        .unwrap_err()
                        .contains("grounded net")
                );
                sheet.draw_wire(Point::new(28, 21), Point::new(28, 34), WireKind::Wire);
                assert!(
                    analyze(sheet.document(), &|_| None, 1e-6, true)
                        .unwrap_err()
                        .contains("conflicting external drivers")
                );
                assert!(step_sequence(sheet.document(), &|_| None, &changes, 0).is_err());
            }
        }
    }

    #[test]
    fn alternate_indicators_probe_both_counter_clocks_in_sheet_order() {
        use super::super::{High, Low};
        use tiara_circuit::schematic_document::{Point, Sheet, WireKind};
        let mut library = super::fixture::symbols();
        let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/clocks.tsc");
        let doc = schematic_file::read_with_symbols(&path, &mut library).unwrap();
        // Keep only the two clock sources, their grounds and the two
        // rotated indicators placed directly on those source terminals.
        let mut sheet = Sheet::holding(doc.clone());
        for part in doc.parts() {
            if !matches!((part.at.x, part.at.y), (19 | 24, 51 | 56)) {
                sheet.select(part.id, true);
            }
        }
        for wire in doc.wires() {
            sheet.select(wire.id, true);
        }
        sheet.delete_selection();
        assert_eq!(sheet.document().parts().len(), 6);
        let run = analyze(sheet.document(), &|_| None, 215e-6, true).unwrap();
        let [second, first] = run.lanes.as_slice() else {
            panic!("expected both clock indicators")
        };
        assert_eq!(
            (second.name.as_str(), first.name.as_str()),
            ("Clk2", "Clk1")
        );
        assert!(run.inputs.is_empty());
        // The 200 kHz clock starts low at 10 us and stops at 100 us.
        // The 300 kHz clock is low for the first 30% of each cycle.
        let edge = |at_ps, level| Transition { at_ps, level };
        let mut a = vec![edge(0, Low)];
        for i in 0..18 {
            a.extend([
                edge(12_500_000 + i * 5_000_000, High),
                edge(15_000_000 + i * 5_000_000, Low),
            ]);
        }
        let mut b = vec![edge(0, Low)];
        for i in 0..30 {
            let period = |n: u64| (n * 10_000_000 + 1) / 3;
            b.extend([
                edge(111_000_000 + period(i), High),
                edge(110_000_000 + period(i + 1), Low),
            ]);
        }
        assert_eq!(run.nets[&first.net], a);
        assert_eq!(run.nets[&second.net], b);
        let changes = Waveforms::from([(first.net, vec![edge(0, High)])]);
        assert!(step_sequence(sheet.document(), &|_| None, &changes, 0).is_err());
        let page = step_sequence(sheet.document(), &|_| None, &Waveforms::new(), 0).unwrap();
        assert_eq!(page.nets[&first.net], a);
        assert_eq!(page.nets[&second.net], b);
        // Keep each terminal on a wire even after its counterpart is
        // removed, so the checks reach the driver and probe validation.
        for x in [19, 24] {
            for y in [51, 56] {
                sheet.draw_wire(Point::new(x, y), Point::new(x + 1, y), WireKind::Wire);
            }
        }
        for (remove, why) in [
            (&["Clk1", "Clk2"][..], "no gates"),
            (&["Clock 1", "Clock2"][..], "no gates"),
            (&["Clock 1"][..], "undriven"),
        ] {
            let mut broken = Sheet::holding(sheet.document().clone());
            for label in remove {
                broken.select(broken.part_called(label).unwrap(), true);
            }
            broken.delete_selection();
            let err = analyze(broken.document(), &|_| None, 215e-6, true).unwrap_err();
            assert!(err.contains(why), "{err}");
        }
    }

    #[test]
    fn native_clocks_connect_to_the_reference_pin_and_drive_the_signal_pin() {
        let mut library = super::fixture::symbols();
        let examples = Path::new(env!("TIARA_TEST_FIXTURES")).join("digital");
        for file in ["feedback.tsc", "reference.tsc"] {
            let path = examples.join(file);
            let doc = schematic_file::read_with_symbols(&path, &mut library).unwrap();
            let clock = doc
                .parts()
                .iter()
                .find(|p| doc.native_component_class(p.id) == Some(0x05ff))
                .unwrap();
            let connections = Connections::new(&doc).unwrap();
            assert!(
                connections
                    .grounds
                    .contains(&connections.net(clock, "1").unwrap())
            );
            assert!(
                !connections
                    .grounds
                    .contains(&connections.net(clock, "2").unwrap())
            );
            let Device::Clock(model) = digital::devices(&doc).unwrap()[&clock.id] else {
                panic!("missing clock")
            };
            let mut source =
                Driver::clock(connections.source_net(clock, Some(0x05ff)).unwrap(), model).unwrap();
            let frequency = if file == "feedback.tsc" { 53.0 } else { 103.0 };
            assert_eq!(
                source.next_change(0).unwrap().unwrap().at_ps,
                picoseconds(0.5 / frequency).unwrap()
            );
            assert!(!doc.is_modified());
        }
    }

    #[test]
    fn rejects_invalid_time_or_sub_tick_run() {
        for time in [-1.0, 0.0, 1e-14, f64::INFINITY, f64::NAN, 1e10] {
            assert!(
                analyze(&Document::default(), &|_| None, time, true)
                    .unwrap_err()
                    .to_lowercase()
                    .contains("time")
            );
        }
    }

    #[test]
    fn coincident_pulses_sample_only_the_final_level_before_rounding() {
        use super::super::{High, Low, X, Z};
        let edge = |at_ps, level| Transition { at_ps, level };
        let mut pulse = digital::PulseSequence {
            rows: vec![(0.0, X), (0.0, Z), (0.0, High), (1e-8, Low), (1e-8, High)],
            repeat_from: 0,
        };
        let mut source = pulse_driver(1, &pulse, None).unwrap();
        assert_eq!(source.level, High);
        assert_eq!(source.next_change(0).unwrap(), None);
        pulse.rows.extend([(2e-8, Low), (2e-8, X), (2e-8, Z)]);
        let mut source = pulse_driver(1, &pulse, None).unwrap();
        assert_eq!(source.next_change(0).unwrap(), Some(edge(20_000, Z)));
        let mut edited = pulse_driver(1, &pulse, Some(&[edge(20_000, Low)])).unwrap();
        assert_eq!(edited.next_change(0).unwrap(), Some(edge(20_000, Low)));
        assert!(pulse_driver(1, &pulse, Some(&[edge(1, Low), edge(1, High)])).is_err());
        pulse.rows.push((2e-8 + 1e-13, High));
        let Err(why) = pulse_driver(1, &pulse, None) else {
            panic!("distinct times rounded into one sample")
        };
        assert!(
            why.contains("simultaneous source values at 20000 ps"),
            "{why}"
        );
    }

    #[test]
    fn pulse_sources_hold_high_across_the_coincident_ten_ns_rows() {
        use super::super::High;
        for name in ["coincident-42.tsc", "coincident-44.tsc"] {
            let path = Path::new(env!("TIARA_TEST_FIXTURES"))
                .join("digital")
                .join(name);
            let doc = schematic_file::read(&path).unwrap();
            let pulse = doc
                .parts()
                .iter()
                .find_map(|p| p.native_pulse_sequence())
                .unwrap();
            let mut source = pulse_driver(1, pulse, None).unwrap();
            assert_eq!(source.level, High);
            assert_eq!(source.next_change(0).unwrap(), None);
        }
    }

    #[test]
    fn pattern_capture_rejects_late_or_unknown_inputs() {
        let doc = Document::default();
        for (tick, message) in [
            (1001, "after the acquisition window"),
            (1000, "not a digital pulse input"),
        ] {
            let changes = Waveforms::from([(
                71,
                vec![Transition {
                    at_ps: tick,
                    level: super::super::High,
                }],
            )]);
            let error = analyze_with_inputs(&doc, &|_| None, 1e-9, true, &changes).unwrap_err();
            assert!(error.contains("N71") && error.contains(message), "{error}");
        }
    }

    #[test]
    fn pattern_capture_drives_the_half_adder_without_editing_it() {
        use super::super::{High, Low, X, Z};
        let mut library = super::fixture::symbols();
        let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/adder.tsc");
        let doc = schematic_file::read_with_symbols(&path, &mut library).unwrap();
        let original = analyze(&doc, &|_| None, 1e-6, true).unwrap();
        let [a, b, sum, carry] = original.lanes.as_slice() else {
            panic!("Expected a half adder")
        };
        let edge = |at_ps, level| Transition { at_ps, level };
        let inputs = Waveforms::from([
            (
                a.net,
                vec![
                    edge(0, Low),
                    edge(100_000, High),
                    edge(700_000, Z),
                    edge(1_000_000, X),
                ],
            ),
            (b.net, vec![edge(0, Low), edge(300_000, High)]),
        ]);
        let actual = analyze_with_inputs(&doc, &|_| None, 1e-6, true, &inputs).unwrap();
        assert_eq!(actual.nets[&a.net], inputs[&a.net]);
        assert_eq!(actual.nets[&b.net], inputs[&b.net]);
        assert_eq!(
            actual.nets[&sum.net][..3],
            [edge(0, Low), edge(100_000, High), edge(300_000, Low)]
        );
        assert_eq!(
            actual.nets[&carry.net][..2],
            [edge(0, Low), edge(300_000, High)]
        );
        let delayed = analyze_with_inputs(&doc, &|_| None, 1e-6, false, &inputs).unwrap();
        assert_eq!(delayed.nets[&carry.net][1], edge(327_000, High));
        let invalid = Waveforms::from([(sum.net, vec![edge(0, Low)])]);
        assert!(analyze_with_inputs(&doc, &|_| None, 1e-6, true, &invalid).is_err());
        assert_eq!(
            analyze(&doc, &|_| None, 1e-6, true).unwrap().nets,
            original.nets
        );
    }

    #[test]
    fn native_half_adder_probes_follow_the_ttl_delays() {
        let mut library = super::fixture::symbols();
        let examples = Path::new(env!("TIARA_TEST_FIXTURES"));
        for path in ["digital/adder.tsc", "digital/adder-wide.tsc"] {
            let doc =
                schematic_file::read_with_symbols(&examples.join(path), &mut library).unwrap();
            check_half_adder(&doc);
        }
    }

    fn check_half_adder(doc: &tiara_circuit::schematic_document::Document) {
        for ideal in [true, false] {
            let result = analyze(doc, &|_| None, 0.001, ideal).unwrap();
            assert_eq!(result.end_ps, 1_000_000_000);
            let delay = |ns| if ideal { 0 } else { ns * 1000_u64 };
            let a = 200_000_000;
            let b = 400_000_000;
            let c = 600_000_000;
            let expected = [
                ("Input_A", vec![0, a, c]),
                ("Input_B", vec![0, b]),
                (
                    "Sum",
                    vec![
                        0,
                        a + delay(15 + 27),
                        b + delay(27 + 15 + 19),
                        c + delay(19 + 22 + 27),
                    ],
                ),
                ("Carry", vec![0, b + delay(27), c + delay(19)]),
            ];
            assert_eq!(result.lanes.len(), expected.len());
            for (lane, (name, times)) in result.lanes.iter().zip(expected) {
                assert_eq!(lane.name, name);
                let edges = &result.nets[&lane.net];
                assert_eq!(edges.len(), times.len(), "{name}");
                for (i, (edge, at_ps)) in edges.iter().zip(times).enumerate() {
                    assert_eq!(
                        *edge,
                        Transition {
                            at_ps,
                            level: (i % 2 == 1).into()
                        },
                        "{name}"
                    );
                }
            }
        }
    }
}
