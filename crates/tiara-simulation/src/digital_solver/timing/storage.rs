//! Edge-triggered and transparent storage. Keep logical state separate from the delayed
//! output pins. A short pulse can be cancelled on one output but not the other.
use super::{BTreeMap, Circuit, Delay, High, Low, PulseLevel, Schedule, X, Z};
use crate::hdl::{Language, Reset};
use tiara_circuit::schematic_file::digital::DFlipFlop;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Inputs {
    D(u32),
    Jk { j: u32, k: u32 },
    MasterSlave { j: u32, k: u32 },
}

// Both native UEFF definitions in LED Arrow Kit
// specify 60 ns for both SN74HC112 clock paths. The controls are active low
// and the data transfers on CLK↓ (TI SCLS099I, §6.3).
pub(super) const HC112_DELAY: Delay = Delay {
    rise_ps: 60_000,
    fall_ps: 60_000,
};

// All 15 timed native SN7476 records use 25/40 ns. For pulse and
// sampling requirements see TI SDLS121, pp. 1–3 (SN7476, not LS76A).
pub(super) const TTL76_DELAY: Delay = Delay {
    rise_ps: 25_000,
    fall_ps: 40_000,
};
const TTL76_MIN_PULSE: u64 = 20_000;

// Every SN74LS112 Falling record in clcf.cat has 20 ns in both
// propagation fields. This is a fixed digital model.
pub(super) const LS112_DELAY: Delay = Delay {
    rise_ps: 20_000,
    fall_ps: 20_000,
};

// Both SN74100 latch entries in clcf.cat distinguish data and enable
// paths. The direction is that of Q, even on a rising enable.
pub(super) const LATCH_DATA: Delay = Delay {
    rise_ps: 16_000,
    fall_ps: 14_000,
};
pub(super) const LATCH_ENABLE: Delay = Delay {
    rise_ps: 16_000,
    fall_ps: 7_000,
};

#[derive(Clone, Copy)]
pub(super) enum Trigger {
    Hdl(Clocked),
    Edge {
        inputs: Inputs,
        clear: u32,
        preset: u32,
    },
    Transparent {
        data: u32,
        enable_delay: Delay,
    },
}

#[derive(Clone, Copy)]
pub(super) struct Clocked {
    pub language: Language,
    pub data: u32,
    pub rising: bool,
    pub reset: Option<Reset<u32>>,
    pub initial: PulseLevel,
}

impl Clocked {
    // Verilog also defines transitions into and out of X/Z as edges.
    // VHDL rising_edge and falling_edge require two known levels.
    const fn edge(self, previous: PulseLevel, next: PulseLevel, rising: bool) -> bool {
        let pair = if rising {
            (previous, next)
        } else {
            (next, previous)
        };
        matches!(pair, (Low, High))
            || matches!(self.language, Language::Verilog)
                && matches!(pair, (Low, X | Z) | (X | Z, High))
    }

    fn capture(
        self,
        memory: &mut Memory,
        clock: PulseLevel,
        nets: &BTreeMap<u32, PulseLevel>,
    ) -> Option<Assignment> {
        let edge = self.edge(memory.clock, clock, self.rising);
        memory.clock = clock;
        if let Some(reset) = self.reset {
            let level = nets[&reset.net];
            let active = level == if reset.active_high { High } else { Low };
            let previous = memory.first.level;
            memory.first.level = level;
            let direct = reset.asynchronous
                && match self.language {
                    Language::Verilog => self.edge(previous, level, reset.active_high),
                    Language::Vhdl => active && previous != level,
                };
            if !edge && !direct {
                return None;
            }
            if active {
                memory.target[0] = if reset.value { High } else { Low };
                return Some(Assignment::Reset(reset.net));
            }
        } else if !edge {
            return None;
        }
        memory.target[0] = nets[&self.data];
        Some(Assignment::Data)
    }
}

#[derive(Clone, Copy)]
pub(super) enum Assignment {
    Data,
    Reset(u32),
}

