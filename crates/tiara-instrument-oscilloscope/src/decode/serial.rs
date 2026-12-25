use super::{Bus, Decoded, Parity, Slope};

#[derive(Debug, Clone, Default)]
pub(super) struct Serial {
    start: Option<f64>,
    last_clock: Option<f64>,
    bits: u8,
    word: u32,
    address: Option<bool>,
    check_error: bool,
    framing: bool,
}

impl Serial {
    fn push(&mut self, high: bool, lsb: bool) {
        if lsb {
            self.word |= u32::from(high) << self.bits;
        } else {
            self.word = (self.word << 1) | u32::from(high);
        }
        self.bits += 1;
    }

    fn i2c(
        &mut self,
        clock: super::Input,
        data: super::Input,
        prior: &[f64; 4],
        row: &[f64; 4],
        now: f64,
    ) -> Option<Decoded> {
        if clock.value(prior) && clock.value(row) && data.value(prior) != data.value(row) {
            self.word = 0;
            self.bits = 0;
            self.start = None;
            let kind = if data.value(row) {
                self.address.take()?;
                "Stop"
            } else if self.address.replace(true).is_some() {
                "Restart"
            } else {
                "Start"
            };
            return Some(Decoded::new(now, now, kind, None));
        }
        let address = self.address?;
        if !clock.edge(prior, row, Slope::Rising) {
            return None;
        }
        if self.bits < 8 {
            self.start.get_or_insert(now);
            self.push(data.value(row), false);
            return None;
        }
        let word = std::mem::take(&mut self.word);
        self.bits = 0;
        let kind = if address {
            if word & 1 == 1 { "Read" } else { "Write" }
        } else {
            "Data"
        };
        self.address = Some(false);
        let mut out = Decoded::new(self.start.take()?, now, kind, (!address).then_some(word));
        out.id = address.then_some(word >> 1);
        out.ack = Some(!data.value(row));
        Some(out)
    }
    pub(super) fn step(
        &mut self,
        bus: Bus,
        prior: &[f64; 4],
        row: &[f64; 4],
        now: f64,
        dt: f64,
    ) -> Option<Decoded> {
        match bus {
            Bus::I2c { clock, data } => self.i2c(clock, data, prior, row, now),
            Bus::Spi {
                clock,
                data,
                select,
                active_low,
                idle,
                edge,
                width,
                lsb,
            } => {
                if select.is_some_and(|cs| cs.value(row) == active_low) {
                    *self = Self::default();
                    return None;
                }
                if !clock.edge(prior, row, edge) {
                    return None;
                }
                if select.is_none() && self.last_clock.is_some_and(|t| now - t >= idle * 1e12) {
                    *self = Self::default();
                }
                self.last_clock = Some(now);
                self.start.get_or_insert(now);
                self.push(data.value(row), lsb);
                if self.bits != width {
                    return None;
                }
                let result = Decoded::new(self.start?, now, "SPI", Some(self.word));
                self.bits = 0;
                self.word = 0;
                self.start = None;
                Some(result)
            }
            Bus::Uart {
                input,
                inverted,
                baud,
                width,
                lsb,
                parity,
                stop,
                tx,
            } => {
                let high = input.value(row) ^ inverted;
                let bit = 1e12 / f64::from(baud);
                let Some(t) = self.start else {
                    if !high && (input.value(prior) ^ inverted) {
                        let start = now - dt / 2.0;
                        self.start = Some(start);
                        return Some(Decoded::new(start, now, "Start", None));
                    }
                    return None;
                };
                let elapsed = (now - t) / bit;
                if elapsed < 1.0 {
                    if elapsed >= 0.5 && high {
                        *self = Self::default();
                    }
                    return None;
                }
                if self.bits < width {
                    if elapsed >= f64::from(self.bits) + 1.5 {
                        self.push(high, lsb);
                    }
                    return None;
                }
                let parity_at = 1.5 + f64::from(width);
                if parity != Parity::None && self.bits == width {
                    if elapsed >= parity_at {
                        let odd = !self.word.count_ones().is_multiple_of(2);
                        self.check_error = (odd ^ high) != (parity == Parity::Odd);
                        self.bits += 1;
                    }
                    return None;
                }
                let in_stop = elapsed - (1.0 + f64::from(self.bits));
                if in_stop >= 0.5 && !high {
                    self.framing = true;
                }
                if in_stop < stop - 0.5 {
                    return None;
                }
                let mut out = Decoded::new(t, now, if tx { "TX" } else { "RX" }, Some(self.word));
                if self.framing {
                    out.error = Some("Framing");
                } else if self.check_error {
                    out.error = Some("Parity");
                }
                *self = Self::default();
                Some(out)
            }
            _ => None,
        }
    }
}
