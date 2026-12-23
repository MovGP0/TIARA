//! Edge-triggered storage. Keep logical state separate from the delayed
//! output pins. A short pulse can be cancelled on one output but not the other.
use super::{BTreeMap, Circuit, Delay, High, Low, PulseLevel, Schedule, X, Z};
use tiara_circuit::schematic_file::digital::DFlipFlop;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Inputs {
    D(u32),
    Jk { j: u32, k: u32 },
}

// Every SN74LS112 Falling record in clcf.cat has 20 ns in both
// propagation fields. This is a fixed digital model.
pub(super) const LS112_DELAY: Delay = Delay {
    rise_ps: 20_000,
    fall_ps: 20_000,
};

pub(super) struct Register {
    pub inputs: Inputs,
    pub clock: u32,
    pub clear: u32,
    pub preset: u32,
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
    first: Sample,
    second: Sample,
    target: [PulseLevel; 2],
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
        first: Sample::UNKNOWN,
        second: Sample::UNKNOWN,
        target: [X, X],
    };

    fn sample(&mut self, part: &Register, nets: &BTreeMap<u32, PulseLevel>, now: u64) {
        // Normalize the active clock transition to low -> high, including
        // ambiguous edges. State is the stored bit, not the lagging Q net.
        let (clock, bit) = match part.inputs {
            Inputs::D(net) => (nets[&part.clock], self.first.at(nets[&net], now)),
            Inputs::Jk { j, k } => {
                let j = self.first.at(nets[&j], now);
                let k = self.second.at(nets[&k], now);
                (inverted(nets[&part.clock]), jk_next(self.target[0], j, k))
            }
        };
        // TI SDLS119, SCLS094F and SDLS073. Both direct inputs
        // asserted drive both outputs high. Simultaneous release has
        // no guaranteed stored value.
        self.target = match (nets[&part.preset], nets[&part.clear]) {
            (Low, Low) => [High, High],
            (Low, High) => [High, Low],
            (High, Low) => [Low, High],
            (High, High) if self.target != [High, High] => match (self.clock, clock) {
                _ if now == 0 => self.target,
                (Low, High) => [bit, inverted(bit)],
                (Low | X | Z, High | X | Z) if clock != self.clock => {
                    if matches!(part.inputs, Inputs::Jk { .. }) && bit == self.target[0] {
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

impl Schedule {
    pub(super) fn settle_registers(
        &mut self,
        circuit: &Circuit<'_>,
        now: u64,
        end: u64,
    ) -> Result<(), String> {
        if circuit.registers.is_empty() {
            return Ok(());
        }
        for _ in 0..=2 * circuit.registers.len() {
            // Every stage observes the same snapshot, including on an
            // ideal shift register. Only publish outputs after sampling.
            for (part, memory) in circuit.registers.iter().zip(&mut self.memory) {
                memory.sample(part, &self.state, now);
            }
            let mut changed = false;
            for (index, part) in circuit.registers.iter().enumerate() {
                let delay = if now == 0 {
                    Delay::default()
                } else {
                    part.delay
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
            "Digital flip-flop feedback did not settle at {now} ps"
        ))
    }
}
