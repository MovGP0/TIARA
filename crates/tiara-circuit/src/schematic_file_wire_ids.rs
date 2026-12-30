//! ID and Show ID fields in TINA's native wire record.

use std::{collections::BTreeSet, iter, ops::Range};

use super::{
    Error, FIRST_ANALYSIS_TAG, FIRST_COMPONENT_TAG, GROUND_RECORD_TAG, NativeRecord,
    WIRE_RECORD_TAG, component_label, read_u16, texts,
};
use crate::schematic_document::{WireIdentifier, WireKind};

// The document IDs used by the stock writer are compacted when a file is
// reopened. A new component can therefore reuse a surviving component's ID.
// Only change the fixed-length identity in a newly added TIARA record.
fn stock_digits(record: &NativeRecord) -> Option<Range<usize>> {
    if record.tag == GROUND_RECORD_TAG
        || !(FIRST_COMPONENT_TAG..FIRST_ANALYSIS_TAG).contains(&record.tag)
        || !matches!(
            record.version,
            super::stock::LEGACY_VERSION | super::stock::VERSION
        )
    {
        return None;
    }
    let (_, body) = component_label(record.version, &record.data)?;
    let field = string_field(&record.data, body + 6)?;
    let identity = &record.data[field.start + 1..field.end - 1];
    let digits = identity.strip_prefix(b"T_TIARA_")?;
    (digits.len() == 16 && digits.iter().all(u8::is_ascii_hexdigit))
        .then_some(field.end - 17..field.end - 1)
}

pub(super) fn restore_stock_id(original: &NativeRecord, upgraded: &mut NativeRecord) {
    if let (Some(source), Some(target)) = (stock_digits(original), stock_digits(upgraded)) {
        upgraded.data[target].copy_from_slice(&original.data[source]);
    }
}

pub(super) fn reserve_stock_ids(records: &mut [NativeRecord], existing: usize) {
    if records.len() == existing {
        return;
    }
    let mut used = BTreeSet::new();
    let mut next = 1_u64;
    for (index, record) in records.iter_mut().enumerate() {
        let Some(range) = stock_digits(record) else {
            continue;
        };
        let digits = &mut record.data[range];
        if used.insert(digits.to_ascii_uppercase()) || index < existing {
            continue;
        }
        loop {
            let id = format!("{next:016X}");
            next += 1;
            if used.insert(id.as_bytes().to_vec()) {
                digits.copy_from_slice(id.as_bytes());
                break;
            }
        }
    }
}

// FUN_017c0c80 reads the counted strings after the geometry, connections and
// reference. The internal identity precedes the visible label since 0x16.
fn first_string_offset(record: &NativeRecord) -> Option<usize> {
    if record.version < 0x13 {
        return None;
    }
    let data = &record.data;
    let points_end = 10 + usize::from(read_u16(data, 8)?) * 4;
    if record.version == 0x13 {
        Some(points_end + 28)
    } else {
        let connections = usize::from(read_u16(data, points_end + 4)?);
        (connections <= 20).then_some(points_end + 8 + connections * 2)
    }
}

fn name_field(record: &NativeRecord) -> Option<Range<usize>> {
    let data = &record.data;
    let mut at = first_string_offset(record)?;
    if record.version >= 0x16 {
        at = string_field(data, at)?.end;
    }
    let field = string_field(data, at)?;
    data.get(field.end)?;
    Some(field)
}

// FUN_017c0c80 reads Show ID immediately after the counted name. The bus
// flag follows two other bytes. Older geometry-only records have no flag.
pub(super) fn kind(record: &NativeRecord) -> WireKind {
    let flag = name_field(record).and_then(|field| record.data.get(field.end + 3));
    if flag.is_some_and(|&bus| bus != 0) {
        WireKind::Bus
    } else {
        WireKind::Wire
    }
}

pub(super) fn mark_bus(record: &mut NativeRecord) -> Result<(), Error> {
    let field = name_field(record).ok_or(Error::NativeWriteUnsupported)?;
    *record
        .data
        .get_mut(field.end + 3)
        .ok_or(Error::NativeWriteUnsupported)? = 1;
    Ok(())
}

pub(super) fn internal_field(record: &NativeRecord) -> Option<Range<usize>> {
    if record.version < 0x16 {
        return None;
    }
    string_field(&record.data, first_string_offset(record)?)
}

