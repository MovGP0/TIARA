use super::Decoded;

#[derive(Debug, Clone, Default)]
pub(super) struct Can {
    start: Option<f64>,
    next: f64,
    bits: Vec<bool>,
    remaining: Option<usize>,
    prior: bool,
    run: u8,
    trailer: u8,
    ack: bool,
    intermission: Option<f64>,
    overload: Option<f64>,
}

impl Can {
    fn number(&self, start: usize, count: usize) -> u32 {
        self.bits[start..start + count]
            .iter()
            .fold(0, |v, &bit| (v << 1) | u32::from(bit))
    }

    fn header(&self) -> (bool, usize, bool) {
        let ext = self.bits[13];
        let offset = if ext { 20 } else { 0 };
        (ext, 19 + offset, self.bits[12 + offset])
    }

    fn invalid(&mut self, now: f64, reason: &'static str) -> Decoded {
        let mut out = Decoded::new(self.start.unwrap_or(now), now, "CAN", None);
        out.error = Some(reason);
        *self = Self::default();
        out
    }

    fn done(&mut self, now: f64) -> Decoded {
        let (ext, offset, remote) = self.header();
        let data_end = self.bits.len() - 15;
        let mut crc = 0_u32;
        // Classical CAN CRC-15 covers the de-stuffed SOF through data.
        for &bit in &self.bits[..data_end] {
            let feedback = bit ^ (crc & 0x4000 != 0);
            crc = (crc << 1) & 0x7fff;
            if feedback {
                crc ^= 0x4599;
            }
        }
        let mut out = Decoded::new(
            self.start.unwrap_or(now),
            now,
            if remote { "Remote" } else { "CAN" },
            None,
        );
        let id = self.number(1, 11);
        out.id = Some(if ext {
            (id << 18) | self.number(14, 18)
        } else {
            id
        });
        out.extended = ext;
        out.ack = Some(self.ack);
        if crc != self.number(data_end, 15) {
            out.error = Some("CRC");
        }
        for at in (offset..data_end).step_by(8) {
            let byte = self.number(at, 8);
            out.bytes.push(byte.to_le_bytes()[0]);
            if out.bytes.len() <= 4 {
                out.value = Some((out.value.unwrap_or(0) << 8) | byte);
            }
        }
        *self = Self {
            intermission: Some(now),
            ..Self::default()
        };
        out
    }

    pub(super) fn sample(
        &mut self,
        [before, high]: [bool; 2],
        now: f64,
        dt: f64,
        bit: f64,
        position: f64,
    ) -> Option<Decoded> {
        if self.start.is_none() {
            if let Some(t) = self.overload {
                if high {
                    self.overload = None;
                } else if now - t >= 5.5 * bit {
                    *self = Self::default();
                    return Some(Decoded::new(t, now, "Overload", None));
                }
                return None;
            }
            if !before || high {
                return None;
            }
            let edge = now - dt / 2.0;
            if self
                .intermission
                .take()
                .is_some_and(|t| edge - t < 2.5 * bit)
            {
                self.overload = Some(edge);
                return None;
            }
            self.start = Some(edge);
            self.next = bit.mul_add(position, edge);
            return Some(Decoded::new(edge, now, "Start", None));
        }
        if now < self.next {
            return None;
        }
        self.next += bit;
        if self.run == 5 {
            if self.prior == high {
                return Some(self.invalid(now, "Stuff"));
            }
            self.prior = high;
            self.run = 1;
            return None;
        }
        if self.remaining == Some(0) {
            if self.trailer == 1 {
                self.ack = !high;
            } else if !high {
                return Some(self.invalid(now, "Framing"));
            }
            self.trailer += 1;
            return (self.trailer == 10).then(|| self.done(now));
        }
        self.run = if self.prior == high { self.run + 1 } else { 1 };
        self.prior = high;
        self.bits.push(high);
        if let Some(left) = self.remaining.as_mut() {
            *left -= 1;
        } else if self.bits.len() >= 19 && (!self.bits[13] || self.bits.len() >= 39) {
            let (extended, offset, remote) = self.header();
            if self.bits.len() == offset {
                let dlc = self.number(offset - 4, 4);
                if dlc > 8
                    || self.bits[offset - 5]
                    || (extended && (!self.bits[12] || self.bits[33]))
                {
                    return Some(self.invalid(now, "Framing"));
                }
                self.remaining = Some(15 + if remote { 0 } else { dlc as usize * 8 });
            }
        }
        None
    }
}
