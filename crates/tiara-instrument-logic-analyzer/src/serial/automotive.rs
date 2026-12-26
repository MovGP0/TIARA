use super::{
    Event, Transition, binary, edge,
    timed::{Sampler, offset},
};
use tiara_simulation::instrument::can::Receiver;

fn frame(reader: &mut Sampler<'_>, sample_percent: u8) -> Result<(), &'static str> {
    let mut receiver = Receiver::default();
    let mut t = u64::from(sample_percent);
    loop {
        let bit = reader.bit(reader.event.start_ps, t)?;
        if t < 100 && bit {
            return Err("Framing");
        }
        if let Some(frame) = receiver.push(bit)? {
            reader.event.kind = match (frame.remote, frame.extended) {
                (true, true) => "Remote extended",
                (true, false) => "Remote",
                (false, true) => "CAN extended",
                (false, false) => "CAN",
            };
            reader.event.id = Some(frame.id);
            reader.event.ack = Some(frame.ack);
            reader.event.value = frame.data().map(i64::from);
            reader.event.bytes = frame.bytes;
            reader.event.error = frame.error;
            return Ok(());
        }
        t += 100;
    }
}

pub(super) fn can(
    lane: &[Transition],
    baud: u32,
    sample_percent: u8,
    limit: u64,
    out: &mut Vec<Event>,
) {
    let mut through = 0;
    for pair in lane.windows(2) {
        let at = pair[1].at_ps;
        // A new SOF after an error needs a recessive idle interval.
        if at <= through
            || !edge(pair, true)
            || through > 0 && at - pair[0].at_ps < offset(baud, 1000)
        {
            continue;
        }
        let mut reader = Sampler {
            lane,
            baud,
            limit,
            event: Event::new("CAN", at, at),
        };
        if let Err(reason) = frame(&mut reader, sample_percent) {
            reader.event.fail(reason);
        }
        through = reader.event.end_ps;
        out.push(reader.event);
    }
}

// FlexRay Protocol Specification v2.1A §§3.2, 4.5.
// https://www.plus.ac.at/wp-content/uploads/2021/02/FlexRayCommunicationSystem.pdf
fn crc(bits: impl Iterator<Item = bool>, width: u32, initial: u32, polynomial: u32) -> u32 {
    bits.fold(initial, |v, bit| {
        let apply = bit ^ (v & (1 << (width - 1)) != 0);
        ((v << 1) & ((1 << width) - 1)) ^ if apply { polynomial } else { 0 }
    })
}

fn flex_byte(reader: &mut Sampler<'_>, at: u64) -> Result<u8, &'static str> {
    if !reader.bit(at, 50)? || reader.bit(at, 150)? {
        return Err("Clock / byte start");
    }
    let mut byte = 0;
    for i in 0..8 {
        byte = (byte << 1) | u8::from(reader.bit(at, 250 + 100 * i)?);
    }
    Ok(byte)
}

fn flex_frame(reader: &mut Sampler<'_>, release: u64, channel_b: bool) -> Result<(), &'static str> {
    let bit = offset(reader.baud, 100);
    if !reader.bit(release, 50)? {
        return Err("Clock / frame start");
    }
    let mut at = release + bit;
    let mut bytes = Vec::new();
    for _ in 0..5 {
        bytes.push(flex_byte(reader, at)?);
        at += 10 * bit;
    }
    let h = bytes
        .iter()
        .fold(0_u64, |acc, &b| (acc << 8) | u64::from(b));
    let id = u32::try_from((h >> 24) & 0x7ff).map_err(|_| "Header")?;
    let payload = (h >> 17) & 127;
    let header_crc = crc((17..37).rev().map(|n| h & (1 << n) != 0), 11, 0x1a, 0x385);
    if id == 0
        || bytes[0] & 0x80 != 0
        || bytes[0] & 0x18 == 0x08
        || u64::from(header_crc) != (h >> 6) & 0x7ff
    {
        return Err("Header");
    }
    reader.event.id = Some(id);
    reader.event.cycle = Some(bytes[4] & 63);
    for _ in 0..2 * payload {
        bytes.push(flex_byte(reader, at)?);
        at += 10 * bit;
    }
    reader.event.bytes.extend_from_slice(&bytes[5..]);
    let initial = if channel_b { 0xab_cdef } else { 0xfe_dcba };
    let bits = bytes
        .iter()
        .flat_map(|&byte| (0..8).rev().map(move |i| byte & (1 << i) != 0));
    let expected = crc(bits, 24, initial, 0x5d_6dcb);
    let mut received = 0;
    for _ in 0..3 {
        received = (received << 8) | u32::from(flex_byte(reader, at)?);
        at += 10 * bit;
    }
    if reader.bit(at, 50)? || !reader.bit(at, 150)? {
        return Err("Frame end");
    }
    if expected != received {
        return Err("CRC");
    }
    Ok(())
}

pub(super) fn flexray(
    lane: &[Transition],
    baud: u32,
    channel_b: bool,
    limit: u64,
    out: &mut Vec<Event>,
) {
    let mut through = 0;
    let bit = offset(baud, 100);
    for (i, pair) in lane.windows(2).enumerate() {
        let start = pair[1].at_ps;
        if start <= through || !edge(pair, true) || through > 0 && start - pair[0].at_ps < 11 * bit
        {
            continue;
        }
        let mut event = Event::new(
            if channel_b { "FlexRay B" } else { "FlexRay A" },
            start,
            limit,
        );
        let Some(release) = lane.get(i + 2) else {
            event.fail("Truncated");
            out.push(event);
            break;
        };
        let duration = release.at_ps - start;
        event.end_ps = release.at_ps;
        if let Err(reason) = binary(release.level) {
            event.fail(reason);
        } else if (29 * bit..=45 * bit).contains(&duration) {
            event.kind = "CAS/MTS";
        } else if !(bit..=15 * bit).contains(&duration) {
            event.fail("Clock / start sequence");
        } else {
            let mut reader = Sampler {
                lane,
                baud,
                limit,
                event,
            };
            if let Err(reason) = flex_frame(&mut reader, release.at_ps, channel_b) {
                reader.event.fail(reason);
            }
            event = reader.event;
        }
        through = event.end_ps;
        out.push(event);
    }
}