pub(super) struct Register {
    pub trigger: Trigger,
    // Clock for edge-triggered devices, enable for transparent latches.
    pub clock: u32,
    // Either pin may be left unloaded. Q and /Q need separate events.
    pub outputs: [Option<u32>; 2],
    pub delay: Delay,
}

pub(super) const fn propagation(part: DFlipFlop) -> Delay {
    // The Rising records in clcf.cat use the same low-to-high and
    // high-to-low fields for the clock and the direct inputs.
    let (rise_ps, fall_ps) = match part {
        DFlipFlop::Sn7474 => (25_000, 40_000),
        DFlipFlop::Sn74ls74 => (25_000, 30_000),
        DFlipFlop::Sn74hc74 => (30_000, 30_000),
    };
    Delay { rise_ps, fall_ps }
}

#[derive(Clone, Copy)]
struct Sample {
    level: PulseLevel,
    changed_at: u64,
}

impl Sample {
    const UNKNOWN: Self = Self {
        level: X,
        changed_at: 0,
    };

    fn at(&mut self, level: PulseLevel, now: u64) -> PulseLevel {
        // Keep the entire tick ambiguous if a derived clock arrives
        // in a later round, even if the data has since returned.
        if self.level != level {
            self.level = level;
            self.changed_at = now;
        }
        if self.changed_at == now || level == Z {
            X
        } else {
            level
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Memory {
    clock: PulseLevel,
    master_since: Option<u64>,
    direct_since: [Option<u64>; 2],
    first: Sample,
    second: Sample,
    pub(super) target: [PulseLevel; 2],
    delay: Delay,
}

const fn inverted(level: PulseLevel) -> PulseLevel {
    match level {
        High => Low,
        Low => High,
        X | Z => X,
    }
}

// TI SDLS073. With Q low only J matters. With Q high only K
// matters. An unknown prior state can still be set or reset.
fn jk_next(q: PulseLevel, j: PulseLevel, k: PulseLevel) -> PulseLevel {
    match q {
        Low => j,
        High => inverted(k),
        X | Z if j == inverted(k) => j,
        X | Z => X,
    }
}

impl Memory {
    pub const UNKNOWN: Self = Self {
        clock: X,
        master_since: None,
        direct_since: [None; 2],
        first: Sample::UNKNOWN,
        second: Sample::UNKNOWN,
        target: [X, X],
        delay: Delay {
            rise_ps: 0,
            fall_ps: 0,
        },
    };

    fn check_direct_pulses(&mut self, pins: [PulseLevel; 2], now: u64) {
        for (start, level) in self.direct_since.iter_mut().zip(pins) {
            if level == Low {
                start.get_or_insert(now);
            } else if start.take().is_some_and(|at| now - at < TTL76_MIN_PULSE) {
                self.target = [X, X];
            }
        }
    }

    fn sample(&mut self, part: &Register, nets: &BTreeMap<u32, PulseLevel>, now: u64) {
        self.delay = part.delay;
        let (inputs, clear, preset) = match part.trigger {
            Trigger::Hdl(_) => unreachable!("HDL drivers sample the common pre-update state"),
            Trigger::Edge {
                inputs,
                clear,
                preset,
            } => (inputs, clear, preset),
            Trigger::Transparent { data, enable_delay } => {
                let enable = nets[&part.clock];
                let data = match nets[&data] {
                    Z => X,
                    value => value,
                };
                if enable != self.clock {
                    self.delay = enable_delay;
                }
                let held = self.target[0];
                self.target[0] = match enable {
                    High => data,
                    // A change coincident with closing the latch can
                    // capture either value. A stable disabled latch holds.
                    Low if self.clock == Low => held,
                    Low | X | Z if held == data => held,
                    Low | X | Z => X,
                };
                self.clock = enable;
                return;
            }
        };
        // Normalize the active clock transition to low -> high, including
        // ambiguous edges. State is the stored bit, not the lagging Q net.
        let (clock, bit) = match inputs {
            Inputs::D(net) => (nets[&part.clock], self.first.at(nets[&net], now)),
            Inputs::Jk { j, k } => {
                let j = self.first.at(nets[&j], now);
                let k = self.second.at(nets[&k], now);
                (inverted(nets[&part.clock]), jk_next(self.target[0], j, k))
            }
            Inputs::MasterSlave { j, k } => {
                if part.delay != Delay::default() {
                    self.check_direct_pulses([nets[&clear], nets[&preset]], now);
                }
                let clock = inverted(nets[&part.clock]);
                let j = self.first.at(nets[&j], now);
                let k = self.second.at(nets[&k], now);
                if nets[&clear] != High || nets[&preset] != High || clock == X {
                    self.master_since = None;
                } else if clock == Low && (self.clock == High || now == 0) {
                    self.master_since = Some(now);
                }
                let bit = if self.master_since.is_some_and(|start| {
                    (part.delay == Delay::default() || now - start >= TTL76_MIN_PULSE)
                        && self.first.changed_at <= start
                        && self.second.changed_at <= start
                }) {
                    jk_next(self.target[0], j, k)
                } else {
                    X
                };
                (clock, bit)
            }
        };
        // TI SDLS119, SCLS094F and SDLS073. Both direct inputs
        // asserted drive both outputs high. Simultaneous release has
        // no guaranteed stored value.
        self.target = match (nets[&preset], nets[&clear]) {
            (Low, Low) => [High, High],
            (Low, High) => [High, Low],
            (High, Low) => [Low, High],
            (High, High) if self.target != [High, High] => match (self.clock, clock) {
                _ if now == 0 => self.target,
                (Low, High) => [bit, inverted(bit)],
                (Low | X | Z, High | X | Z) if clock != self.clock => {
                    if matches!(inputs, Inputs::Jk { .. }) && bit == self.target[0] {
                        self.target
                    } else {
                        [X, X]
                    }
                }
                _ => self.target,
            },
            _ => [X, X],
        };
        self.clock = clock;
    }
}

impl Schedule<'_> {
    pub(super) fn settle_registers(
        &mut self,
        circuit: &Circuit<'_>,
        now: u64,
        end: u64,
    ) -> Result<(), String> {
        let count = circuit.registers.len() + circuit.counters.len();
        if count == 0 {
            return Ok(());
        }
        for _ in 0..=2 * count {
            // Every stage observes the same snapshot, including on an
            // ideal shift register. Only publish outputs after sampling.
            for (part, memory) in circuit.registers.iter().zip(&mut self.memory) {
                if let Trigger::Hdl(cell) = part.trigger {
                    if let Some(branch) = cell.capture(memory, self.state[&part.clock], &self.state)
                        && let Some(debug) = &mut self.debug
                        && let Some(net) = part.outputs[0]
                    {
                        debug.capture(
                            net,
                            part.clock,
                            branch,
                            now,
                            memory.target[0],
                            self.state[&net],
                        )?;
                    }
                } else {
                    memory.sample(part, &self.state, now);
                }
            }
            self.sample_counters(circuit, now);
            let mut changed = self.drive_counters(circuit, now, end);
            for (index, part) in circuit.registers.iter().enumerate() {
                let delay = if now == 0 {
                    Delay::default()
                } else {
                    self.memory[index].delay
                };
                for (net, level) in part.outputs.into_iter().zip(self.memory[index].target) {
                    if let Some(net) = net {
                        changed |= self.drive(circuit, now, end, net, level, delay);
                    }
                }
            }
            if !changed {
                return Ok(());
            }
            if now == 0 {
                self.initialize_gates(circuit)?;
                self.affected.clear();
            } else {
                self.propagate(circuit, now, end)?;
            }
        }
        Err(format!(
            "Digital storage feedback did not settle at {now} ps"
        ))
    }
}
