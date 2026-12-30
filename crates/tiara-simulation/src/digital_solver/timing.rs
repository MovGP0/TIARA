//! Digital timing on the same connected gates as the static solver.
//!
//! Picoseconds give edges a shared, exact time key. Inputs at the same
//! instant are applied together before combinational propagation. A gate
//! cancels a pending change if its inputs reverse before the delay expires.

use std::collections::{BTreeMap, BTreeSet};

use super::{Error, Wired};
use PulseLevel::{DontCare as X, High, HighImpedance as Z, Low};
use tiara_circuit::logic_gate::Logic;
pub use tiara_circuit::pulse_level::PulseLevel;

mod hdl_debug;
mod schematic;
mod sn74190;
mod stimulus;
mod storage;
pub use hdl_debug::DebugTrace;
use hdl_debug::Recorder;
pub(crate) use schematic::LAST_TICK;
pub use schematic::{
    Bus, Lane, TimingResult, analyze, analyze_debug, analyze_with_inputs, picoseconds,
    step_sequence, step_sequence_with_mode,
};
use sn74190::Counter;
use stimulus::Driver;
use storage::{Memory, Register};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transition {
    pub at_ps: u64,
    pub level: PulseLevel,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Delay {
    pub rise_ps: u64,
    pub fall_ps: u64,
}

#[derive(Debug, Clone)]
pub struct TimedGate {
    pub wired: Wired,
    pub delay: Delay,
}

/// A signal always starts at time zero. Only changes follow the first entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signal {
    pub net: u32,
    pub edges: Vec<Transition>,
}

pub type Waveforms = BTreeMap<u32, Vec<Transition>>;
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Output {
    Source(usize),
    Gate(u32),
}

type Events = BTreeMap<u64, BTreeMap<Output, PulseLevel>>;

struct Circuit<'a> {
    registers: &'a [Register],
    counters: &'a [Counter],
    ordered: Vec<&'a TimedGate>,
    // The topologically sorted prefix feeds the remaining stateful
    // gates and their downstream logic, never the other way round.
    feedback_start: usize,
    consumers: BTreeMap<u32, Vec<usize>>,
}

impl<'a> Circuit<'a> {
    fn drivers(
        gates: &'a [TimedGate],
        registers: &[Register],
        counters: &[Counter],
        sources: &[Driver],
    ) -> Result<(BTreeSet<u32>, BTreeMap<u32, &'a TimedGate>), String> {
        let mut driven = BTreeSet::new();
        let mut fixed = BTreeSet::new();
        for signal in sources {
            driven.insert(signal.net);
            // Ordinary outputs tied together remain a wiring error. An
            // explicitly releasable line can instead have multiple sources.
            if !signal.can_release && !fixed.insert(signal.net) {
                return Err(format!("N{} has conflicting external drivers", signal.net));
            }
        }
        for net in registers
            .iter()
            .flat_map(|part| part.outputs.into_iter().flatten())
            .chain(
                counters
                    .iter()
                    .flat_map(|part| part.outputs.into_iter().flatten()),
            )
        {
            if !driven.insert(net) {
                return Err(format!("N{net} has conflicting storage drivers"));
            }
        }
        let mut pending = BTreeMap::new();
        for gate in gates {
            let Wired {
                output,
                inputs,
                gate: logic,
                ..
            } = &gate.wired;
            if inputs.len() != logic.inputs || inputs.is_empty() {
                return Err(format!(
                    "Gate driving N{output} has missing or extra inputs"
                ));
            }
            if driven.contains(output) {
                return Err(format!(
                    "N{output} has both a gate output and an external driver"
                ));
            }
            if pending.insert(*output, gate).is_some() {
                return Err(format!("N{output} has multiple gate outputs"));
            }
        }
        for part in counters {
            for (name, net) in part.terminals() {
                if !driven.contains(&net) && !pending.contains_key(&net) {
                    return Err(format!("N{net} is a floating {name} input to SN74190"));
                }
            }
        }
        for part in registers {
            let check = |role: &str, net| {
                if driven.contains(&net) || pending.contains_key(&net) {
                    Ok(())
                } else {
                    Err(format!(
                        "N{net} is a floating {role} input to digital storage"
                    ))
                }
            };
            match part.trigger {
                storage::Trigger::Hdl(cell) => {
                    check("D", cell.data)?;
                    check("clock", part.clock)?;
                    if let Some(reset) = cell.reset {
                        check("reset", reset.net)?;
                    }
                }
                storage::Trigger::Transparent { data, .. } => {
                    check("D", data)?;
                    check("enable", part.clock)?;
                }
                storage::Trigger::Edge {
                    inputs,
                    clear,
                    preset,
                } => {
                    match inputs {
                        storage::Inputs::D(net) => check("D", net)?,
                        storage::Inputs::Jk { j, k } | storage::Inputs::MasterSlave { j, k } => {
                            check("J", j)?;
                            check("K", k)?;
                        }
                    }
                    check("clock", part.clock)?;
                    check("clear", clear)?;
                    check("preset", preset)?;
                }
            }
        }
        Ok((driven, pending))
    }

