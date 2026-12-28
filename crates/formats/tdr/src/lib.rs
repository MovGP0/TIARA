//! `TINA diagram archive` import and export boundary (TIARA-8a4.36.5).
//! Structure of the native Analysis Results archive.
//!
//! The count consumed by `FUN_01CED260` counts registered objects. The data
//! provider constructor `FUN_01CC3BB0` owns several consecutive OBSS records.
//! Other records retain their original revision and payload for decoding by
//! the chart and curve codecs.

#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "tdr",
    name: "TINA diagram archive",
    extensions: &["tdr"],
};

use std::collections::BTreeMap;
use std::io::{self, Cursor};

use tiara_obss::{self as obss, Container};

mod analog;
mod analog_options;
mod analog_writer;
mod auxiliary;
mod chart_writer;
mod digital_bus;
mod digital_edit;
mod digital_writer;
mod encoding;
mod figure;
mod figure_writer;
pub use figure_writer::{FigureEdit, encode_figures};
mod fourier;
pub use figure::{ChartDrawing, ChartFigure, ChartGeometry};
mod layout_edit;
mod noise;
mod presentation;
mod presentation_edit;
mod text;
mod text_writer;
mod view;
pub use text::{ChartText, ChartTextLine};
pub use text_writer::{NewChartText, TextAnchor, TextEdit, TextPatch, encode_text};
pub use view::PageView;

pub use analog::{
    AnalogSamples, AnalogSignalName, AnalogTrace, FrequencySample, SavedSpeakerAudio,
};
pub use analog_options::{AnalogOptions, encode_analog_options};
pub use analog_writer::{
    NewAnalogChannel, NewNoiseChannel, new_analog_provider, new_fourier_provider,
    new_noise_provider, new_transient_audio_provider,
};
pub use auxiliary::{AuxiliaryDefinition, AuxiliaryStream};
pub use chart_writer::{
    NewChartAxis, NewChartCoordinates, NewChartCurve, NewChartPage, encode_charts,
};
pub use digital_bus::{DigitalBus, DigitalBusTransition};
pub use digital_edit::{encode_bus, encode_bus_with};
pub use digital_writer::{NewDigitalChannel, NewDigitalSamples, new_digital_provider};
pub use encoding::{NewSampleProvider, encode};
pub use fourier::{FourierMetadata, FourierSample, FourierSamples, FourierSource, FourierView};
pub use layout_edit::{ChartRow, encode_grid, encode_layout};
pub use noise::{NoiseSamples, display_value as noise_display_value};
pub use presentation::{
    ChartAxis, ChartAxisFormatting, ChartCoordinates, ChartCurve, ChartFont, ChartPage, ChartPen,
    CoordinateMode, CurveSource, CurveSourceKind, CurveView,
};
pub use presentation_edit::{AxisEdit, AxisMode, PenEdit, PresentationEdit, encode_edited};

const OBJECT_COUNT: u16 = 0x0400;
const PROVIDER: u16 = 0x0300;
const PROVIDER_SIGNALS: u16 = 0x0301;
const ANALOG_SIGNAL: u16 = 0x0302;
const DIGITAL_SIGNAL: u16 = 0x0303;
const AUXILIARY: u16 = 0x0304;
const AUXILIARY_DEFINITION: u16 = 0x0305;
const PROVIDER_DATA: u16 = 0x0306;
const DIGITAL_TRACE: u16 = 0x0307;
const BUS_SIGNAL: u16 = 0x0308;
const BUS_TRACE: u16 = 0x0309;
const PAGE: u16 = 0x0401;
const COORDINATES: u16 = 0x0402;
const AXIS: u16 = 0x0403;
const ANALOG_CURVE: u16 = 0x0404;
const DIGITAL_CURVE: u16 = 0x0405;
const CIRCLE: u16 = 0x0406;
const LINE: u16 = 0x0407;
const TEXT: u16 = 0x0408;
const GRID: u16 = 0x0409;
const STEM_CURVE: u16 = 0x040e;

