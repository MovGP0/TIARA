//! Classical CAN de-stuffing and frame checks shared by digital and analog instruments.
//! Feed one sampled bit at a time, including SOF and the final EOF bit.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Framing,
    Stuff,
    Crc,
}

impl DecodeError {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Framing => "Framing",
            Self::Stuff => "Stuff",
            Self::Crc => "CRC",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub id: u32,
    pub extended: bool,
    pub remote: bool,
    pub bytes: Vec<u8>,
    pub ack: bool,
    pub error: Option<DecodeError>,
}

impl Frame {
    /// Up to four leading bytes in wire order, matching the scope's data trigger.
    #[must_use]
    pub fn data(&self) -> Option<u32> {
        self.bytes
            .iter()
            .take(4)
            .copied()
            .map(u32::from)
            .reduce(|word, b| (word << 8) | b)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Receiver {
    bits: Vec<bool>,
    remaining: Option<usize>,
    prior: bool,
    run: u8,
    trailer: u8,
    ack: bool,
}

impl Receiver {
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

    fn done(&self) -> Frame {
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

        let id = self.number(1, 11);
        Frame {
            id: if ext {
                (id << 18) | self.number(14, 18)
            } else {
                id
            },
            extended: ext,
            remote,
            ack: self.ack,
            error: (crc != self.number(data_end, 15)).then_some(DecodeError::Crc),
            bytes: (offset..data_end)
                .step_by(8)
                .map(|at| self.number(at, 8).to_le_bytes()[0])
                .collect(),
        }
    }

    /// Returns a frame at EOF. Use a fresh receiver at each start of frame.
    ///
    /// # Errors
    /// Invalid bit stuffing, header or delimiter.
    pub fn push(&mut self, high: bool) -> Result<Option<Frame>, DecodeError> {
        if self.trailer >= 10 || (self.bits.is_empty() && high) {
            return Err(DecodeError::Framing);
        }
        if self.run == 5 {
            if self.prior == high {
                return Err(DecodeError::Stuff);
            }
            self.prior = high;
            self.run = 1;
            return Ok(None);
        }
        if self.remaining == Some(0) {
            if self.trailer == 1 {
                self.ack = !high;
            } else if !high {
                return Err(DecodeError::Framing);
            }
            self.trailer += 1;
            return Ok((self.trailer == 10).then(|| self.done()));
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
                    return Err(DecodeError::Framing);
                }
                self.remaining = Some(15 + if remote { 0 } else { dlc as usize * 8 });
            }
        }
        Ok(None)
    }
}