    fn connect(
        gates: &'a [TimedGate],
        registers: &'a [Register],
        counters: &'a [Counter],
        sources: &[Driver],
    ) -> Result<Self, String> {
        if gates.is_empty() && registers.is_empty() && counters.is_empty() && sources.is_empty() {
            return Err(Error::NothingDigital.to_string());
        }
        let (driven, mut pending) = Self::drivers(gates, registers, counters, sources)?;
        let mut waiting = BTreeMap::<u32, Vec<u32>>::new();
        let mut ready = BTreeSet::new();
        for (&output, gate) in &pending {
            let mut blocked = false;
            for &input in &gate.wired.inputs {
                if !driven.contains(&input) {
                    if !pending.contains_key(&input) {
                        return Err(format!(
                            "N{input} is a floating input to the gate driving N{output}"
                        ));
                    }
                    blocked = true;
                    waiting.entry(input).or_default().push(output);
                }
            }
            if !blocked {
                ready.insert(output);
            }
        }
        let mut ordered = Vec::with_capacity(gates.len());
        let mut consumers = BTreeMap::<u32, Vec<usize>>::new();
        while let Some(net) = ready.pop_first() {
            let Some(gate) = pending.remove(&net) else {
                continue;
            };
            for &input in &gate.wired.inputs {
                consumers.entry(input).or_default().push(ordered.len());
            }
            ordered.push(gate);
            for &output in waiting.get(&net).into_iter().flatten() {
                if pending
                    .get(&output)
                    .is_some_and(|next| next.wired.inputs.iter().all(|n| !pending.contains_key(n)))
                {
                    ready.insert(output);
                }
            }
        }
        let feedback_start = ordered.len();
        // Follow each externally controllable path through the remaining
        // gates. An isolated inverter loop has no stimulus or initial state.
        let mut reachable: BTreeSet<_> = pending
            .iter()
            .filter(|(_, gate)| {
                gate.wired
                    .inputs
                    .iter()
                    .any(|net| !pending.contains_key(net))
            })
            .map(|(&output, _)| output)
            .collect();
        while let Some(net) = reachable.pop_first() {
            let Some(gate) = pending.remove(&net) else {
                continue;
            };
            for &input in &gate.wired.inputs {
                consumers.entry(input).or_default().push(ordered.len());
            }
            ordered.push(gate);
            reachable.extend(waiting.get(&net).into_iter().flatten().copied());
        }
        if let Some((&net, _)) = pending.first_key_value() {
            return Err(format!("N{net} has digital feedback with no driving input"));
        }
        Ok(Self {
            registers,
            counters,
            ordered,
            feedback_start,
            consumers,
        })
    }
}

// Strong 0/1/X/Z subset of IEEE 1164. The PSG Dontcare value maps to
// indeterminate X. A released driver contributes no value on a shared net.
fn resolve(a: PulseLevel, b: PulseLevel) -> PulseLevel {
    match (a, b) {
        (Z, value) | (value, Z) => value,
        _ if a == b => a,
        _ => X,
    }
}

fn gate_level(logic: Logic, inputs: impl Iterator<Item = PulseLevel>) -> PulseLevel {
    let inverted = matches!(logic, Logic::Not | Logic::Nand | Logic::Nor);
    let mut unknown = false;
    let mut parity = false;
    for input in inputs {
        match (logic, input) {
            (Logic::And | Logic::Nand, Low) | (Logic::Or | Logic::Nor, High) => {
                return PulseLevel::from((input == High) ^ inverted);
            }
            (_, X | Z) => unknown = true,
            (_, High) => parity = !parity,
            (_, Low) => {}
        }
    }
    if unknown {
        return X;
    }
    let value = match logic {
        Logic::And | Logic::Nand => true,
        Logic::Or | Logic::Nor => false,
        Logic::Buffer | Logic::Not | Logic::Xor => parity,
        Logic::OpenDrainNot => return if parity { Low } else { Z },
        Logic::OpenCollectorXor => return if parity { Z } else { Low },
    };
    PulseLevel::from(value ^ inverted)
}