/// Audio rate initialized by the native provider before loading saved fields.
pub const DEFAULT_PROVIDER_SAMPLE_RATE: u32 = 44_100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record<'a> {
    pub tag: u16,
    pub revision: u16,
    pub payload: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveText<'a> {
    /// Short-string bytes in the original installation's encoding.
    Legacy(&'a [u8]),
    Unicode(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signals {
    Analog,
    Digital,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectKind {
    Provider {
        id: u32,
        signals: Signals,
        signal_count: usize,
    },
    Page {
        id: u32,
    },
    Coordinates {
        id: u32,
        page: u32,
    },
    /// Axis or curve object, identified by its root record tag.
    PageItem {
        id: u32,
        page: u32,
        coordinates: u32,
    },
    Grid {
        id: u32,
        coordinates: u32,
        axes: [u32; 2],
    },
    Text {
        id: u32,
    },
    /// A native line or circle has no serialized object ID.
    Figure,
    Opaque,
}

impl ObjectKind {
    const fn id(self) -> Option<u32> {
        match self {
            Self::Provider { id, .. }
            | Self::Page { id }
            | Self::Coordinates { id, .. }
            | Self::PageItem { id, .. }
            | Self::Text { id }
            | Self::Grid { id, .. } => Some(id),
            Self::Figure | Self::Opaque => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Object<'a> {
    pub kind: ObjectKind,
    /// The root record followed by any records consumed by its constructor.
    pub records: Vec<Record<'a>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigitalState {
    Low,
    High,
    Indeterminate,
    HighImpedance,
    /// State used when capture data is unavailable.
    Unavailable,
    /// Additional archive code, preserved for round trips.
    Other(u8),
}

impl DigitalState {
    const fn from_code(code: u8) -> Self {
        match code {
            0 => Self::Low,
            1 => Self::High,
            2 => Self::Indeterminate,
            3 => Self::HighImpedance,
            4 => Self::Unavailable,
            code => Self::Other(code),
        }
    }

    /// The diagram's display character for this state.
    #[must_use]
    pub const fn symbol(self) -> char {
        // FUN_01AA0A40 maps state codes to these characters.
        match self {
            Self::Low => '0',
            Self::High => '1',
            Self::Indeterminate => 'X',
            Self::HighImpedance => 'Z',
            Self::Other(5) => '\\',
            Self::Unavailable | Self::Other(_) => '?',
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DigitalTransition {
    pub time: f64,
    pub state: DigitalState,
}

impl Object<'_> {
    fn digital_definition(&self, channel: usize) -> io::Result<(Record<'_>, usize)> {
        let ObjectKind::Provider {
            signals: Signals::Digital,
            signal_count,
            ..
        } = self.kind
        else {
            return Err(invalid("TDR object is not a digital provider."));
        };
        if channel >= signal_count {
            return Err(invalid(format!(
                "TDR digital channel {channel} is out of range."
            )));
        }
        let definition = self
            .records
            .get(2..)
            .and_then(|records| records.get(channel))
            .ok_or_else(|| {
                invalid(format!(
                    "TDR digital channel {channel} is missing its definition."
                ))
            })?;
        Ok((*definition, signal_count))
    }

    fn digital_trace(
        &self,
        channel: usize,
        trace_index: usize,
        signal_count: usize,
    ) -> io::Result<Record<'_>> {
        self.records
            .get(3..)
            .and_then(|records| records.get(signal_count..))
            .and_then(|traces| traces.get(trace_index))
            .copied()
            .ok_or_else(|| {
                invalid(format!(
                    "TDR digital channel {channel} references missing trace {trace_index}."
                ))
            })
    }

    /// Read one scalar digital provider channel in the order stored in the archive.
    /// Channel indices are zero-based and follow the provider's signal definitions.
    ///
    /// # Errors
    /// Rejects missing or unsupported channels, malformed records, and
    /// nonfinite or decreasing timestamps.
    pub fn digital_transitions(&self, channel: usize) -> io::Result<Vec<DigitalTransition>> {
        let (definition, signal_count) = self.digital_definition(channel)?;
        let trace_index = scalar_trace_index(definition)?;
        let trace = self.digital_trace(channel, trace_index, signal_count)?;
        let (events, _) = digital_event_bytes(trace)?.as_chunks::<9>();
        let mut transitions = Vec::with_capacity(events.len());
        let mut previous = f64::NEG_INFINITY;
        for event in events {
            let time = digital_time(event, &mut previous, channel)?;
            let state = DigitalState::from_code(event[8]);
            transitions.push(DigitalTransition { time, state });
        }
        Ok(transitions)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Archive<'a> {
    pub container_revision: u32,
    pub header: Record<'a>,
    pub objects: Vec<Object<'a>>,
}

fn invalid(message: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Read a TDR archive's top-level objects, compound provider records, and links.
/// Payload bytes are borrowed unchanged, including records with unknown semantics.
///
/// # Errors
/// Rejects invalid framing, object counts, provider records and known references.
pub fn decode(bytes: &[u8]) -> io::Result<Archive<'_>> {
    let mut container = Container::open(Cursor::new(bytes)).map_err(invalid)?;
    let records = container.records().map_err(invalid)?;
    let [header, count, objects @ .., end] = records.as_slice() else {
        return Err(invalid(
            "TDR is missing its header, object count or end marker.",
        ));
    };
    if header.tag != obss::VERSION_TAG
        || header.sub != 0
        || count.tag != OBJECT_COUNT
        || count.sub != 0x10
        || count.size != 4
        || !end.ends_the_file()
        || end.sub != 0
        || end.size != 0
        || end.next() != container.length()
    {
        return Err(invalid("Invalid TDR header, object count or end marker."));
    }

    let header = borrow_record(bytes, *header)?;
    validate_header(header.payload)?;
    let count = usize::try_from(u32_at(borrow_record(bytes, *count)?, 0)?).map_err(invalid)?;
    if count > objects.len() {
        return Err(invalid("TDR declares more objects than it has records."));
    }
    let mut records = objects
        .iter()
        .map(|record| borrow_record(bytes, *record))
        .peekable();
    let mut decoded = Vec::with_capacity(count);
    for _ in 0..count {
        let root = records
            .next()
            .ok_or_else(|| invalid("TDR ends before its declared objects."))??;
        if root.tag == PROVIDER {
            decoded.push(read_provider(root, &mut records)?);
        } else {
            if matches!(
                root.tag,
                PROVIDER_SIGNALS
                    | ANALOG_SIGNAL
                    | DIGITAL_SIGNAL
                    | AUXILIARY
                    | AUXILIARY_DEFINITION
                    | PROVIDER_DATA
                    | DIGITAL_TRACE
                    | BUS_SIGNAL
                    | BUS_TRACE
            ) {
                return Err(invalid("TDR provider record is outside a provider."));
            }
            decoded.push(Object {
                kind: read_object_kind(root)?,
                records: vec![root],
            });
        }
    }
    if records.next().is_some() {
        return Err(invalid("TDR has records after its declared objects."));
    }
    validate_links(&decoded)?;
    Ok(Archive {
        container_revision: container.version(),
        header,
        objects: decoded,
    })
}

fn borrow_record(bytes: &[u8], record: obss::Record) -> io::Result<Record<'_>> {
    let start = usize::try_from(record.data_at).map_err(invalid)?;
    let end = usize::try_from(record.next()).map_err(invalid)?;
    let payload = bytes
        .get(start..end)
        .ok_or_else(|| invalid("Truncated TDR record payload."))?;
    Ok(Record {
        tag: record.tag,
        revision: record.sub,
        payload,
    })
}

fn validate_header(mut bytes: &[u8]) -> io::Result<()> {
    for index in 0..6 {
        let (&len, remaining) = bytes
            .split_first()
            .ok_or_else(|| invalid("Truncated TDR description."))?;
        let (field, remaining) = remaining
            .split_at_checked(usize::from(len))
            .ok_or_else(|| invalid("Truncated TDR description field."))?;
        if !field.is_empty() && field.last() != Some(&0) {
            return Err(invalid("Missing TDR description field terminator."));
        }
        if (index == 0 && field != b"Analysis result\0") || (index == 1 && field != b"V1.00\0") {
            return Err(invalid("Unsupported TDR document type or version."));
        }
        bytes = remaining;
    }
    if bytes != [0; 4] {
        return Err(invalid("Invalid TDR description flags."));
    }
    Ok(())
}

fn u32_at(record: Record<'_>, offset: usize) -> io::Result<u32> {
    Ok(u32::from_le_bytes(field_at(record, offset)?))
}

fn field_at<const N: usize>(record: Record<'_>, offset: usize) -> io::Result<[u8; N]> {
    offset
        .checked_add(N)
        .and_then(|end| record.payload.get(offset..end))
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or_else(|| {
            invalid(format!(
                "TDR record 0x{:04X} is too short for the field at {offset}.",
                record.tag
            ))
        })
}

fn read_utf16(record: Record<'_>, at: &mut usize) -> io::Result<String> {
    let length = usize::try_from(u32_at(record, *at)?).map_err(invalid)?;
    let start = *at + 4;
    let end = length
        .checked_mul(2)
        .and_then(|bytes| start.checked_add(bytes))
        .ok_or_else(|| invalid("TDR string length is too large."))?;
    let bytes = record
        .payload
        .get(start..end)
        .ok_or_else(|| invalid("Truncated TDR UTF-16 string."))?;
    *at = end;
    char::decode_utf16(
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]])),
    )
    .collect::<Result<String, _>>()
    .map_err(invalid)
}

struct SignalHeader<'a> {
    name: ArchiveText<'a>,
    shift_enabled: bool,
    count: usize,
    id: u16,
}

fn read_signal_header<'a>(record: Record<'a>, at: &mut usize) -> io::Result<SignalHeader<'a>> {
    // FUN_01CC0730 reads the common signal header with version-dependent
    // string and count encodings.
    let revision = record.revision;
    let (unicode, wide_count) = match record.tag {
        ANALOG_SIGNAL if (0x10..=0x16).contains(&revision) => (revision >= 0x15, revision >= 0x13),
        DIGITAL_SIGNAL if (0x10..=0x12).contains(&revision) => (revision >= 0x12, revision >= 0x11),
        BUS_SIGNAL if revision == 0x10 => (true, true),
        _ => {
            return Err(invalid(format!(
                "Unsupported TDR signal 0x{:04X}:0x{revision:04X}.",
                record.tag
            )));
        }
    };
    *at += 1;
    let name = if unicode {
        ArchiveText::Unicode(read_utf16(record, at)?)
    } else {
        ArchiveText::Legacy(obss::read_string_bytes(record.payload, at).map_err(invalid)?)
    };
    // FUN_01CC0730 reads signal byte +0x2b immediately before the sample
    // count. FUN_01AD5480 enables horizontal shift when this byte is zero.
    let [shift_flag] = field_at(record, *at + 18)?;
    *at += 19;
    let count = if wide_count {
        let count = usize::try_from(u32_at(record, *at)?).map_err(invalid)?;
        *at += 4;
        count
    } else {
        let count = usize::from(u16::from_le_bytes(field_at(record, *at)?));
        *at += 2;
        count
    };
    let id = u16::from_le_bytes(field_at(record, *at)?);
    *at += 2;
    Ok(SignalHeader {
        name,
        shift_enabled: shift_flag == 0,
        count,
        id,
    })
}

