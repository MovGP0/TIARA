//! The circuit descriptor and its two independent lists of named entries.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::global_parameters::GlobalParameterRow;

use super::{EMBEDDED_CIRCUIT_TAG, Error, NativeRecord, encode_obss_string, latin1, read_u32};

pub(super) use tiara_format_tsc::CIRCUIT_NAME;

pub(super) fn empty_circuit() -> NativeRecord {
    // FUN_0198acc0's fresh group defaults in FUN_0198bbb0's revision 0x18 layout.
    let mut data = encode_obss_string(CIRCUIT_NAME);
    data.extend(0_u16.to_le_bytes());
    data.extend(u16::MAX.to_le_bytes());
    data.extend(0_u32.to_le_bytes()); // Empty model variations.
    data.extend([0; 4]); // Reference coordinates.
    data.extend((-1.0_f64).to_le_bytes());
    data.extend(encode_obss_string(""));
    data.extend([0; 16]); // Flags, two empty lists and empty UTF-16 metadata.
    NativeRecord {
        tag: EMBEDDED_CIRCUIT_TAG,
        version: 0x18,
        data,
    }
}

pub(super) struct Header {
    pub variations: bool,
    assignments: Option<Range<usize>>,
}

pub(super) fn read(record: &NativeRecord) -> Result<Header, String> {
    if !(0x10..=0x18).contains(&record.version) {
        return Err(format!(
            "Unsupported native circuit settings revision 0x{:04X}.",
            record.version
        ));
    }
    layout(record).ok_or_else(|| "Incomplete native circuit settings record 0x0200.".to_owned())
}

pub(super) fn has_multiple_variations(record: &NativeRecord) -> bool {
    (0x12..=0x18).contains(&record.version)
        && short_string(&record.data)
            .and_then(|(_, data)| read_u32(data, 4))
            .is_some_and(|count| count > 1)
}

fn layout(record: &NativeRecord) -> Option<Header> {
    // FUN_0198b850 adds the view options, two independent lists, and UTF-16
    // trailer in successive revisions. FUN_012be420 reads the variations.
    let version = record.version;
    let (_, mut rest) = short_string(&record.data)?;
    let mut variations = false;
    if version >= 0x11 {
        rest = rest.get(4..)?;
    }
    if version >= 0x12 {
        let (count, data) = count_prefix(rest)?;
        rest = data;
        variations = count > 1;
        for _ in 0..count {
            let (remaining, populated) = skip_variation(rest.get(6..)?, version >= 0x17)?;
            rest = remaining;
            variations |= populated;
        }
    }
    if version >= 0x13 {
        rest = rest.get(12..)?;
    }
    if version >= 0x14 {
        rest = short_string(rest)?.1.get(4..)?;
    }
    if version >= 0x15 {
        rest = skip_entries(rest, false)?.1;
    }
    let assignments = if version >= 0x16 {
        let start = record.data.len() - rest.len();
        // The global parameter list keeps its ANSI entries even in revision 0x18.
        rest = skip_entries(rest, false)?.1;
        Some(start..record.data.len() - rest.len())
    } else {
        None
    };
    if version >= 0x18 {
        rest = skip_wide_string(rest)?;
    }
    rest.is_empty().then_some(Header {
        variations,
        assignments,
    })
}

fn skip_variation(data: &[u8], wide: bool) -> Option<(&[u8], bool)> {
    let (names, data) = skip_entries(data, wide)?;
    let (lists, mut rest) = count_prefix(data)?;
    for _ in 0..lists {
        rest = skip_entries(rest.get(2..)?, wide)?.1;
    }
    let (properties, data) = count_prefix(rest)?;
    rest = data;
    for _ in 0..properties {
        // Component index followed by the type, revision, size and object body.
        let size = usize::try_from(read_u32(rest, 8)?).ok()?;
        rest = rest.get(12..)?.get(size..)?;
    }
    Some((rest, names != 0 || lists != 0 || properties != 0))
}

fn skip_entries(data: &[u8], wide: bool) -> Option<(usize, &[u8])> {
    let (count, mut rest) = count_prefix(data)?;
    for _ in 0..count {
        let value_end = if wide {
            skip_wide_string(rest)?
        } else {
            short_string(rest)?.1
        };
        rest = value_end.get(4..)?;
    }
    Some((count, rest))
}

fn count_prefix(data: &[u8]) -> Option<(usize, &[u8])> {
    Some((usize::try_from(read_u32(data, 0)?).ok()?, data.get(4..)?))
}

fn skip_wide_string(data: &[u8]) -> Option<&[u8]> {
    let (count, rest) = count_prefix(data)?;
    rest.get(count.checked_mul(2)?..)
}

fn short_string(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let (length, rest) = data.split_first()?;
    let (text, rest) = rest.split_at_checked(usize::from(*length))?;
    Some((text.strip_suffix(&[0])?, rest))
}