#[derive(Default)]
struct Schedule<'a> {
    debug: Option<&'a mut Recorder>,
    memory: Vec<Memory>,
    counters: Vec<sn74190::State>,
    events: Events,
    // At most one delayed transition per gate and one event per source.
    pending: BTreeMap<u32, Transition>,
    drivers: Vec<Driver>,
    sources: BTreeMap<u32, Vec<usize>>,
    record_after: u64,
    transitions: usize,
    state: BTreeMap<u32, PulseLevel>,
    waves: Waveforms,
    affected: BTreeSet<usize>,
}

impl Schedule<'_> {
    fn advance(&mut self, index: usize, now: u64, end: u64) -> Result<(), String> {
        if let Some(next) = self.drivers[index].next_change(now)?
            && next.at_ps <= end
        {
            self.events
                .entry(next.at_ps)
                .or_default()
                .insert(Output::Source(index), next.level);
        }
        Ok(())
    }

    fn evaluate(&self, gate: &Wired) -> PulseLevel {
        let inputs = gate.inputs.iter().map(|n| self.state[n]);
        gate_level(gate.gate.logic, inputs)
    }

    fn resolved(&self, net: u32) -> PulseLevel {
        self.sources[&net]
            .iter()
            .map(|&index| self.drivers[index].level)
            .fold(Z, resolve)
    }

    // Consume every drive change at the same instant before resolving a
    // shared line. A handoff between two drivers need not change its level.
    fn apply_batch(
        &mut self,
        now: u64,
        end: u64,
        batch: BTreeMap<Output, PulseLevel>,
    ) -> Result<BTreeMap<u32, PulseLevel>, String> {
        let mut changed = BTreeMap::new();
        let mut touched = BTreeSet::new();
        for (output, level) in batch {
            match output {
                Output::Gate(net) => {
                    self.pending.remove(&net);
                    changed.insert(net, level);
                }
                Output::Source(index) => {
                    let driver = &mut self.drivers[index];
                    driver.level = level;
                    touched.insert(driver.net);
                    self.advance(index, now, end)?;
                    self.transitions += 1;
                }
            }
        }
        for net in touched {
            let level = self.resolved(net);
            if level != self.state[&net] {
                changed.insert(net, level);
            }
        }
        Ok(changed)
    }

    fn change(&mut self, circuit: &Circuit<'_>, at_ps: u64, net: u32, level: PulseLevel) {
        if let Some(debug) = &mut self.debug {
            debug.change(net, level);
        }
        self.state.insert(net, level);
        if !self.sources.contains_key(&net) {
            self.transitions += 1;
        }
        let wave = self.waves.entry(net).or_default();
        if at_ps <= self.record_after {
            wave.clear();
        }
        // Collapse intermediate zero-delay rounds into one settled tick.
        if wave.last().is_some_and(|last| last.at_ps == at_ps) {
            wave.pop();
        }
        if wave.last().is_none_or(|last| last.level != level) {
            wave.push(Transition { at_ps, level });
        }
        if let Some(outputs) = circuit.consumers.get(&net) {
            self.affected.extend(outputs);
        }
    }

    // Settle all feedback paths together. Within a round every gate
    // reads the same state, so neither net numbers nor gate order decide a
    // race. Publish only the settled values at this instant. At start-up
    // unknown storage stays X until a controlling input forces a level.
    fn settle_feedback(&mut self, circuit: &Circuit<'_>, time: Option<u64>) -> Result<(), String> {
        let gates = &circuit.ordered[circuit.feedback_start..];
        if gates.is_empty()
            || (time.is_some()
                && gates
                    .iter()
                    .all(|gate| gate.delay.rise_ps > 0 && gate.delay.fall_ps > 0))
        {
            return Ok(());
        }
        let mut old = BTreeMap::new();
        let mut updates = Vec::new();
        // Budget two passes through the feedback network for zero-time
        // propagation, independently of the timed transition limit.
        for _ in 0..=2 * gates.len() {
            updates.clear();
            for gate in gates {
                let net = gate.wired.output;
                let held = self.state[&net];
                let level = self.evaluate(&gate.wired);
                let before = old.get(&net).copied().unwrap_or(held);
                let target = if time.is_none() || gate.delay.towards(before, level) == 0 {
                    level
                } else {
                    before
                };
                if target != held {
                    updates.push((net, target));
                }
            }
            if updates.is_empty() {
                if let Some(now) = time {
                    for (net, before) in old {
                        let level = self.state[&net];
                        if level != before {
                            self.change(circuit, now, net, level);
                        }
                    }
                }
                return Ok(());
            }
            for &(net, level) in &updates {
                old.entry(net).or_insert_with(|| self.state[&net]);
                self.state.insert(net, level);
            }
        }
        Err(format!(
            "Digital feedback did not settle at {} ps near N{} (possible oscillation)",
            time.unwrap_or_default(),
            updates[0].0
        ))
    }

    fn propagate(&mut self, circuit: &Circuit<'_>, now: u64, end: u64) -> Result<(), String> {
        let mut settled = false;
        // Topological ranks keep an ideal gate from seeing an intermediate
        // value when the same input reaches it on paths of different lengths.
        while let Some(rank) = self.affected.pop_first() {
            if !settled && rank >= circuit.feedback_start {
                self.settle_feedback(circuit, Some(now))?;
                settled = true;
            }
            let gate = circuit.ordered[rank];
            let net = gate.wired.output;
            let level = self.evaluate(&gate.wired);
            if let Some(debug) = &mut self.debug {
                debug.evaluate(&gate.wired, now, level)?;
            }
            self.drive(circuit, now, end, net, level, gate.delay);
        }
        Ok(())
    }

    // True only when the output changed without a delay.
    fn drive(
        &mut self,
        circuit: &Circuit<'_>,
        now: u64,
        end: u64,
        net: u32,
        level: PulseLevel,
        delay: Delay,
    ) -> bool {
        if self
            .pending
            .get(&net)
            .is_some_and(|edge| edge.level == level)
        {
            return false;
        }
        // An intervening X can replace a pending 0 or 1 even when
        // the new target differs from the currently held output.
        if let Some(edge) = self.pending.remove(&net)
            && let Some(batch) = self.events.get_mut(&edge.at_ps)
        {
            batch.remove(&Output::Gate(net));
            if batch.is_empty() {
                self.events.remove(&edge.at_ps);
            }
        }
        let held = self.state[&net];
        if level == held {
            return false;
        }
        let delay = delay.towards(held, level);
        if delay <= end - now
            && let Some(debug) = &mut self.debug
        {
            debug.schedule(net, now, now + delay);
        }
        if delay == 0 {
            self.change(circuit, now, net, level);
            return true;
        } else if delay <= end - now {
            let at_ps = now + delay;
            self.pending.insert(net, Transition { at_ps, level });
            self.events
                .entry(at_ps)
                .or_default()
                .insert(Output::Gate(net), level);
        }
        false
    }

    fn initialize_gates(&mut self, circuit: &Circuit<'_>) -> Result<(), String> {
        for gate in &circuit.ordered[..circuit.feedback_start] {
            let level = self.evaluate(&gate.wired);
            if let Some(debug) = &mut self.debug {
                debug.evaluate(&gate.wired, 0, level)?;
                debug.schedule(gate.wired.output, 0, 0);
                debug.change(gate.wired.output, level);
            }
            self.state.insert(gate.wired.output, level);
        }
        for gate in &circuit.ordered[circuit.feedback_start..] {
            self.state.entry(gate.wired.output).or_insert(X);
        }
        self.settle_feedback(circuit, None)
    }
}

