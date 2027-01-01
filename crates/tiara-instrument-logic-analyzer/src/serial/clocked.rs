use super::{Alignment, Event, Protocol, Transition, binary, edge, level};
use super::{SerialError, SerialEventKind};
use std::collections::BTreeSet;

fn word(data: &[Transition], ticks: &[u64], lsb: bool) -> Result<i64, SerialError> {
    let mut value = 0;
    for (i, &tick) in ticks.iter().enumerate() {
        let bit = i64::from(binary(level(data, tick))?);
        value = if lsb {
            value | (bit << i)
        } else {
            (value << 1) | bit
        };
    }
    Ok(value)
}

fn ticks(a: &[Transition], b: &[Transition]) -> BTreeSet<u64> {
    a.iter()
        .chain(b)
        .map(|t| t.at_ps)
        .filter(|at| *at > 0)
        .collect()
}

pub(super) fn i2c(clock: &[Transition], data: &[Transition], limit: u64, out: &mut Vec<Event>) {
    let mut active = false;
    let mut address = false;
    let mut samples = Vec::new();
    let mut start = 0;
    for at in ticks(clock, data) {
        let scl = binary(level(clock, at));
        let sda = binary(level(data, at));
        let before = binary(level(clock, at - 1));
        let prior = binary(level(data, at - 1));
        if let Err(reason) = scl.and(sda) {
            if active {
                let mut event = Event::new(
                    SerialEventKind::I2c,
                    samples.first().copied().unwrap_or(at),
                    at,
                );
                event.fail(reason);
                out.push(event);
                active = false;
                samples.clear();
            }
            continue;
        }
        if before == Ok(true) && scl == Ok(true) && prior.is_ok() && prior != sda {
            // The SCL rise preceding a repeated START or STOP isn't a data bit.
            if samples.len() > 1 {
                let mut event = Event::new(SerialEventKind::I2c, samples[0], at);
                event.fail(SerialError::PartialByte);
                out.push(event);
            }
            samples.clear();
            if sda == Ok(false) {
                out.push(Event::new(
                    if active {
                        SerialEventKind::Restart
                    } else {
                        SerialEventKind::Start
                    },
                    at,
                    at,
                ));
                active = true;
                address = true;
                start = at;
            } else if active {
                out.push(Event::new(SerialEventKind::Stop, at, at));
                active = false;
            }
        } else if active && before == Ok(false) && scl == Ok(true) {
            if samples.len() < 8 {
                samples.push(at);
                continue;
            }
            let mut event = Event::new(SerialEventKind::Data, samples[0], at);
            event.ack = Some(sda == Ok(false));
            match word(data, &samples, false) {
                Ok(v) if address => {
                    event.kind = if v & 1 == 0 {
                        SerialEventKind::Write
                    } else {
                        SerialEventKind::Read
                    };
                    event.id = u32::try_from(v >> 1).ok();
                }
                Ok(v) => event.value = Some(v),
                Err(reason) => event.fail(reason),
            }
            out.push(event);
            samples.clear();
            address = false;
        }
    }
    if active {
        let mut event = Event::new(SerialEventKind::I2c, start, limit);
        event.fail(SerialError::NoStop);
        out.push(event);
    }
}

