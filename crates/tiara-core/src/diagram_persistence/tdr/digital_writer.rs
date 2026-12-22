use std::collections::BTreeSet;
use std::io;
use std::mem::size_of;

use crate::diagram_axis::AxisRange;

use super::digital_bus::check_width;
use super::encoding::{OwnedRecord, provider_list, provider_root, short_text, signal_base};
use super::{
    BUS_SIGNAL, BUS_TRACE, DIGITAL_SIGNAL, DIGITAL_TRACE, DigitalBusTransition, DigitalState,
    DigitalTransition, NewSampleProvider, ObjectKind, PROVIDER_DATA, Signals, check_digital_time,
    invalid,
};

const DIGITAL_MODE: u8 = 10;
const DIGITAL_SHAPE: u8 = 2;

#[derive(Debug, Clone, Copy)]
pub struct NewDigitalChannel<'a> {
    pub name: &'a str,
    pub signal_id: u16,
    pub samples: NewDigitalSamples<'a>,
}

#[derive(Debug, Clone, Copy)]
pub enum NewDigitalSamples<'a> {
    Scalar(&'a [DigitalTransition]),
    Bus {
        /// Name of the member at each state position in a transition.
        members: &'a [String],
        /// Native comma-separated selector in the installation's legacy encoding.
        selector: &'a [u8],
        transitions: &'a [DigitalBusTransition],
    },
}

