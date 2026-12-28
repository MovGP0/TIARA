use std::io;

use super::{
    ArchiveText, BUS_SIGNAL, BUS_TRACE, DIGITAL_SIGNAL, DigitalState, Object, Record, digital_time,
    invalid, obss, read_signal_header, transition_data, u32_at,
};

// The native 0x6c-byte event slot includes an eight-byte timestamp.
const MAX_BUS_WIDTH: usize = 0x6c - 8;

#[derive(Debug, PartialEq)]
pub struct DigitalBus {
    pub name: String,
    /// The saved member selector in the installation's legacy encoding.
    pub selector: Vec<u8>,
    /// Member names in the same order as the states of each transition.
    pub members: Vec<String>,
    pub transitions: Vec<DigitalBusTransition>,
}

#[derive(Debug, PartialEq)]
pub struct DigitalBusTransition {
    pub time: f64,
    pub states: Vec<DigitalState>,
}

impl Object<'_> {
    /// Read one bus channel. Channel indices follow the provider's signal definitions.
    ///
    /// # Errors
    /// Rejects missing or unsupported bus channels, incompatible definitions and
    /// traces, malformed records, and nonfinite or decreasing timestamps.
    pub fn digital_bus(&self, channel: usize) -> io::Result<DigitalBus> {
        let (definition, data) = self.bus_data(channel)?;
        let events = data.chunks_exact(8 + definition.members.len());
        let mut transitions = Vec::with_capacity(events.len());
        let mut previous = f64::NEG_INFINITY;
        for event in events {
            let time = digital_time(event, &mut previous, channel)?;
            let states = event[8..]
                .iter()
                .copied()
                .map(DigitalState::from_code)
                .collect();
            transitions.push(DigitalBusTransition { time, states });
        }
        Ok(DigitalBus {
            name: definition.name,
            selector: definition.selector,
            members: definition.members,
            transitions,
        })
    }

    pub(super) fn bus_data(&self, channel: usize) -> io::Result<(BusDefinition, &[u8])> {
        let (definition, signal_count) = self.digital_definition(channel)?;
        let bus = read_bus_definition(definition)?;
        let trace = self.digital_trace(channel, bus.trace_index, signal_count)?;
        let (data, width) = bus_event_bytes(trace)?;
        if width != bus.members.len() {
            return Err(invalid(format!(
                "TDR bus channel {channel} has {} members but its trace width is {width}.",
                bus.members.len()
            )));
        }

        Ok((bus, data))
    }
}

pub struct BusDefinition {
    name: String,
    trace_index: usize,
    pub(super) selector: Vec<u8>,
    pub(super) members: Vec<String>,
}

fn read_bus_definition(record: Record<'_>) -> io::Result<BusDefinition> {
    if record.tag != BUS_SIGNAL || record.revision != 0x10 {
        return Err(invalid(format!(
            "Unsupported TDR bus signal 0x{:04X}:0x{:04X}.",
            record.tag, record.revision
        )));
    }
    // FUN_01CC1B80 reads the base fields first, then the trace reference, the
    // member selector and inline scalar definitions (revision 0x12).
    let mut at = 0;
    let name = read_signal_name(record, &mut at)?;
    let trace_index = usize::try_from(u32_at(record, at)?).map_err(invalid)?;
    at += 4;
    let selector = obss::read_string_bytes(record.payload, &mut at)
        .map_err(invalid)?
        .to_vec();
    at += 1;
    let count = usize::try_from(u32_at(record, at)?).map_err(invalid)?;
    check_width(count)?;
    at += 4;

    let mut members = Vec::with_capacity(count);
    for _ in 0..count {
        let inline = Record {
            tag: DIGITAL_SIGNAL,
            revision: 0x12,
            ..record
        };
        members.push(read_signal_name(inline, &mut at)?);
        u32_at(record, at)?; // Inline scalar trace reference.
        at += 4;
    }
    if at != record.payload.len() {
        return Err(invalid(
            "TDR bus definition has extra bytes after its members.",
        ));
    }
    Ok(BusDefinition {
        name,
        trace_index,
        selector,
        members,
    })
}

fn read_signal_name(record: Record<'_>, at: &mut usize) -> io::Result<String> {
    match read_signal_header(record, at)?.name {
        ArchiveText::Unicode(name) => Ok(name),
        ArchiveText::Legacy(_) => Err(invalid("Unsupported legacy TDR bus name.")),
    }
}

pub fn check_width(width: usize) -> io::Result<()> {
    if !(1..=MAX_BUS_WIDTH).contains(&width) {
        return Err(invalid(format!("Invalid TDR bus width {width}.")));
    }
    Ok(())
}

pub fn bus_event_bytes(record: Record<'_>) -> io::Result<(&[u8], usize)> {
    if record.tag != BUS_TRACE || record.revision != 0x10 {
        return Err(invalid(format!(
            "Unsupported TDR bus trace 0x{:04X}:0x{:04X}.",
            record.tag, record.revision
        )));
    }
    // FUN_01CB1C50 and FUN_01CB1B90 store the member width before the event
    // count, with one state byte per member in each event.
    let width = usize::try_from(u32_at(record, 0)?).map_err(invalid)?;
    check_width(width)?;
    Ok((transition_data(record, 4, width)?, width))
}
