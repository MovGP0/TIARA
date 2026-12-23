//! TINA's `CF_DSTSCH` exchange format for a selected schematic group.

use std::collections::BTreeSet;

use super::{
    EMBEDDED_CIRCUIT_TAG, END_RECORD_TAG, Error, FIRST_ANALYSIS_TAG, FIRST_COMPONENT_TAG, MAGIC,
    NativeContainer, NativeRecord, WIRE_RECORD_TAG, append_new_records, checked, decode_component,
    decode_records_at_depth, encode_container, header, markers, operating_point,
    parse_record_prefix, pictures, read_obss_string, selection_templates, texts, wire_ids,
    wire_junctions, wire_points,
};
use crate::schematic_document::{NoteKind, SchematicClipboard};
use crate::symbol_library::SymbolLibrary;

/// Registered Windows clipboard format used for editable TINA schematic selections.
pub const CLIPBOARD_FORMAT_NAME: &str = "CF_DSTSCH";

const PREFIX_SIZE: usize = MAGIC.len() + 4;
/// Decodes an editable selection. `source` may include Windows allocation padding.
///
/// # Errors
/// Rejects invalid framing, incomplete geometry, and unsupported records. No selection
/// is returned when any of its objects cannot be decoded.
pub fn decode_clipboard(
    source: &[u8],
    symbols: Option<&mut SymbolLibrary>,
) -> Result<SchematicClipboard, Error> {
    let payload = source
        .strip_prefix(MAGIC)
        .and_then(|bytes| bytes.get(4..))
        .ok_or(Error::NotACircuit)?;
    let (records, consumed) = parse_record_prefix(payload)?;
    let Some((header, objects)) = records.split_first() else {
        return Err(Error::NotACircuit);
    };
    let mut name_at = 0;
    if header.tag != EMBEDDED_CIRCUIT_TAG
        || read_obss_string(&header.data, &mut name_at)? != header::CIRCUIT_NAME
    {
        return Err(Error::NotACircuit);
    }
    operating_point::validate_header(header).map_err(|_| unsupported(header))?;
    if crate::schematic_file::header::parameter_rows(std::slice::from_ref(header))
        .is_none_or(|rows| !rows.is_empty())
    {
        return Err(unsupported(header));
    }
    let (end, objects) = objects.split_last().ok_or_else(missing_end)?;
    if end.tag != END_RECORD_TAG || end.version != 0 || !end.data.is_empty() {
        return Err(missing_end());
    }
    for record in objects {
        validate_record(record)?;
    }
    let document = decode_records_at_depth(objects, 0, symbols)?;
    if document.is_empty() {
        return Err(Error::Corrupt(
            "The TINA clipboard selection is empty".into(),
        ));
    }
    let templates = selection_templates(records, &document, None)?;
    Ok(SchematicClipboard::from_native(
        document,
        &source[..PREFIX_SIZE + consumed],
        templates,
    ))
}

/// Encodes the captured selection as an editable TINA clipboard payload.
///
/// # Errors
/// Rejects empty selections and objects that cannot round-trip in the native format.
pub fn encode_clipboard(selection: &SchematicClipboard) -> Result<Vec<u8>, Error> {
    let document = selection.document();
    if selection.is_empty() {
        return Err(Error::UnsupportedClipboardSelection);
    }
    if let Some(source) = document.native_source() {
        // Imported clipboard selections are immutable and have already passed the codec.
        return Ok(source.to_vec());
    }
    if !document.shapes().is_empty() {
        return Err(Error::UnsupportedClipboardSelection);
    }
    let mut records = Vec::new();
    let mut ids = Vec::new();
    let mut new_records = Vec::new();
    append_new_records(
        &mut records,
        document,
        &BTreeSet::new(),
        &mut ids,
        &mut new_records,
    )
    .map_err(|_| Error::UnsupportedClipboardSelection)?;
    wire_junctions::split_added(&[], &mut records, &mut new_records)
        .map_err(|_| Error::UnsupportedClipboardSelection)?;
    wire_ids::assign_internal_ids(&mut records, &new_records);
    for record in &records {
        validate_record(record)?;
    }
    let reopened = decode_records_at_depth(&records, 0, None)?;
    checked::validate(document, &reopened, &ids)
        .map_err(|_| Error::UnsupportedClipboardSelection)?;
    records.insert(0, header::empty_circuit());
    records.push(NativeRecord {
        tag: END_RECORD_TAG,
        version: 0,
        data: Vec::new(),
    });
    let mut prefix = MAGIC.to_vec();
    prefix.extend([0; 4]);
    encode_container(&NativeContainer {
        prefix,
        flags: 0,
        records,
    })
}

fn validate_record(record: &NativeRecord) -> Result<(), Error> {
    match record.tag {
        WIRE_RECORD_TAG if (0x11..=0x18).contains(&record.version) => validate_wire(record),
        super::title_blocks::TAG if super::title_blocks::project(record).is_some() => Ok(()),
        pictures::TAG if record.version <= 0x17 => Ok(()),
        texts::TAG => texts::decode(record)?
            .map(|_| ())
            .ok_or_else(|| unsupported(record)),
        operating_point::DESIGN_PARAMETERS_TAG => {
            match operating_point::validate_design_parameters(record) {
                Ok(false) => Ok(()),
                _ => Err(unsupported(record)),
            }
        }
        tag if (FIRST_COMPONENT_TAG..FIRST_ANALYSIS_TAG).contains(&tag)
            && decode_component(tag, record.version, &record.data).is_some() =>
        {
            Ok(())
        }
        tag => match markers::kind(tag) {
            Some(NoteKind::Input) if record.version <= 0x12 => Ok(()),
            Some(NoteKind::Output) if record.version <= 0x11 => Ok(()),
            _ => Err(unsupported(record)),
        },
    }
}

fn validate_wire(record: &NativeRecord) -> Result<(), Error> {
    let points = wire_points(&record.data)?;
    let mut has_segment = false;
    for (index, segment) in points.windows(2).enumerate() {
        if segment[0] == segment[1] {
            let at = 10 + index * 4;
            if record.data[at..at + 4] != record.data[at + 4..at + 8] {
                return Err(unsupported(record));
            }
        } else {
            has_segment = true;
        }
    }
    if has_segment {
        Ok(())
    } else {
        Err(unsupported(record))
    }
}

const fn unsupported(record: &NativeRecord) -> Error {
    Error::UnsupportedClipboardRecord(record.tag, record.version)
}

fn missing_end() -> Error {
    Error::Corrupt("The TINA clipboard selection has no valid end record".into())
}
