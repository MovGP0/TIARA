//! Serial monitor UART framing on the digital solver's picosecond clock.
use serde::{Deserialize, Serialize};
use tiara_simulation::{
    digital_solver::timing::{PulseLevel, Transition},
    instrument::LAST_TICK,
};

#[cfg(test)]
mod tests;

pub(super) const MAX_BYTES: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Parity {
    None,
    Even,
    Odd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Format {
    pub baud: u32,
    pub data_bits: u8,
    pub stop_bits: u8,
    pub parity: Parity,
}

impl Format {
    pub(super) fn validate(self) -> Result<(), String> {
        if !(1..=100_000_000).contains(&self.baud) {
            return Err("UART baud rate must be between 1 and 100000000.".into());
        }
        if !(5..=8).contains(&self.data_bits) {
            return Err("UART requires 5 to 8 data bits.".into());
        }
        if !matches!(self.stop_bits, 1 | 2) {
            return Err("UART requires 1 or 2 stop bits.".into());
        }
        Ok(())
    }

    const fn parity_bit(self, byte: u8) -> Option<bool> {
        let even = byte.count_ones().is_multiple_of(2);
        match self.parity {
            Parity::None => None,
            Parity::Even => Some(!even),
            Parity::Odd => Some(even),
        }
    }

    // Round the whole interval once. Even a maximum-length 8E2 transmission
    // has fewer than 100,000 half bits so the numerator fits in u64.
    const fn ticks(self, halves: u64) -> u64 {
        let baud = self.baud as u64;
        (halves * 500_000_000_000 + baud / 2) / baud
    }

    fn word(self, byte: u8) -> Result<u16, String> {
        if u16::from(byte) >= 1_u16 << self.data_bits {
            return Err(format!(
                "Byte 0x{byte:02X} does not fit in {} UART data bits.",
                self.data_bits
            ));
        }
        // Bit zero is the low start bit. The data follows, LSB first.
        let mut word = u16::from(byte) << 1;
        let mut stop = 1 + self.data_bits;
        if let Some(bit) = self.parity_bit(byte) {
            word |= u16::from(bit) << stop;
            stop += 1;
        }
        Ok(word | (((1_u16 << self.stop_bits) - 1) << stop))
    }

    /// The caller's time zero follows a single idle bit. One idle frame
    /// after the final stop gives delayed outputs time to reach the receiver.
    pub(super) fn frames(
        self,
        messages: &[(u64, Vec<u8>)],
    ) -> Result<(Vec<Transition>, u64), String> {
        self.validate()?;
        if messages.len() > MAX_BYTES {
            return Err("Too many timed UART messages.".into());
        }
        let width = 1 + self.data_bits + u8::from(self.parity != Parity::None) + self.stop_bits;
        let mut edges = vec![Transition {
            at_ps: 0,
            level: PulseLevel::High,
        }];
        let mut count = 0;
        let mut anchor = 0;
        let mut halves = 0;
        let mut end = 0;
        for (start, bytes) in messages {
            if *start < end {
                return Err("Timed UART messages overlap or are out of order.".into());
            }
            if *start > LAST_TICK {
                return Err("UART start time exceeds the digital simulation range.".into());
            }
            if bytes.len() > MAX_BYTES - count {
                return Err(format!("UART transmission exceeds {MAX_BYTES} bytes."));
            }
            count += bytes.len();
            // Adjacent messages share a phase origin. Rounding each row's
            // duration separately could turn the next boundary into an overlap.
            if *start > end {
                anchor = *start;
                halves = 0;
            }
            let origin = anchor + self.ticks(2);
            for &byte in bytes {
                let word = self.word(byte)?;
                for bit in 0..width {
                    let level = if word & (1 << bit) == 0 {
                        PulseLevel::Low
                    } else {
                        PulseLevel::High
                    };
                    if edges.last().is_some_and(|last| last.level != level) {
                        edges.push(Transition {
                            at_ps: origin + self.ticks(halves),
                            level,
                        });
                    }
                    halves += 2;
                }
            }
            end = anchor + self.ticks(halves);
        }
        let end_ps = end + self.ticks(2) + self.ticks(2 * u64::from(width));
        if end_ps > LAST_TICK {
            return Err("UART end time exceeds the digital simulation range.".into());
        }
        Ok((edges, end_ps))
    }

    /// Synchronize independently to each falling start edge, allowing for
    /// propagation delay. Only the sampled RX waveform supplies received bytes.
    pub(super) fn decode(self, edges: &[Transition], end_ps: u64) -> Result<Vec<u8>, String> {
        self.receive(edges, end_ps, false)
    }

    /// Return the complete bytes in a growing acquisition. Replay the trace
    /// from zero on each call so a pending frame can complete on the next poll.
    pub(super) fn decode_available(
        self,
        edges: &[Transition],
        end_ps: u64,
    ) -> Result<Vec<u8>, String> {
        self.receive(edges, end_ps, true)
    }

    fn receive(self, edges: &[Transition], end_ps: u64, growing: bool) -> Result<Vec<u8>, String> {
        self.validate()?;
        check_trace(edges, end_ps)?;
        let mut bytes = Vec::new();
        let mut through = 0;
        for pair in edges.windows(2) {
            let start = pair[1].at_ps;
            if start <= through
                || pair[0].level != PulseLevel::High
                || pair[1].level != PulseLevel::Low
            {
                continue;
            }
            let (byte, last_sample) = match self.sample_frame(edges, start, end_ps) {
                Ok(frame) => frame,
                Err(FrameError::Truncated) if growing => break,
                Err(reason) => return Err(format!("{} at {start} ps.", reason.label())),
            };
            if bytes.len() == MAX_BYTES {
                return Err(format!("UART RX exceeds {MAX_BYTES} bytes."));
            }
            through = last_sample;
            bytes.push(byte);
        }
        Ok(bytes)
    }

    fn sample_frame(
        self,
        edges: &[Transition],
        start: u64,
        end_ps: u64,
    ) -> Result<(u8, u64), FrameError> {
        let mut through = start;
        let mut halves = 1;
        let mut sample = || {
            through = start + self.ticks(halves);
            halves += 2;
            if through > end_ps {
                return Err(FrameError::Truncated);
            }
            // Trace validation guarantees a level at time zero.
            let index = edges.partition_point(|edge| edge.at_ps <= through);
            Ok(edges[index - 1].level == PulseLevel::High)
        };
        if sample()? {
            return Err(FrameError::Start);
        }
        let mut byte = 0;
        for bit in 0..self.data_bits {
            byte |= u8::from(sample()?) << bit;
        }
        if let Some(expected) = self.parity_bit(byte)
            && sample()? != expected
        {
            return Err(FrameError::Parity);
        }
        for _ in 0..self.stop_bits {
            if !sample()? {
                return Err(FrameError::Stop);
            }
        }
        Ok((byte, through))
    }
}

#[derive(Clone, Copy)]
enum FrameError {
    Truncated,
    Start,
    Parity,
    Stop,
}

impl FrameError {
    const fn label(self) -> &'static str {
        match self {
            Self::Truncated => "Truncated UART frame",
            Self::Start => "UART framing error, invalid start bit",
            Self::Parity => "UART parity error",
            Self::Stop => "UART framing error, missing stop bit",
        }
    }
}

fn check_trace(edges: &[Transition], end_ps: u64) -> Result<(), String> {
    if end_ps > LAST_TICK || edges.first().is_none_or(|edge| edge.at_ps != 0) {
        return Err(
            "UART RX needs a digital trace starting at zero within the simulation range.".into(),
        );
    }
    let mut previous = None;
    for edge in edges {
        if edge.at_ps > end_ps || previous.is_some_and(|at| edge.at_ps <= at) {
            return Err("UART RX transitions must be in time order within the acquisition.".into());
        }
        let reason = match edge.level {
            PulseLevel::Low | PulseLevel::High => None,
            PulseLevel::DontCare => Some("unknown (X)"),
            PulseLevel::HighImpedance => Some("high impedance (Z)"),
        };
        if let Some(reason) = reason {
            return Err(format!(
                "UART RX encountered {reason} at {} ps.",
                edge.at_ps
            ));
        }
        previous = Some(edge.at_ps);
    }
    if edges[0].level != PulseLevel::High {
        return Err("UART framing error. RX must start idle high.".into());
    }
    Ok(())
}