fn require_record<'a>(
    records: &mut impl Iterator<Item = io::Result<Record<'a>>>,
    tag: u16,
) -> io::Result<Record<'a>> {
    match records.next().transpose()? {
        Some(record) if record.tag == tag => Ok(record),
        _ => Err(invalid(format!(
            "TDR provider is missing record 0x{tag:04X}."
        ))),
    }
}

fn require_digital_record<'a>(
    records: &mut impl Iterator<Item = io::Result<Record<'a>>>,
    scalar_tag: u16,
    bus_tag: u16,
) -> io::Result<Record<'a>> {
    match records.next().transpose()? {
        Some(record) if record.tag == scalar_tag || record.tag == bus_tag => Ok(record),
        _ => Err(invalid(format!(
            "TDR provider is missing record 0x{scalar_tag:04X} or 0x{bus_tag:04X}."
        ))),
    }
}

fn scalar_trace_index(record: Record<'_>) -> io::Result<usize> {
    if record.tag != DIGITAL_SIGNAL || !(0x10..=0x12).contains(&record.revision) {
        return Err(invalid(format!(
            "Unsupported TDR scalar digital signal 0x{:04X}:0x{:04X}.",
            record.tag, record.revision
        )));
    }
    // FUN_01CC17C0 reads the trace index after the base signal fields.
    // FUN_01CCA040 and FUN_01CCA160 use it to look up the list entry.
    let offset = record
        .payload
        .len()
        .checked_sub(4)
        .ok_or_else(|| invalid("TDR digital signal is missing its trace index."))?;
    usize::try_from(u32_at(record, offset)?).map_err(invalid)
}

