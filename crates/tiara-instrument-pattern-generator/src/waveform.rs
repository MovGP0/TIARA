//! One cycle on a quarter-bit timebase. Conversion to picoseconds happens
//! only after a repetition or trigger has placed the cycle in absolute time.
use crate::{Kind, Memory, Parity, Protocol, PulseLevel, Settings};
use PulseLevel::{High, HighImpedance as Z, Low};

pub struct Track {
    pub idle: PulseLevel,
    pub edges: Vec<(u32, PulseLevel)>,
}

impl Default for Track {
    fn default() -> Self {
        Self {
            idle: Z,
            edges: Vec::new(),
        }
    }
}

impl Track {
    fn set(&mut self, tick: u32, level: PulseLevel) {
        if self.edges.last().is_none_or(|&(_, old)| old != level) {
            self.edges.push((tick, level));
        }
    }
}

pub struct Cycle(pub [Track; 18]);

impl Cycle {
    pub(super) fn build(settings: &Settings) -> Self {
        let mut cycle = Self(std::array::from_fn(|_| Track::default()));
        let memory = &settings.memory;
        match settings.protocol {
            Protocol::Lanes => {
                for (i, lane) in settings.lanes.iter().enumerate().filter(|(_, l)| l.enabled) {
                    let mut state = 1;
                    for step in 0..settings.length {
                        cycle.0[i].set(step * 4, lane.level(i, step, &mut state));
                        if lane.kind == Kind::Clock {
                            cycle.0[i].set(step * 4 + 2, Low);
                        }
                    }
                }
            }
            Protocol::Rs232 {
                tx,
                data_bits,
                parity,
                stop_halves,
            } => {
                rs232(
                    &mut cycle.0[usize::from(tx)],
                    memory,
                    data_bits,
                    parity,
                    stop_halves,
                );
            }
            Protocol::Spi {
                clock,
                data,
                cs,
                cpol,
                cpha,
                cs_high,
                lsb_first,
                frame_bytes,
            } => {
                cycle.spi(
                    memory,
                    [clock, data, cs],
                    [cpol, cpha, cs_high, lsb_first],
                    frame_bytes,
                );
            }
            Protocol::I2c {
                clock,
                data,
                address,
                read,
            } => {
                cycle.i2c(memory, clock, data, address, read);
            }
            Protocol::Parallel {
                clock,
                phase,
                msb_first,
                mask,
                tri_state,
            } => {
                let clk = &mut cycle.0[16 + usize::from(clock)];
                clk.idle = Low;
                let delay = u32::from(phase / 90);
                for tick in 0..memory.count.div_ceil(2) * 4 {
                    clk.set(tick, ((tick + 4 - delay) % 4 < 2).into());
                }
                for step in 0..memory.count.div_ceil(2) {
                    let data =
                        u16::from_le_bytes([memory.byte(2 * step), memory.byte(2 * step + 1)]);
                    // The mask always reads the original word, starting at address zero.
                    let masked = mask.is_some_and(|bit| memory.word(step) & (1 << bit) != 0);
                    for index in 0..16 {
                        if settings.lanes[index].enabled {
                            let bit = if msb_first { 15 - index } else { index };
                            let state = if masked && tri_state & (1 << index) != 0 {
                                Z
                            } else {
                                (data & (1 << bit) != 0).into()
                            };
                            cycle.0[index].set(4 * step, state);
                        }
                    }
                }
            }
        }
        cycle
    }

    fn spi(&mut self, memory: &Memory, lines: [u8; 3], mode: [bool; 4], bytes: u8) {
        let [clock, data, cs] = lines.map(usize::from);
        let [cpol, cpha, cs_high, lsb_first] = mode;
        self.0[clock].idle = cpol.into();
        self.0[data].idle = Low;
        self.0[cs].idle = (!cs_high).into();
        let mut t = 0;
        let width = u32::from(bytes);
        for frame in 0..memory.count.div_ceil(width) {
            t += 2;
            self.0[cs].set(t, cs_high.into());
            for byte in 0..width {
                let value = memory.byte(frame * width + byte);
                for i in 0..8 {
                    let bit = if lsb_first { i } else { 7 - i };
                    self.0[data].set(
                        t + if cpha { 2 } else { 0 },
                        (value & (1 << bit) != 0).into(),
                    );
                    self.0[clock].set(t + 2, (!cpol).into());
                    self.0[clock].set(t + 4, cpol.into());
                    t += 4;
                }
            }
            self.0[cs].set(t + 2, (!cs_high).into());
            self.0[data].set(t + 2, Low);
            t += 6;
        }
    }

    fn i2c(&mut self, memory: &Memory, clock: u8, data: u8, address: Option<u8>, read: bool) {
        let clock = usize::from(clock);
        let data = usize::from(data);
        self.0[clock].idle = High;
        self.0[data].idle = High;
        self.0[data].set(2, Low); // START while SCL is high.
        let mut t = 4;
        let mut slot = |level| {
            self.0[clock].set(t, Low);
            self.0[data].set(t + 1, level);
            self.0[clock].set(t + 2, High);
            t += 4;
        };
        if let Some(address) = address {
            for bit in (0..7).rev() {
                slot((address & (1 << bit) != 0).into());
            }
            slot(read.into());
            slot(Z);
        }
        for index in 0..memory.count {
            for bit in (0..8).rev() {
                slot(if read {
                    Z
                } else {
                    (memory.byte(index) & (1 << bit) != 0).into()
                });
            }
            // Receiver owns ACK. For reads the master acknowledges all but the last byte.
            slot(if read && index + 1 < memory.count {
                Low
            } else {
                Z
            });
        }
        self.0[clock].set(t, Low);
        self.0[data].set(t + 1, Low);
        self.0[clock].set(t + 2, High);
        self.0[data].set(t + 3, High); // STOP.
    }
}

fn rs232(tx: &mut Track, memory: &Memory, bits: u8, parity: Parity, stop_halves: u8) {
    tx.idle = High;
    let mut t = 4;
    for index in 0..memory.count {
        tx.set(t, Low);
        t += 4;
        let value = memory.byte(index) & (u8::MAX >> (8 - bits));
        for bit in 0..bits {
            tx.set(t, (value & (1 << bit) != 0).into());
            t += 4;
        }
        if parity != Parity::None {
            let odd = value.count_ones() % 2 == 1;
            let high = match parity {
                Parity::Even => odd,
                Parity::Odd => !odd,
                Parity::Fixed1 => true,
                _ => false,
            };
            tx.set(t, high.into());
            t += 4;
        }
        tx.set(t, High);
        t += u32::from(stop_halves) * 2;
    }
}