impl Header {
    fn entries(&self, record: &NativeRecord) -> Option<Vec<(GlobalParameterRow, u32)>> {
        let Some(range) = &self.assignments else {
            return Some(Vec::new());
        };
        let (count, mut rest) = count_prefix(&record.data[range.clone()])?;
        let mut entries = Vec::new();
        for _ in 0..count {
            let (assignment, data) = short_string(rest)?;
            let attachment = read_u32(data, 0)?;
            let assignment = latin1(assignment);
            let (name, value) = assignment.split_once('=')?;
            if name.trim().is_empty() || value.trim().is_empty() {
                return None;
            }
            entries.push((GlobalParameterRow::new(name, value, true), attachment));
            rest = data.get(4..)?;
        }
        Some(entries)
    }
}

pub(super) fn parameter_rows(records: &[NativeRecord]) -> Option<Vec<GlobalParameterRow>> {
    let mut headers = records
        .iter()
        .filter(|record| record.tag == EMBEDDED_CIRCUIT_TAG);
    let Some(record) = headers.next() else {
        return Some(Vec::new());
    };
    if headers.next().is_some() {
        return None;
    }
    Some(
        read(record)
            .ok()?
            .entries(record)?
            .into_iter()
            .map(|(row, _)| row)
            .collect(),
    )
}

pub(super) fn update(
    records: &mut Vec<NativeRecord>,
    rows: &[GlobalParameterRow],
) -> Result<(), Error> {
    let unsupported = Error::NativeGlobalParametersUnsupported;
    match parameter_rows(records) {
        Some(original) if original == rows => return Ok(()),
        // Leave opaque native data intact when the editor has no projected rows.
        None if rows.is_empty() => return Ok(()),
        None => return Err(unsupported),
        Some(_) => {}
    }
    let index = records
        .iter()
        .position(|record| record.tag == EMBEDDED_CIRCUIT_TAG)
        .unwrap_or_else(|| {
            // FUN_0198acc0's initialized circuit name and the original base defaults.
            records.insert(
                0,
                NativeRecord {
                    tag: EMBEDDED_CIRCUIT_TAG,
                    version: 0x10,
                    data: b"\x0a$Circuit$\0".to_vec(),
                },
            );
            0
        });
    let record = &mut records[index];
    let header = read(record).map_err(|_| Error::NativeGlobalParametersUnsupported)?;
    let originals = header
        .entries(record)
        .ok_or(Error::NativeGlobalParametersUnsupported)?;
    let attachments: BTreeMap<_, _> = originals
        .into_iter()
        .map(|(row, attachment)| (row.name.to_ascii_uppercase(), attachment))
        .collect();
    let mut encoded = u32::try_from(rows.len())
        .map_err(|_| Error::NativeGlobalParametersUnsupported)?
        .to_le_bytes()
        .to_vec();
    for row in rows {
        if !row.is_visible()
            || row.name.contains('=')
            || row.name.trim().is_empty()
            || row.value.trim().is_empty()
        {
            return Err(unsupported);
        }
        let assignment = format!("{}={}", row.name, row.value);
        let size = u8::try_from(assignment.chars().count() + 1)
            .map_err(|_| Error::NativeGlobalParametersUnsupported)?;
        encoded.push(size);
        for ch in assignment.chars() {
            let byte = u8::try_from(u32::from(ch))
                .ok()
                .filter(|byte| *byte != 0)
                .ok_or(Error::NativeGlobalParametersUnsupported)?;
            encoded.push(byte);
        }
        encoded.push(0);
        encoded.extend(
            attachments
                .get(&row.name.to_ascii_uppercase())
                .copied()
                .unwrap_or_default()
                .to_le_bytes(),
        );
    }
    if let Some(range) = header.assignments {
        record.data.splice(range, encoded);
    } else {
        upgrade(record);
        record.data.extend(encoded);
    }
    Ok(())
}