fn digital_event_bytes(record: Record<'_>) -> io::Result<&[u8]> {
    if record.tag != DIGITAL_TRACE || record.revision != 0x10 {
        return Err(invalid(format!(
            "Unsupported TDR scalar digital trace 0x{:04X}:0x{:04X}.",
            record.tag, record.revision
        )));
    }
    // FUN_01CB1740 and FUN_01CB16C0 read and write a 32-bit event count
    // followed by a double timestamp and a byte of logic state per event.
    transition_data(record, 0, 1)
}

fn transition_data(record: Record<'_>, count_at: usize, state_width: usize) -> io::Result<&[u8]> {
    let count = usize::try_from(u32_at(record, count_at)?).map_err(invalid)?;
    let bytes = &record.payload[count_at + 4..];
    let events = bytes.chunks_exact(8 + state_width);
    if events.len() != count || !events.remainder().is_empty() {
        return Err(invalid(
            "TDR digital point count does not match the trace size.",
        ));
    }
    Ok(bytes)
}

fn digital_time(event: &[u8], previous: &mut f64, channel: usize) -> io::Result<f64> {
    let time = f64::from_le_bytes(event[..8].try_into().map_err(invalid)?);
    check_digital_time(time, previous, channel)?;
    Ok(time)
}

fn check_digital_time(time: f64, previous: &mut f64, channel: usize) -> io::Result<()> {
    if !time.is_finite() || time < *previous {
        return Err(invalid(format!(
            "TDR digital channel {channel} has a nonfinite or decreasing timestamp."
        )));
    }
    *previous = time;
    Ok(())
}