impl Delay {
    // The TTL deck supplies rising and falling delays. For X, use
    // the direction away from the held level.
    const fn towards(self, held: PulseLevel, level: PulseLevel) -> u64 {
        match (held, level) {
            (_, High | Z) | (Low, X) => self.rise_ps,
            _ => self.fall_ps,
        }
    }
}

/// Compute independent net transitions through the inclusive end time.
/// The initial point is the settled circuit before any input changes.
///
/// # Errors
/// Names missing initial states, unstable feedback, incomplete gates,
/// floating inputs, unordered stimuli and conflicting drivers.
pub fn simulate(gates: &[TimedGate], sources: &[Signal], end_ps: u64) -> Result<Waveforms, String> {
    let drivers = sources
        .iter()
        .cloned()
        .map(|signal| Driver::new(signal, 0, None))
        .collect::<Result<Vec<_>, _>>()?;
    run_drivers(gates, drivers, end_ps, None).map(|(waves, _)| waves)
}

// Keep a finite diagram within the memory budget of the desktop renderer.
// Stepping returns a page of distinct event times and the first unseen tick.
const MAX_TRANSITIONS: usize = 1_000_000;
const PAGE_TICKS: usize = 256;

fn run_drivers(
    gates: &[TimedGate],
    drivers: Vec<Driver>,
    end_ps: u64,
    after: Option<u64>,
) -> Result<(Waveforms, Option<u64>), String> {
    run_network(gates, &[], &[], drivers, end_ps, after, None)
}