fn record_identity(record: &NativeRecord) -> Option<&[u8]> {
    let field = match record.tag {
        WIRE_RECORD_TAG => internal_field(record)?,
        GROUND_RECORD_TAG => string_field(&record.data, 10)?,
        texts::TAG => string_field(&record.data, texts::project(record)?.identity_at?)?,
        tag if (FIRST_COMPONENT_TAG..FIRST_ANALYSIS_TAG).contains(&tag) => {
            let (_, after_label) = component_label(record.version, &record.data)?;
            string_field(&record.data, after_label + 6)?
        }
        _ => return None,
    };
    Some(&record.data[field.start + 1..field.end - 1])
}

pub(super) fn assign_internal_ids(records: &mut [NativeRecord], new_records: &[usize]) {
    // The fixed date keeps the native identifier shape and makes repeated
    // encodes deterministic. The sequence is unique within this container.
    const GENERATED_DATE: &str = "20000101000000";
    if new_records.is_empty() {
        return;
    }
    let mut used: BTreeSet<_> = records
        .iter()
        .filter_map(record_identity)
        .filter(|id| id.starts_with(b"T_") && id.ends_with(GENERATED_DATE.as_bytes()))
        .map(<[u8]>::to_vec)
        .collect();
    let mut next = 1_u64;
    for &index in new_records {
        let record = &mut records[index];
        let field = if record.tag == GROUND_RECORD_TAG {
            string_field(&record.data, 10)
        } else {
            internal_field(record)
        };
        let Some(field) = field else {
            // Older or opaque records can lack a verified internal identity slot.
            continue;
        };
        loop {
            let id = format!("T_{next:016X}{GENERATED_DATE}");
            next += 1;
            if used.insert(id.as_bytes().to_vec()) {
                record.data.splice(field, super::encode_obss_string(&id));
                break;
            }
        }
    }
}

fn string_field(data: &[u8], at: usize) -> Option<Range<usize>> {
    let length = usize::from(*data.get(at)?);
    let end = at + 1 + length;
    (length != 0 && data.get(end - 1) == Some(&0)).then_some(at..end)
}

pub(super) fn read(record: &NativeRecord) -> Option<(String, bool)> {
    let field = name_field(record)?;
    let raw = &record.data[field.start + 1..field.end - 1];
    (!raw.is_empty()).then(|| {
        (
            raw.iter().map(|&byte| decode_byte(byte)).collect(),
            record.data[field.end] != 0,
        )
    })
}

pub(super) fn apply(
    record: &mut NativeRecord,
    identifier: Option<&WireIdentifier>,
) -> Result<(), Error> {
    let existing = read(record);
    let desired = assignment(identifier);
    if existing
        .as_ref()
        .map(|(name, visible)| (name.as_str(), *visible))
        == desired
    {
        return Ok(());
    }
    let field = name_field(record).ok_or(Error::NativeWriteUnsupported)?;
    let (name, visible) = desired.unwrap_or(("", false));
    let bytes = name
        .chars()
        .map(encode_char)
        .collect::<Result<Vec<_>, _>>()?;
    let length = u8::try_from(bytes.len() + 1).map_err(|_| Error::NativeWriteUnsupported)?;
    record.data[field.end] = u8::from(visible);
    record
        .data
        .splice(field, iter::once(length).chain(bytes).chain(iter::once(0)));
    Ok(())
}

pub(super) fn assignment(identifier: Option<&WireIdentifier>) -> Option<(&str, bool)> {
    identifier
        .filter(|id| !id.name.is_empty())
        .map(|id| (id.name.as_str(), id.visible))
}

/// An empty variable list, no attached reference, empty strings, and flags for 0x17.
pub(super) const EMPTY_TAIL: [u8; 19] = [
    0, 0, 0, 0, 0, 0, 0xff, 0xff, 1, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0,
];

// The ANSI extension for the English TINA file format. Undefined slots retain
// their byte values for round trips.
const ANSI_EXTENSION: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

fn decode_byte(byte: u8) -> char {
    if (0x80..0xa0).contains(&byte) {
        ANSI_EXTENSION[usize::from(byte - 0x80)]
    } else {
        char::from(byte)
    }
}

fn encode_char(character: char) -> Result<u8, Error> {
    if let Ok(byte) = u8::try_from(u32::from(character))
        && byte != 0
        && decode_byte(byte) == character
    {
        return Ok(byte);
    }
    ANSI_EXTENSION
        .iter()
        .position(|&value| value == character)
        .and_then(|index| u8::try_from(index).ok())
        .map(|index| 0x80 + index)
        .ok_or(Error::NativeWriteUnsupported)
}