fn read_provider<'a>(
    root: Record<'a>,
    records: &mut std::iter::Peekable<impl Iterator<Item = io::Result<Record<'a>>>>,
) -> io::Result<Object<'a>> {
    // FUN_01CC21C0 delegates the signal list to FUN_01D34620, then reads
    // either analog sample bytes or the digital trace list (FUN_01CB1F70).
    let list = require_record(records, PROVIDER_SIGNALS)?;
    let signal_count = usize::try_from(u32_at(list, 0)?).map_err(invalid)?;
    let signals = if signal_count == 0 {
        // An empty primary list can still have auxiliary data. FUN_01CC21C0
        // selects the stream class from the list's saved sample mode.
        let [mode] = field_at(list, 12)?;
        if mode == 10 {
            Signals::Digital
        } else {
            Signals::Analog
        }
    } else {
        let Some(Ok(first)) = records.peek() else {
            return Err(invalid("TDR provider has no signal records."));
        };
        match first.tag {
            ANALOG_SIGNAL => Signals::Analog,
            DIGITAL_SIGNAL | BUS_SIGNAL => Signals::Digital,
            _ => {
                return Err(invalid(format!(
                    "Unsupported TDR provider signal tag 0x{:04X}.",
                    first.tag
                )));
            }
        }
    };
    let mut owned = vec![root, list];
    for _ in 0..signal_count {
        owned.push(match signals {
            Signals::Analog => require_record(records, ANALOG_SIGNAL)?,
            Signals::Digital => require_digital_record(records, DIGITAL_SIGNAL, BUS_SIGNAL)?,
        });
    }
    let data = require_record(records, PROVIDER_DATA)?;
    if data.revision != 0x10 {
        return Err(invalid("Unsupported TDR provider data revision."));
    }
    owned.push(data);
    match signals {
        Signals::Analog => {
            // FUN_01CC3BB0 can read a second list and its own data stream.
            if matches!(records.peek(), Some(Ok(record)) if record.tag == AUXILIARY) {
                auxiliary::read_records(records, &mut owned)?;
            }
        }
        Signals::Digital => {
            let traces = usize::try_from(u32_at(data, 0)?).map_err(invalid)?;
            if traces != signal_count {
                return Err(invalid(
                    "TDR digital trace count does not match the signal count.",
                ));
            }
            for _ in 0..traces {
                let trace = require_digital_record(records, DIGITAL_TRACE, BUS_TRACE)?;
                if trace.tag == BUS_TRACE {
                    digital_bus::bus_event_bytes(trace)?;
                } else {
                    digital_event_bytes(trace)?;
                }
                owned.push(trace);
            }
        }
    }
    Ok(Object {
        kind: ObjectKind::Provider {
            id: u32_at(root, 0)?,
            signals,
            signal_count,
        },
        records: owned,
    })
}