fn upgrade(record: &mut NativeRecord) {
    // Defaults initialized by FUN_0198b850 and FUN_0198acc0 for omitted fields.
    let data = &mut record.data;
    if record.version < 0x11 {
        data.extend([1, 0, 0xff, 0xff]);
    }
    if record.version < 0x12 {
        data.extend(0_u32.to_le_bytes());
    }
    if record.version < 0x13 {
        data.extend([0; 4]);
        data.extend((-1.0_f64).to_le_bytes());
    }
    if record.version < 0x14 {
        data.extend([1, 0, 0, 0, 0, 0]);
    }
    if record.version < 0x15 {
        data.extend(0_u32.to_le_bytes());
    }
    record.version = 0x16;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schematic_document::Sheet;
    use crate::schematic_file::{checked, decode, decode_container, encode_container};

    const PARAMETERS: &str = "notes/parameters.tsc";

    fn example(name: &str) -> Vec<u8> {
        std::fs::read(
            std::path::Path::new(env!("TIARA_TEST_FIXTURES"))
                .to_path_buf()
                .join(name),
        )
        .unwrap()
    }

    fn descriptor(records: &[NativeRecord]) -> &NativeRecord {
        records
            .iter()
            .find(|record| record.tag == EMBEDDED_CIRCUIT_TAG)
            .unwrap()
    }

    #[test]
    fn native_global_parameters_rewrite_only_the_assignment_list_in_a_loaded_divider() {
        let source = example(PARAMETERS);
        let document = decode(&source).unwrap();
        let mut definitions = document.global_parameters().clone();
        assert_eq!(
            definitions
                .rows
                .iter()
                .map(|row| row.name.as_str())
                .collect::<Vec<_>>(),
            [
                "Supply", "Upper", "Lower", "Load", "Trim", "Bias", "Series", "Parallel", "Total",
                "Output", "ErrorV", "Current"
            ]
        );
        assert_eq!(
            definitions.rows[9].value,
            "Supply*Parallel/(Series+Parallel)"
        );
        assert_eq!(checked::encode(&document).unwrap().0, source);
        definitions.rows[9].value = "Bias+1".into();
        let mut sheet = Sheet::holding(document);
        assert!(sheet.set_global_parameters(definitions.clone()));
        let (output, _) = checked::encode(sheet.document()).unwrap();
        assert_eq!(decode(&output).unwrap().global_parameters(), &definitions);
        let before = decode_container(&source).unwrap();
        let after = decode_container(&output).unwrap();
        assert_eq!(before.records.len(), after.records.len());
        for (old, new) in before.records.iter().zip(&after.records) {
            assert_eq!(old.tag, new.tag);
            assert_eq!(old.version, new.version);
            if old.tag == EMBEDDED_CIRCUIT_TAG {
                let old_list = read(old).unwrap().assignments.unwrap();
                let new_list = read(new).unwrap().assignments.unwrap();
                assert_eq!(&old.data[..old_list.start], &new.data[..new_list.start]);
                assert_eq!(&old.data[old_list.end..], &new.data[new_list.end..]);
            } else {
                assert_eq!(old, new);
            }
        }
    }

    #[test]
    fn native_global_parameters_preserve_attachments_and_the_unicode_trailer() {
        let source = example(PARAMETERS);
        let mut container = decode_container(&source).unwrap();
        let existing = container
            .records
            .iter_mut()
            .find(|record| record.tag == EMBEDDED_CIRCUIT_TAG)
            .unwrap();
        let trailer = [1, 0, 0, 0, 0xa9, 0x03];
        existing.version = 0x18;
        existing.data.extend(trailer);
        let range = read(existing).unwrap().assignments.unwrap();
        let first = range.start + 4;
        let attachment = first + 1 + usize::from(existing.data[first]);
        existing.data[attachment..attachment + 4].copy_from_slice(&0x0102_0304_u32.to_le_bytes());
        let loaded = decode(&encode_container(&container).unwrap()).unwrap();
        let mut definitions = loaded.global_parameters().clone();
        definitions.rows[0].value = "80".into();
        definitions.rows.swap(0, 1);
        let mut sheet = Sheet::holding(loaded);
        sheet.set_global_parameters(definitions);
        let (output, _) = checked::encode(sheet.document()).unwrap();
        let output = decode_container(&output).unwrap();
        let header = descriptor(&output.records);
        let parsed = read(header).unwrap();
        let entries = parsed.entries(header).unwrap();
        assert_eq!(entries[0].0.name, "Upper");
        assert_eq!(entries[0].1, 0);
        assert_eq!(entries[1].0.name, "Supply");
        assert_eq!(entries[1].0.value, "80");
        assert_eq!(entries[1].1, 0x0102_0304);
        assert_eq!(&header.data[parsed.assignments.unwrap().end..], &trailer);
    }

    #[test]
    fn native_global_parameters_extend_a_legacy_header_in_place() {
        let source = example("notes/legacy-header.tsc");
        let original = decode_container(&source).unwrap();
        let legacy = descriptor(&original.records);
        assert_eq!(legacy.version, 0x15);
        let mut sheet = Sheet::holding(decode(&source).unwrap());
        let mut definitions = sheet.document().global_parameters().clone();
        definitions
            .rows
            .push(GlobalParameterRow::new("Scale", "2", true));
        sheet.set_global_parameters(definitions);
        let (encoded, _) = checked::encode(sheet.document()).unwrap();
        let decoded = decode_container(&encoded).unwrap();
        let upgraded = descriptor(&decoded.records);
        assert_eq!(upgraded.version, 0x16);
        assert_eq!(&upgraded.data[..legacy.data.len()], &legacy.data);
        let reopened = decode(&encoded).unwrap();
        assert_eq!(reopened.global_parameters().rows[0].name, "Scale");
    }
}
