//! Synchronous decade counter with asynchronous parallel inputs.
//! See Texas Instruments SDLS072, pp. 1–3, 5 and 8 (standard TTL).
use super::{BTreeMap, Circuit, Delay, High, Low, PulseLevel, Schedule, X};

#[cfg(test)]
mod tests;

pub(super) struct Counter {
    /// /CTEN, D/U, CLK, /LOAD, A, B, C, D
    pub inputs: [u32; 8],
    /// QA, QB, QC, QD, MAX/MIN, /RCO
    pub outputs: [Option<u32>; 6],
    pub ideal: bool,
}

impl Counter {
    pub fn terminals(&self) -> impl Iterator<Item = (&'static str, u32)> {
        ["/CTEN", "D/U", "CLK", "/LOAD", "A", "B", "C", "D"]
            .into_iter()
            .zip(self.inputs)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Inputs {
    inhibit: PulseLevel,
    down: PulseLevel,
    clock: PulseLevel,
    load: PulseLevel,
    data: [PulseLevel; 4],
}

impl Inputs {
    fn read(counter: &Counter, state: &BTreeMap<u32, PulseLevel>) -> Self {
        let [inhibit, down, clock, load, a, b, c, d] = counter.inputs.map(|net| state[&net]);
        let clock = if clock == super::Z { X } else { clock };
        Self {
            inhibit,
            down,
            clock,
            load,
            data: [a, b, c, d],
        }
    }

    fn preset(self) -> u16 {
        let mut codes = u16::MAX;
        for (input, ones) in self.data.into_iter().zip(ONES) {
            codes &= match input {
                Low => !ones,
                High => ones,
                _ => u16::MAX,
            };
        }
        codes
    }

    fn count(self, prior: u16) -> u16 {
        let mut next = if self.inhibit == Low { 0 } else { prior };
        if self.inhibit != High {
            if self.down != High {
                next |= advance(prior, UP);
            }
            if self.down != Low {
                next |= advance(prior, DOWN);
            }
        }
        next
    }
}

// Bit n of a set stands for the entire four-bit value n. Preserve
// correlations between bits until they reach an observable output.
const ONES: [u16; 4] = [0xaaaa, 0xcccc, 0xf0f0, 0xff00];
// The last six entries follow the state diagram for non-BCD presets.
// They do not have the same transitions as an arithmetic mod-10 counter.
const UP: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 11, 6, 13, 4, 15, 2];
const DOWN: [u8; 16] = [9, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14];

const fn advance(mut codes: u16, table: [u8; 16]) -> u16 {
    let mut next = 0;
    while codes != 0 {
        next |= 1 << table[codes.trailing_zeros() as usize];
        codes &= codes - 1;
    }
    next
}

const fn level(codes: u16, ones: u16) -> PulseLevel {
    if codes & ones == 0 {
        Low
    } else if codes & !ones == 0 {
        High
    } else {
        X
    }
}

fn terminal(codes: u16, down: PulseLevel) -> PulseLevel {
    // The '190 terminal decoder tests QA and QD when counting up.
    let max = level(codes, ONES[0] & ONES[3]);
    let min = level(codes, 1);
    match down {
        High => min,
        Low => max,
        _ if min == max => min,
        _ => X,
    }
}

#[derive(Clone, Copy)]
pub(super) struct State {
    // Separate sets for low/high clock. A low -> X -> high sequence
    // can transfer once, even when other inputs change during the X.
    low: u16,
    high: u16,
    last: Option<Inputs>,
    targets: [PulseLevel; 6],
    delays: [Delay; 6],
}

impl State {
    // Native 74190 and 74190 bus display recordings start at zero.
    // The initial clock level is sampled without introducing an edge.
    pub const START: Self = Self {
        low: 1,
        high: 1,
        last: None,
        targets: [Low, Low, Low, Low, X, X],
        delays: [Delay {
            rise_ps: 0,
            fall_ps: 0,
        }; 6],
    };

    fn sample(&mut self, input: Inputs, now: u64, ideal: bool) {
        let old = self.last.replace(input);
        if old == Some(input) {
            return;
        }
        let held = self.low | self.high;
        let (mut low, mut high) = match old {
            None => (held, held),
            Some(_) if now == 0 => (held, held),
            Some(last) if last.clock == input.clock => (self.low, self.high),
            Some(_) => (held, self.high | input.count(self.low)),
        };
        if input.load != High {
            let preset = input.preset();
            if input.load == Low {
                low = preset;
                high = preset;
            } else {
                low |= preset;
                high |= preset;
            }
        }
        self.low = if input.clock == High { 0 } else { low };
        self.high = if input.clock == Low { 0 } else { high };
        let codes = self.low | self.high;
        let [a, b, c, d] = ONES.map(|mask| level(codes, mask));
        let limit = terminal(codes, input.down);
        let ripple = match (input.inhibit, self.high, terminal(self.low, input.down)) {
            (High, _, _) | (_, _, Low) => High,
            (Low, 0, High) => Low,
            _ => X,
        };
        self.targets = [a, b, c, d, limit, ripple];
        if now != 0
            && !ideal
            && let Some(previous) = old
        {
            self.delays = propagation(previous, input);
        }
    }
}

const fn ns(rise: u64, fall: u64) -> Delay {
    Delay {
        rise_ps: rise * 1000,
        fall_ps: fall * 1000,
    }
}

// Typical 5 V, 25 C, 15 pF / 400 ohm propagation paths from SDLS072 p. 8.
// The table gives no separate load-to-terminal delay. Use the Q path
// for asynchronous changes, and the clock path for carry gating.
fn propagation(before: Inputs, after: Inputs) -> [Delay; 6] {
    let q = if after.load == High {
        ns(16, 24)
    } else if before.load == after.load {
        ns(14, 35)
    } else {
        ns(22, 33)
    };
    let direction = before.down != after.down;
    let limit = if direction {
        ns(21, 22)
    } else if after.load != High {
        q
    } else {
        ns(28, 37)
    };
    let carry = if direction {
        ns(30, 30)
    } else if before.clock != after.clock || before.inhibit != after.inhibit {
        ns(13, 16)
    } else {
        limit
    };
    [q, q, q, q, limit, carry]
}

impl Schedule<'_> {
    pub(super) fn sample_counters(&mut self, circuit: &Circuit<'_>, now: u64) {
        for (part, memory) in circuit.counters.iter().zip(&mut self.counters) {
            memory.sample(Inputs::read(part, &self.state), now, part.ideal);
        }
    }

    pub(super) fn drive_counters(&mut self, circuit: &Circuit<'_>, now: u64, end: u64) -> bool {
        let mut changed = false;
        for (i, part) in circuit.counters.iter().enumerate() {
            let memory = self.counters[i];
            for ((net, level), delay) in part
                .outputs
                .into_iter()
                .zip(memory.targets)
                .zip(memory.delays)
            {
                if let Some(net) = net {
                    changed |= self.drive(circuit, now, end, net, level, delay);
                }
            }
        }
        changed
    }
}
