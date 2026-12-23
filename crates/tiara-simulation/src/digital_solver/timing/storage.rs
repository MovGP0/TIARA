//! Positive-edge storage. Keep logical state separate from the delayed
//! output pins. A short pulse can be cancelled on one output but not the other.
use super::{BTreeMap, Circuit, Delay, High, Low, PulseLevel, Schedule, X, Z};
use tiara_circuit::schematic_file::digital::DFlipFlop;

pub(super) struct Register {
    pub data: u32,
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
pub(super) struct Memory {
    clock: PulseLevel,
    data: PulseLevel,
    data_changed_at: u64,
    target: [PulseLevel; 2],
}

impl Memory {
    pub const UNKNOWN: Self = Self {
        clock: X,
        data: X,
        data_changed_at: 0,
        target: [X, X],
    };

    // TI SDLS119 and SCLS094F function tables. Both direct inputs asserted drive both
    // outputs high. Simultaneous release has no guaranteed stored value.
    fn sample(&mut self, part: &Register, nets: &BTreeMap<u32, PulseLevel>, now: u64) {
        let clock = nets[&part.clock];
        let data = nets[&part.data];
        // A derived clock can rise in a later settling round at the
        // same tick. Remember that D moved even if it has since returned.
        if self.data != data {
            self.data_changed_at = now;
            self.data = data;
        }
        self.target = match (nets[&part.preset], nets[&part.clear]) {
            (Low, Low) => [High, High],
            (Low, High) => [High, Low],
            (High, Low) => [Low, High],
            (High, High) if self.target != [High, High] => match (self.clock, clock) {
                _ if now == 0 => self.target,
                // Simultaneous data and clock changes have no established
                // order. Do not invent a setup window or sample new data.
                (Low, High) if self.data_changed_at != now => match data {
                    High => [High, Low],
                    Low => [Low, High],
                    X | Z => [X, X],
                },
                (Low | X | Z, High | X | Z) if clock != self.clock => [X, X],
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
