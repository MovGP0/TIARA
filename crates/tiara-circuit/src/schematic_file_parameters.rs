//! The four component parameters in the first native name-index table.
//!
//! The BOM and property editor read keys 0 through 3 from the text itself.
//! The companion word is independent of the key, as is the later swap table.

use std::ops::Range;

use tiara_formats::windows_1252::{ansi_byte, ansi_char};

use super::{Error, NativeRecord, properties, stock};

const KEYS: &[u8; 4] = b"0123";
// The one-byte length includes the key, separator and trailing NUL.
const MAX_VALUE: usize = u8::MAX as usize - 3;

pub fn validate(values: &[String; 4]) -> Result<(), String> {
    for (number, value) in (1..).zip(values) {
        for (index, ch) in value.chars().enumerate() {
            if index >= MAX_VALUE {
                return Err(format!("Parameter {number} exceeds {MAX_VALUE} bytes."));
            }
            if ch.is_control() || ansi_byte(ch).is_none() {
                return Err(format!(
                    "Parameter {number} requires printable Windows-1252 characters."
                ));
            }
        }
    }
    Ok(())
}

// Only classes with a known common property envelope. In particular a macro
// inserts its own payload before the table. Its children have separate records.
pub(super) fn tag_supported(tag: u16) -> bool {
    tag != super::GROUND_RECORD_TAG
        && (crate::stock_components::code_for_native_tag(tag).is_some()
            || super::digital::symbol_code(tag).is_some()
            || matches!(
                tag,
                super::potentiometer::TAG
                    | super::adder::TAG
                    | super::multiplier::TAG
                    | 0x0229
                    | 0x022d
                    | 0x0235
                    | 0x027e
                    | 0x02a6
                    | 0x0664
            ))
}

struct Table {
    range: Range<usize>,
    values: [String; 4],
    // Only the four recognized keys. Retain their physical order.
    rows: Vec<(usize, Range<usize>)>,
}

fn table(tag: u16, version: u16, body: &[u8]) -> Option<Table> {
    if !tag_supported(tag) || stock::is_legacy(tag, version, body) {
        return None;
    }
    let range = properties::parameter_table(version, body)?;
    let mut remaining = body.get(range.start + 4..range.end)?;
    let mut values = [const { String::new() }; 4];
    let mut rows = Vec::new();
    while !remaining.is_empty() {
        let start = range.end - remaining.len();
        let (text, rest) = properties::short_string(remaining)?;
        remaining = rest.get(4..)?;
        let delimiter = text.iter().position(|&b| b == b'|')?;
        let key = &text[..delimiter];
        // Non-numeric or overflowing keys can alias zero in the native reader.
        // Leave the entire record untouched in that case.
        if key.is_empty()
            || !key.iter().all(u8::is_ascii_digit)
            || (key.len() > 1 && key[0] == b'0')
        {
            return None;
        }
        let index = std::str::from_utf8(key).ok()?.parse::<i32>().ok()?;
        let index = usize::try_from(index).ok()?;
        if let Some(value) = values.get_mut(index) {
            // The property view uses the first match, the BOM the last.
            if rows.iter().any(|(old, _)| *old == index) {
                return None;
            }
            value.extend(text[delimiter + 1..].iter().copied().map(ansi_char));
            rows.push((index, start..range.end - remaining.len()));
        }
    }
    validate(&values).ok()?;
    Some(Table {
        range,
        values,
        rows,
    })
}

pub(super) fn parameters(tag: u16, version: u16, body: &[u8]) -> Option<[String; 4]> {
    Some(table(tag, version, body)?.values)
}

fn append_row(data: &mut Vec<u8>, index: usize, value: &str, companion: &[u8]) -> Option<()> {
    data.push(u8::try_from(value.chars().count() + 3).ok()?);
    data.extend([KEYS[index], b'|']);
    for ch in value.chars() {
        data.push(ansi_byte(ch)?);
    }
    data.push(0);
    data.extend_from_slice(companion);
    Some(())
}

impl Table {
    fn encode(&self, body: &[u8], values: &[String; 4]) -> Option<Vec<u8>> {
        let mut count = super::read_u32(body, self.range.start)?;
        let mut encoded = vec![0; 4];
        let mut at = self.range.start + 4;
        let mut present = [false; 4];
        for (index, row) in &self.rows {
            present[*index] = true;
            if self.values[*index] == values[*index] {
                continue;
            }
            // Copy all intervening bytes, including any unknown keys.
            encoded.extend_from_slice(&body[at..row.start]);
            if values[*index].is_empty() {
                count = count.checked_sub(1)?;
            } else {
                append_row(
                    &mut encoded,
                    *index,
                    &values[*index],
                    &body[row.end - 4..row.end],
                )?;
            }
            at = row.end;
        }
        encoded.extend_from_slice(&body[at..self.range.end]);
        for (index, value) in values.iter().enumerate() {
            if !present[index] && !value.is_empty() {
                append_row(&mut encoded, index, value, &[0; 4])?;
                count = count.checked_add(1)?;
            }
        }
        encoded[..4].copy_from_slice(&count.to_le_bytes());
        Some(encoded)
    }
}

