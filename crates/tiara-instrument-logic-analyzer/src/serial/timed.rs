use super::{Event, Parity, Protocol, Transition, binary, edge, level};
use super::{SerialError, SerialEventKind};

/// Round the total elapsed time, so fractional picoseconds per bit do not accumulate.
pub(super) const fn offset(baud: u32, hundredths: u64) -> u64 {
    (hundredths * 10_000_000_000 + baud as u64 / 2) / baud as u64
}

pub(super) struct Sampler<'a> {
    pub lane: &'a [Transition],
    pub baud: u32,
    pub limit: u64,
    pub event: Event,
}

impl Sampler<'_> {
    pub fn bit(&mut self, origin: u64, hundredths: u64) -> Result<bool, SerialError> {
        let at = origin + offset(self.baud, hundredths);
        self.event.end_ps = at.min(self.limit);
        if at > self.limit {
            return Err(SerialError::Truncated);
        }
        binary(level(self.lane, at))
    }

    fn character(
        &mut self,
        at: u64,
        width: u8,
        lsb: bool,
        inverted: bool,
        parity: Parity,
        stop_halves: u8,
    ) -> Result<u32, SerialError> {
        if self.bit(at, 50)? ^ inverted {
            return Err(SerialError::Framing);
        }
        let mut word = 0;
        for i in 0..width {
            let bit = self.bit(at, 150 + 100 * u64::from(i))? ^ inverted;
            word |= u32::from(bit) << if lsb { i } else { width - 1 - i };
        }
        let mut stop = 150 + u64::from(width) * 100;
        let mut bad_parity = false;
        if parity != Parity::None {
            let check = self.bit(at, stop)? ^ inverted;
            bad_parity = (!word.count_ones().is_multiple_of(2) ^ check) != (parity == Parity::Odd);
            stop += 100;
        }
        for half in 0..stop_halves - 1 {
            if !(self.bit(at, stop + 50 * u64::from(half))? ^ inverted) {
                return Err(SerialError::Framing);
            }
        }
        if bad_parity {
            return Err(SerialError::Parity);
        }
        Ok(word)
    }

    fn next_byte(&mut self, after: u64, before: u64) -> Result<u8, SerialError> {
        let i = self.lane.partition_point(|edge| edge.at_ps <= after);
        let Some(pair) = self.lane[i.saturating_sub(1)..]
            .windows(2)
            .take_while(|pair| pair[1].at_ps < before)
            .find(|pair| edge(pair, true) || binary(pair[1].level).is_err())
        else {
            self.event.end_ps = before.min(self.limit);
            return Err(SerialError::Truncated);
        };
        self.event.end_ps = pair[1].at_ps;
        binary(pair[1].level)?;
        self.character(pair[1].at_ps, 8, true, false, Parity::None, 2)
            .map(|v| v.to_le_bytes()[0])
    }
}

pub(super) fn uart(
    bus: Protocol,
    lane: &[Transition],
    name: SerialEventKind,
    limit: u64,
    out: &mut Vec<Event>,
) {
    let Protocol::Uart {
        baud,
        width,
        lsb,
        inverted,
        parity,
        stop_halves,
        ..
    } = bus
    else {
        return;
    };
    let mut through = 0;
    for pair in lane.windows(2) {
        let at = pair[1].at_ps;
        if at <= through || !edge(pair, !inverted) {
            continue;
        }
        let mut reader = Sampler {
            lane,
            baud,
            limit,
            event: Event::new(name, at, at),
        };
        match reader.character(at, width, lsb, inverted, parity, stop_halves) {
            Ok(value) => reader.event.value = Some(i64::from(value)),
            Err(reason) => reader.event.fail(reason),
        }
        through = reader.event.end_ps;
        out.push(reader.event);
    }
}

fn response(
    reader: &mut Sampler<'_>,
    before: u64,
    length: u8,
    enhanced: bool,
) -> Result<(), SerialError> {
    let pid = reader.next_byte(reader.event.end_ps, before)?;
    let id = pid & 63;
    let p0 = (id ^ (id >> 1) ^ (id >> 2) ^ (id >> 4)) & 1;
    let p1 = (!(id >> 1) ^ (id >> 3) ^ (id >> 4) ^ (id >> 5)) & 1;
    if pid >> 6 != p0 | (p1 << 1) {
        return Err(SerialError::IdentifierParity);
    }
    reader.event.id = Some(u32::from(id));
    // Diagnostic IDs 60 and 61 always use the classic checksum.
    let mut sum = if enhanced && !matches!(id, 60 | 61) {
        pid
    } else {
        0
    };
    for _ in 0..length {
        let byte = reader.next_byte(reader.event.end_ps, before)?;
        reader.event.bytes.push(byte);
        let (low, carry) = sum.overflowing_add(byte);
        sum = low + u8::from(carry);
    }
    let check = reader.next_byte(reader.event.end_ps, before)?;
    reader.event.checksum = Some(check);
    if check != !sum {
        return Err(SerialError::Checksum);
    }
    Ok(())
}

pub(super) fn lin(
    lane: &[Transition],
    baud: u32,
    length: u8,
    enhanced: bool,
    limit: u64,
    out: &mut Vec<Event>,
) {
    let mut breaks = lane
        .windows(3)
        .filter(|p| {
            edge(p, true) && edge(&p[1..], false) && p[2].at_ps - p[1].at_ps >= offset(baud, 1300)
        })
        .peekable();
    while let Some(p) = breaks.next() {
        let start = p[1].at_ps;
        let release = p[2].at_ps;
        let before = breaks.peek().map_or(limit + 1, |b| b[1].at_ps);
        let mut reader = Sampler {
            lane,
            baud,
            limit,
            event: Event::new(SerialEventKind::Sync, start, release),
        };
        // LIN 2.2A §2.3.2. A complete header has 34 nominal bit times,
        // with 40% overhead. Allow an idle line until that deadline.
        let deadline = start + offset(baud, 4760);
        match reader.next_byte(release, before.min(deadline)) {
            Ok(0x55) => {
                reader.event.value = Some(0x55);
                let end = reader.event.end_ps;
                out.push(reader.event);
                reader.event = Event::new(SerialEventKind::Lin, start, end);
                if let Err(reason) = response(&mut reader, before, length, enhanced) {
                    reader.event.fail(reason);
                }
            }
            Err(SerialError::Truncated) if reader.event.end_ps < deadline && before > limit => {
                reader.event.fail(SerialError::Truncated);
            }
            Err(reason @ (SerialError::Unknown | SerialError::HighImpedance)) => {
                reader.event.fail(reason);
            }
            _ => reader.event.fail(SerialError::MissingSync),
        }
        out.push(reader.event);
    }
}