pub(super) fn spi(
    bus: Protocol,
    clock: &[Transition],
    data: &[Transition],
    select: Option<&[Transition]>,
    name: SerialEventKind,
    limit: u64,
    out: &mut Vec<Event>,
) {
    let Protocol::Spi {
        width,
        lsb,
        falling,
        timeout_ps,
        active_low,
        ..
    } = bus
    else {
        return;
    };
    let mut samples = Vec::<u64>::new();
    let partial = |samples: &mut Vec<u64>, at, reason, out: &mut Vec<Event>| {
        if let Some(&first) = samples.first() {
            let mut event = Event::new(name, first, at);
            event.fail(reason);
            out.push(event);
            samples.clear();
        }
    };
    for at in ticks(clock, select.unwrap_or_default()) {
        if let Some(cs) = select {
            let state = binary(level(cs, at));
            if state != Ok(!active_low) {
                partial(
                    &mut samples,
                    at,
                    state.err().unwrap_or(SerialError::PartialWord),
                    out,
                );
                continue;
            }
        }
        if let Err(reason) = binary(level(clock, at)) {
            partial(&mut samples, at, reason, out);
            continue;
        }
        if binary(level(clock, at - 1)) != Ok(falling) || binary(level(clock, at)) != Ok(!falling) {
            continue;
        }
        if select.is_none()
            && let Some(&last) = samples.last()
            && at - last >= timeout_ps
        {
            partial(
                &mut samples,
                last + timeout_ps,
                SerialError::PartialWord,
                out,
            );
        }
        samples.push(at);
        if samples.len() == usize::from(width) {
            let mut event = Event::new(name, samples[0], at);
            match word(data, &samples, lsb) {
                Ok(v) => event.value = Some(v),
                Err(reason) => event.fail(reason),
            }
            out.push(event);
            samples.clear();
        }
    }
    if select.is_none()
        && let Some(&last) = samples.last()
        && last + timeout_ps <= limit
    {
        partial(
            &mut samples,
            last + timeout_ps,
            SerialError::PartialWord,
            out,
        );
    }
    partial(&mut samples, limit, SerialError::Truncated, out);
}

pub(super) fn audio(
    bus: Protocol,
    clock: &[Transition],
    ws: &[Transition],
    data: &[Transition],
    limit: u64,
    out: &mut Vec<Event>,
) {
    let Protocol::I2s {
        falling,
        width,
        alignment,
        ..
    } = bus
    else {
        return;
    };
    let samples = clock
        .windows(2)
        .filter(|p| edge(p, falling))
        .map(|p| p[1].at_ps)
        .collect::<Vec<_>>();
    let delay = usize::from(alignment == Alignment::I2s);
    // Initial WS has no boundary and may be the tail of a prior slot.
    for (i, transition) in ws.iter().enumerate().skip(1) {
        let at = transition.at_ps;
        let next = ws.get(i + 1);
        let end = next.map_or(limit, |e| e.at_ps);
        let mut event = Event::new(SerialEventKind::I2s, at, end);
        let Ok(right) = binary(transition.level) else {
            event.end_ps = at;
            event.error = binary(transition.level).err();
            out.push(event);
            continue;
        };
        if binary(ws[i - 1].level) != Ok(!right) {
            continue;
        }
        event.kind = if right {
            SerialEventKind::Right
        } else {
            SerialEventKind::Left
        };
        let first = samples.partition_point(|&t| t < at) + delay;
        let after = next.map_or(samples.len(), |_| {
            (samples.partition_point(|&t| t < end) + delay).min(samples.len())
        });
        let width = usize::from(width);
        let index = if alignment == Alignment::Right {
            after.saturating_sub(width)
        } else {
            first
        };
        let clock_start = clock.partition_point(|e| e.at_ps <= at);
        if let Err(reason) = binary(level(clock, at)) {
            event.fail(reason);
        } else if let Some(reason) = clock[clock_start..]
            .iter()
            .take_while(|e| e.at_ps < end)
            .find_map(|e| binary(e.level).err())
        {
            event.fail(reason);
        } else if first + width > after || (alignment == Alignment::Right && next.is_none()) {
            event.fail(if next.is_some() {
                SerialError::MissingClock
            } else {
                SerialError::Truncated
            });
        } else {
            let bits = &samples[index..index + width];
            if alignment != Alignment::Right {
                event.end_ps = bits[width - 1];
            }
            match word(data, bits, false) {
                Ok(raw) => {
                    let sign = 1_i64 << (width - 1);
                    event.value = Some((raw ^ sign) - sign);
                }
                Err(reason) => event.fail(reason),
            }
        }
        out.push(event);
    }
}