pub(super) fn write_parameters(
    record: &mut NativeRecord,
    values: &[String; 4],
) -> Result<(), Error> {
    validate(values).map_err(|_| Error::NativeWriteUnsupported)?;
    let (_, at) = super::component_label(record.version, &record.data)
        .ok_or(Error::NativeWriteUnsupported)?;
    let body = &record.data[at..];
    let original = table(record.tag, record.version, body).ok_or(Error::NativeWriteUnsupported)?;
    if &original.values != values {
        let encoded = original
            .encode(body, values)
            .ok_or(Error::NativeWriteUnsupported)?;
        record
            .data
            .splice(at + original.range.start..at + original.range.end, encoded);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAPTION_END: usize = 13;
    const TABLE_START: usize = CAPTION_END + 18;

    fn record(rows: &[(&[u8], i32)]) -> NativeRecord {
        let mut data = vec![0; CAPTION_END + 6];
        data.extend([1, 0, 1, 0]); // Instance id and package
        data.extend([0; 8]); // Flags and empty list of property indices
        data.extend(u32::try_from(rows.len()).unwrap_or_default().to_le_bytes());
        for &(text, companion) in rows {
            data.push(u8::try_from(text.len() + 1).unwrap_or_default());
            data.extend_from_slice(text);
            data.push(0);
            data.extend(companion.to_le_bytes());
        }
        data.extend([0, 1, 0, 0, 0, 0xff]); // Flag, unit, model
        data.extend(1_u32.to_le_bytes());
        data.extend(b"\x052:1,\0"); // Unrelated package swap
        data.extend(77_i32.to_le_bytes());
        data.extend([0; 21]);
        data.extend([1, 0]);
        data.extend([0; 6]);
        data.extend([1, 0, 0, 1, 0xaa, 0xbb]);
        NativeRecord {
            tag: 0x022d,
            version: 0x46,
            data,
        }
    }

    fn read(source: &NativeRecord) -> Option<[String; 4]> {
        parameters(source.tag, source.version, &source.data[CAPTION_END..])
    }

    #[test]
    fn editing_preserves_order_unknown_keys_companions_and_swaps() -> Result<(), Error> {
        let mut source = record(&[(b"2|A|B", 3), (b"10|extra", -4), (b"0|part", 17)]);
        assert_eq!(
            read(&source),
            Some(["part", "", "A|B", ""].map(String::from))
        );
        let values = ["new", "€", "", "©"].map(String::from);
        write_parameters(&mut source, &values)?;
        assert_eq!(read(&source), Some(values));
        let expected = record(&[
            (b"10|extra", -4),
            (b"0|new", 17),
            (b"1|\x80", 0),
            (b"3|\xa9", 0),
        ]);
        assert_eq!(source.data, expected.data);
        Ok(())
    }

    #[test]
    fn all_four_keys_can_be_added_and_cleared_on_a_passive() -> Result<(), Error> {
        let mut source = record(&[]);
        source.tag = 0x020a;
        let original = source.data.clone();
        let values = ["one".into(), "two".into(), "three".into(), "é".repeat(252)];
        write_parameters(&mut source, &values)?;
        assert_eq!(read(&source), Some(values));
        write_parameters(&mut source, &[const { String::new() }; 4])?;
        assert_eq!(source.data, original);
        Ok(())
    }

    #[test]
    fn invalid_changes_leave_the_source_intact() {
        let mut source = record(&[(b"1|keep", -3)]);
        let original = source.data.clone();
        for bad in ["µ".repeat(253), "🛰".into(), "a\0b".into(), "x\ny".into()] {
            let values = [bad, "new".into(), String::new(), String::new()];
            assert!(write_parameters(&mut source, &values).is_err());
            assert_eq!(source.data, original);
        }
    }

    #[test]
    fn malformed_or_ambiguous_tables_are_not_editable() {
        for bad in [
            b"0|again".as_slice(),
            b"00|bad",
            b"one|bad",
            b"2",
            b"1|a\0b",
            b"99999999999|bad",
        ] {
            let mut source = record(&[(b"0|first", 1), (bad, 2)]);
            assert!(read(&source).is_none());
            let original = source.data.clone();
            assert!(
                write_parameters(&mut source, &["replacement", "", "", ""].map(String::from))
                    .is_err()
            );
            assert_eq!(source.data, original);
        }
        let mut source = record(&[(b"3|ok", 1)]);
        source.data[TABLE_START + 9] = 1; // Missing string terminator
        assert!(read(&source).is_none());
        source.data[TABLE_START..TABLE_START + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(read(&source).is_none());
        let mut truncated = record(&[]);
        truncated.data.truncate(TABLE_START + 4);
        assert!(read(&truncated).is_none());
    }

    #[test]
    fn requires_a_supported_component_and_revision() {
        let source = record(&[]);
        let body = &source.data[CAPTION_END..];
        for tag in [0x0100, 0x0203, 0x023a, 0x02a2, 0xf000] {
            assert!(parameters(tag, source.version, body).is_none());
        }
        for version in [0x23, 0x48] {
            assert!(parameters(source.tag, version, body).is_none());
        }
        let mut legacy = vec![0; 3];
        legacy.extend([1, 0]);
        legacy.extend([0; 27]);
        legacy.extend(1_u32.to_le_bytes());
        legacy.extend(b"\x041|X\0");
        legacy.extend(0_i32.to_le_bytes());
        assert_eq!(
            parameters(0x020a, 0x24, &legacy),
            Some(["", "X", "", ""].map(String::from))
        );
    }
}