fn run_network(
    gates: &[TimedGate],
    registers: &[Register],
    counters: &[Counter],
    drivers: Vec<Driver>,
    end_ps: u64,
    after: Option<u64>,
    debug: Option<&mut Recorder>,
) -> Result<(Waveforms, Option<u64>), String> {
    if end_ps == 0 {
        return Err("Digital end time must be positive".into());
    }
    let circuit = Circuit::connect(gates, registers, counters, &drivers)?;
    let mut schedule = Schedule {
        debug,
        memory: vec![Memory::UNKNOWN; registers.len()],
        counters: vec![sn74190::State::START; counters.len()],
        record_after: after.unwrap_or_default(),
        ..Schedule::default()
    };
    schedule.drivers = drivers;
    for index in 0..schedule.drivers.len() {
        let net = schedule.drivers[index].net;
        schedule.sources.entry(net).or_default().push(index);
        schedule.advance(index, 0, end_ps)?;
    }
    for &net in schedule.sources.keys() {
        schedule.state.insert(net, schedule.resolved(net));
    }
    for (part, memory) in registers.iter().zip(&mut schedule.memory) {
        if let storage::Trigger::Hdl(cell) = part.trigger {
            memory.target[0] = cell.initial;
        }
        for (net, initial) in part.outputs.into_iter().zip(memory.target) {
            if let Some(net) = net {
                schedule.state.insert(net, initial);
            }
        }
    }
    for net in counters
        .iter()
        .flat_map(|part| part.outputs.into_iter().flatten())
    {
        schedule.state.insert(net, X);
    }
    if let Some(debug) = &mut schedule.debug {
        debug.start(&circuit, &schedule.state)?;
    }
    schedule.initialize_gates(&circuit)?;
    schedule.settle_registers(&circuit, 0, end_ps)?;
    for (&net, &level) in &schedule.state {
        schedule
            .waves
            .insert(net, vec![Transition { at_ps: 0, level }]);
    }
    let mut ticks = 0;
    while let Some((now, batch)) = schedule.events.pop_first() {
        let changes = schedule.apply_batch(now, end_ps, batch)?;
        if !changes.is_empty() && after.is_some_and(|start| now > start) {
            if ticks == PAGE_TICKS {
                return Ok((schedule.waves, Some(now)));
            }
            ticks += 1;
        }
        for (net, level) in changes {
            schedule.change(&circuit, now, net, level);
        }
        let settled = schedule
            .propagate(&circuit, now, end_ps)
            .and_then(|()| schedule.settle_registers(&circuit, now, end_ps));
        if let Err(why) = settled {
            // A step page looks ahead. Keep the stable prefix so the user
            // can inspect or override the inputs before an unstable edge.
            // Replaying up to the edge itself reports the original error.
            if after.is_some_and(|start| start < now) {
                for wave in schedule.waves.values_mut() {
                    if wave.last().is_some_and(|edge| edge.at_ps == now) {
                        wave.pop();
                    }
                }
                return Ok((schedule.waves, Some(now)));
            }
            return Err(why);
        }
        if schedule.transitions > MAX_TRANSITIONS {
            let hint = if circuit.feedback_start < circuit.ordered.len() {
                "Check for oscillating feedback or shorten the run."
            } else {
                "Shorten the run or increase the pulse period."
            };
            return Err(format!(
                "Digital timing exceeded {MAX_TRANSITIONS} transitions. {hint}"
            ));
        }
    }
    Ok((schedule.waves, None))
}

#[cfg(test)]
mod tests;