fn read_object_kind(root: Record<'_>) -> io::Result<ObjectKind> {
    // FUN_011569A0 registers these classes. The reference slots in their
    // leading fields agree across the legacy and current fixture revisions.
    Ok(match root.tag {
        PAGE => ObjectKind::Page {
            id: u32_at(root, 0)?,
        },
        COORDINATES => ObjectKind::Coordinates {
            id: u32_at(root, 0)?,
            page: u32_at(root, 4)?,
        },
        AXIS | ANALOG_CURVE | DIGITAL_CURVE | STEM_CURVE => ObjectKind::PageItem {
            id: u32_at(root, 0)?,
            page: u32_at(root, 4)?,
            coordinates: u32_at(root, 8)?,
        },
        LINE | CIRCLE if root.revision == 0x10 => ObjectKind::Figure,
        TEXT if root.revision == 0x60 => ObjectKind::Text {
            id: u32::from(u16::from_le_bytes(field_at(root, 0)?)),
        },
        GRID => ObjectKind::Grid {
            id: u32_at(root, 0)?,
            coordinates: u32_at(root, 4)?,
            axes: [u32_at(root, 8)?, u32_at(root, 12)?],
        },
        _ => ObjectKind::Opaque,
    })
}

fn validate_links(objects: &[Object<'_>]) -> io::Result<()> {
    let mut index = BTreeMap::new();
    for object in objects {
        if let Some(id) = object.kind.id() {
            match index.entry(id) {
                std::collections::btree_map::Entry::Vacant(entry) => {
                    entry.insert(object);
                }
                std::collections::btree_map::Entry::Occupied(_) => {
                    return Err(invalid(format!("Duplicate TDR object ID {id}.")));
                }
            }
        }
    }

    let kind = |id| index.get(&id).map(|object| object.kind);
    for object in objects {
        match object.kind {
            ObjectKind::Coordinates { id, page } => {
                if !matches!(kind(page), Some(ObjectKind::Page { .. })) {
                    return Err(invalid(format!(
                        "TDR coordinate system {id} references missing page {page}."
                    )));
                }
            }
            ObjectKind::PageItem {
                id,
                page,
                coordinates,
            } => {
                if !matches!(kind(coordinates), Some(ObjectKind::Coordinates { page: owner, .. }) if owner == page)
                {
                    return Err(invalid(format!(
                        "TDR page item {id} references coordinates {coordinates} outside page {page}."
                    )));
                }
            }
            ObjectKind::Grid {
                id,
                coordinates,
                axes,
            } => {
                for axis in axes {
                    let valid = index.get(&axis).is_some_and(|object| {
                        object.records[0].tag == AXIS
                            && matches!(object.kind,
                            ObjectKind::PageItem { coordinates: owner, .. } if owner == coordinates)
                    });
                    if !valid {
                        return Err(invalid(format!(
                            "TDR grid {id} references axis {axis} outside coordinates {coordinates}."
                        )));
                    }
                }
            }
            ObjectKind::Provider { .. }
            | ObjectKind::Page { .. }
            | ObjectKind::Text { .. }
            | ObjectKind::Figure
            | ObjectKind::Opaque => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