/// Encodes independent scalar and bus transition streams in a native provider.
///
/// # Errors
/// Rejects invalid IDs, text, member widths, state codes and timestamps.
pub fn new_digital_provider(
    id: u32,
    channels: &[NewDigitalChannel<'_>],
) -> io::Result<NewSampleProvider> {
    let signal_count = channels.len();
    let mut records = vec![
        provider_root(id)?,
        provider_list(signal_count, DIGITAL_MODE)?,
    ];
    let mut traces = Vec::with_capacity(signal_count);
    let mut ids = BTreeSet::new();
    for (index, channel) in channels.iter().enumerate() {
        if !ids.insert(channel.signal_id) {
            return Err(invalid(format!(
                "Duplicate TDR signal ID {}.",
                channel.signal_id
            )));
        }
        let (definition, trace) = channel_records(channel, index)?;
        records.push(definition);
        traces.push(trace);
    }
    let mut payload = u32::try_from(signal_count)
        .map_err(invalid)?
        .to_le_bytes()
        .to_vec();
    // FUN_01CB20B0 writes the registered list and then its individual traces.
    payload.extend(20_u32.to_le_bytes());
    payload.extend(u32::from(DIGITAL_MODE).to_le_bytes());
    records.push(OwnedRecord {
        tag: PROVIDER_DATA,
        revision: 0x10,
        payload,
    });
    records.extend(traces);
    Ok(NewSampleProvider {
        kind: ObjectKind::Provider {
            id,
            signals: Signals::Digital,
            signal_count,
        },
        records,
    })
}

fn channel_records(
    channel: &NewDigitalChannel<'_>,
    index: usize,
) -> io::Result<(OwnedRecord, OwnedRecord)> {
    match channel.samples {
        NewDigitalSamples::Scalar(events) => scalar_records(channel, index, events),
        NewDigitalSamples::Bus {
            members,
            selector,
            transitions,
        } => bus_records(channel, index, members, selector, transitions),
    }
}

// FUN_01cb16c0 writes a four-byte count followed by unpadded nine-byte events.
fn scalar_records(
    channel: &NewDigitalChannel<'_>,
    index: usize,
    events: &[DigitalTransition],
) -> io::Result<(OwnedRecord, OwnedRecord)> {
    let extent = events
        .first()
        .zip(events.last())
        .map(|(first, last)| AxisRange::new(first.time, last.time));
    let definition = channel_base(channel, index, extent, events.len())?;
    let mut trace = trace_payload(events.len(), None)?;
    let mut previous = f64::NEG_INFINITY;
    for event in events {
        check_digital_time(event.time, &mut previous, index)?;
        trace.extend(event.time.to_le_bytes());
        trace.push(state_code(event.state)?);
    }
    Ok((
        OwnedRecord {
            tag: DIGITAL_SIGNAL,
            revision: 0x12,
            payload: definition,
        },
        OwnedRecord {
            tag: DIGITAL_TRACE,
            revision: 0x10,
            payload: trace,
        },
    ))
}

fn bus_records(
    channel: &NewDigitalChannel<'_>,
    index: usize,
    members: &[String],
    selector: &[u8],
    events: &[DigitalBusTransition],
) -> io::Result<(OwnedRecord, OwnedRecord)> {
    let width = members.len();
    check_width(width)?;
    let extent = events
        .first()
        .zip(events.last())
        .map(|(first, last)| AxisRange::new(first.time, last.time));
    let mut definition = channel_base(channel, index, extent, events.len())?;
    definition.extend(short_text(selector)?);
    definition.push(0);
    definition.extend(u32::try_from(width).map_err(invalid)?.to_le_bytes());
    for (position, name) in members.iter().enumerate() {
        // FUN_01CCA160 uses these inline definitions for names and
        // state positions. Only the bus has a provider trace entry.
        definition.extend(signal_base(
            name,
            None,
            DIGITAL_SHAPE,
            0,
            u16::try_from(position).map_err(invalid)?,
        )?);
        definition.extend(0_u32.to_le_bytes());
    }
    let mut trace = trace_payload(events.len(), Some(width))?;
    let mut previous = f64::NEG_INFINITY;
    for event in events {
        check_digital_time(event.time, &mut previous, index)?;
        if event.states.len() != width {
            return Err(invalid(format!(
                "TDR digital channel {index} has {} states for {width} bus members.",
                event.states.len()
            )));
        }
        trace.extend(event.time.to_le_bytes());
        for &state in &event.states {
            trace.push(state_code(state)?);
        }
    }
    Ok((
        OwnedRecord {
            tag: BUS_SIGNAL,
            revision: 0x10,
            payload: definition,
        },
        OwnedRecord {
            tag: BUS_TRACE,
            revision: 0x10,
            payload: trace,
        },
    ))
}

fn channel_base(
    channel: &NewDigitalChannel<'_>,
    index: usize,
    extent: Option<AxisRange>,
    count: usize,
) -> io::Result<Vec<u8>> {
    let mut payload = signal_base(
        channel.name,
        extent,
        DIGITAL_SHAPE,
        count,
        channel.signal_id,
    )?;
    payload.extend(u32::try_from(index).map_err(invalid)?.to_le_bytes());
    Ok(payload)
}

fn trace_payload(count: usize, bus_width: Option<usize>) -> io::Result<Vec<u8>> {
    let header_size = size_of::<u32>() * (1 + usize::from(bus_width.is_some()));
    let event_size = size_of::<f64>() + bus_width.unwrap_or(1);
    let size = count
        .checked_mul(event_size)
        .and_then(|bytes| bytes.checked_add(header_size))
        .and_then(|bytes| u32::try_from(bytes).ok())
        .ok_or_else(|| invalid("TDR digital trace is too large."))?;
    let mut payload = Vec::new();
    payload
        .try_reserve_exact(usize::try_from(size).map_err(invalid)?)
        .map_err(invalid)?;
    if let Some(width) = bus_width {
        payload.extend(u32::try_from(width).map_err(invalid)?.to_le_bytes());
    }
    payload.extend(u32::try_from(count).map_err(invalid)?.to_le_bytes());
    Ok(payload)
}

fn state_code(state: DigitalState) -> io::Result<u8> {
    Ok(match state {
        DigitalState::Low => 0,
        DigitalState::High => 1,
        DigitalState::Indeterminate => 2,
        DigitalState::HighImpedance => 3,
        DigitalState::Unavailable => 4,
        DigitalState::Other(code @ 5..) => code,
        DigitalState::Other(code) => {
            return Err(invalid(format!(
                "TDR digital state code {code} has a named representation."
            )));
        }
    })
}
