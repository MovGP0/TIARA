//! Native UART memo in the first string list of project record F403.
//! The four UTF-16 strings and the word preceding the lists belong to
//! other tools. Later lists and their item metadata are opaque here.
use super::{EMBEDDED_CIRCUIT_TAG, NativeRecord, Sheet, read_u16, saved_analysis_record};
use serde::{Deserialize, Serialize};
use std::ops::Range;
use tiara_formats::windows_1252::{ansi_byte, ansi_char};

#[cfg(test)]
#[path = "schematic_file_serial_tests.rs"]
mod tests;

pub(super) const TAG: u16 = 0xf403;
const INVALID: &str = "The native timed sequence has an unsupported layout.";
const LIMIT: usize = 256 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct SerialSequence {
    pub enabled: bool,
    pub text: String,
}

struct Memo<'a> {
    record: &'a NativeRecord,
    range: Range<usize>,
    sequence: SerialSequence,
}

fn take<'a>(data: &mut &'a [u8], n: usize) -> Result<&'a [u8], &'static str> {
    let (value, rest) = data.split_at_checked(n).ok_or(INVALID)?;
    *data = rest;
    Ok(value)
}

fn count(data: &mut &[u8]) -> Result<usize, &'static str> {
    let n = i32::from_le_bytes(take(data, 4)?.try_into().map_err(|_| INVALID)?);
    usize::try_from(n).map_err(|_| INVALID)
}

fn item<'a>(data: &mut &'a [u8]) -> Result<(&'a [u8], &'a [u8]), &'static str> {
    let length = count(data)?;
    Ok((take(data, length)?, take(data, 4)?))
}

fn read_memo(record: &NativeRecord) -> Result<Memo<'_>, &'static str> {
    if record.version != 0x11 {
        return Err("This TSC revision has no supported timed sequence.");
    }
    let mut data = record.data.as_slice();
    for _ in 0..4 {
        let units = count(&mut data)?;
        take(&mut data, units.checked_mul(2).ok_or(INVALID)?)?;
    }
    take(&mut data, 4)?;
    let start = record.data.len() - data.len();
    let mut sequence = SerialSequence::default();
    let entries = count(&mut data)?;
    if entries > LIMIT + 2 {
        return Err(INVALID);
    }
    for i in 0..entries {
        let (bytes, metadata) = item(&mut data)?;
        // Changing the number of lines could orphan unknown item data.
        if metadata != [0; 4]
            || bytes.len() > LIMIT
            || bytes.iter().any(|b| matches!(b, 0 | 10 | 13))
        {
            return Err(INVALID);
        }
        if i == 0 {
            sequence.enabled = match bytes {
                b"0" => false,
                b"1" => true,
                _ => return Err(INVALID),
            };
        } else {
            if i > 1 {
                sequence.text.push('\n');
            }
            sequence.text.extend(bytes.iter().copied().map(ansi_char));
            if sequence.text.len() > LIMIT {
                return Err(INVALID);
            }
        }
    }
    let end = record.data.len() - data.len();
    for _ in 0..3 {
        for _ in 0..count(&mut data)? {
            item(&mut data)?;
        }
    }
    if !data.is_empty() {
        return Err(INVALID);
    }
    Ok(Memo {
        record,
        range: start..end,
        sequence,
    })
}

impl Memo<'_> {
    fn replace(&self, sequence: &SerialSequence) -> Result<NativeRecord, &'static str> {
        let mut record = self.record.clone();
        let mut data = Vec::new();
        let lines = if sequence.text.is_empty() {
            0
        } else {
            sequence.text.split('\n').count()
        };
        data.extend(i32::try_from(lines + 1).map_err(|_| INVALID)?.to_le_bytes());
        data.extend(1_i32.to_le_bytes());
        data.push(if sequence.enabled { b'1' } else { b'0' });
        data.extend([0; 4]);
        for line in sequence.text.split('\n').take(lines) {
            let bytes = line
                .chars()
                .map(ansi_byte)
                .collect::<Option<Vec<_>>>()
                .ok_or("Native timed sequences require Windows-1252 text.")?;
            data.extend(
                i32::try_from(bytes.len())
                    .map_err(|_| INVALID)?
                    .to_le_bytes(),
            );
            data.extend(bytes);
            data.extend([0; 4]);
        }
        record.data.splice(self.range.clone(), data);
        if &read_memo(&record)?.sequence != sequence {
            return Err(INVALID);
        }
        Ok(record)
    }
}

fn memo(sheet: &Sheet) -> Result<Option<Memo<'_>>, String> {
    if sheet
        .scope_path()
        .iter()
        .any(|s| matches!(s, crate::schematic_document::ScopeStep::Selection(_)))
    {
        return Err("Return to the owning sheet to edit timed sequences.".into());
    }
    let document = sheet.document();
    let Some(source) = document.native_source() else {
        return Ok(None);
    };
    if sheet.inside_macro() || read_u16(source, 11) == Some(EMBEDDED_CIRCUIT_TAG) {
        return Err("Native timed sequences belong to the main circuit.".into());
    }
    let record = saved_analysis_record(document, TAG, "Serial monitor")?
        .ok_or("This TSC has no timed sequence record.")?;
    Ok(Some(read_memo(record)?))
}

impl Sheet {
    /// Read the current sheet's memo without starting a UART connection.
    ///
    /// # Errors
    /// The scope or native record cannot safely own a sequence.
    pub fn serial_sequence(&self) -> Result<SerialSequence, String> {
        if let Some(native) = memo(self)? {
            return Ok(native.sequence);
        }
        let sequence = self.document().draft_sequence.as_deref();
        if sequence.is_some_and(|s| s.text.len() > LIMIT) {
            return Err("Timed sequence exceeds 256 KiB.".into());
        }
        Ok(sequence.cloned().unwrap_or_default())
    }

    /// Store the validated memo in a single undo step.
    ///
    /// # Errors
    /// Reject ambiguous records, transient scopes and unrepresentable text.
    pub fn set_serial_sequence(&mut self, sequence: SerialSequence) -> Result<(), String> {
        if sequence.text.len() > LIMIT {
            return Err("Timed sequence exceeds 256 KiB.".into());
        }
        if let Some(native) = memo(self)? {
            if native.sequence != sequence {
                let updated = native.replace(&sequence)?;
                self.set_native_analysis_records([updated]);
            }
        } else {
            self.set_draft_sequence(sequence);
        }
        Ok(())
    }
}
