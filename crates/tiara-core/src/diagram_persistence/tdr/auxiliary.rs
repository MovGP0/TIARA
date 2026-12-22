use std::io;

use super::{
    AUXILIARY, AUXILIARY_DEFINITION, ArchiveText, Object, ObjectKind, PROVIDER_DATA, Record,
    Signals, field_at, invalid, obss, read_utf16, require_record, u32_at,
};

#[derive(Debug, PartialEq, Eq)]
pub struct AuxiliaryStream<'a> {
    pub definitions: Vec<AuxiliaryDefinition<'a>>,
    /// Original bytes of the auxiliary sample stream following the definitions.
    pub data: &'a [u8],
}

#[derive(Debug, PartialEq, Eq)]
pub struct AuxiliaryDefinition<'a> {
    pub name: ArchiveText<'a>,
    pub row_width_bytes: u16,
    /// Descriptor bytes in their saved revision and order.
    pub descriptors: &'a [u8],
}

impl<'a> Object<'a> {
    /// Return the auxiliary definitions and their saved sample data.
    ///
    /// # Errors
    /// Rejects inconsistent list counts, unsupported revisions and incomplete fields.
    pub fn auxiliary_stream(&self) -> io::Result<Option<AuxiliaryStream<'a>>> {
        let ObjectKind::Provider {
            signals: Signals::Analog,
            signal_count,
            ..
        } = self.kind
        else {
            return Ok(None);
        };
        let records = self
            .records
            .get(3..)
            .and_then(|records| records.get(signal_count..))
            .ok_or_else(|| invalid("TDR analog provider is missing its primary data."))?;
        if records.is_empty() {
            return Ok(None);
        }
        let [header, definitions @ .., data] = records else {
            return Err(invalid("TDR auxiliary stream is missing its sample data."));
        };
        if definition_count(*header)? != definitions.len() {
            return Err(invalid(
                "TDR auxiliary definition count does not match the list.",
            ));
        }
        let data = stream_data(*data)?;
        let definitions = definitions
            .iter()
            .copied()
            .map(read_definition)
            .collect::<io::Result<_>>()?;
        Ok(Some(AuxiliaryStream { definitions, data }))
    }
}

pub(super) fn read_records<'a>(
    records: &mut impl Iterator<Item = io::Result<Record<'a>>>,
    owned: &mut Vec<Record<'a>>,
) -> io::Result<()> {
    // FUN_01CC00E0 reads the registered list and its members before opening
    // the auxiliary stream. The definitions do not count as top-level objects.
    let header = require_record(records, AUXILIARY)?;
    let count = definition_count(header)?;
    owned.push(header);
    for _ in 0..count {
        let definition = require_record(records, AUXILIARY_DEFINITION)?;
        read_definition(definition)?;
        owned.push(definition);
    }
    let data = require_record(records, PROVIDER_DATA)?;
    stream_data(data)?;
    owned.push(data);
    Ok(())
}

fn definition_count(record: Record<'_>) -> io::Result<usize> {
    // FUN_01D34DC0 reads three 32-bit list fields, starting with the item count.
    if record.tag != AUXILIARY || record.revision != 0x10 || record.payload.len() != 12 {
        return Err(invalid("Invalid TDR auxiliary list header."));
    }
    usize::try_from(u32_at(record, 0)?).map_err(invalid)
}

fn stream_data(record: Record<'_>) -> io::Result<&[u8]> {
    if record.tag != PROVIDER_DATA || record.revision != 0x10 {
        return Err(invalid("Unsupported TDR auxiliary data record."));
    }
    Ok(record.payload)
}

fn read_definition(record: Record<'_>) -> io::Result<AuxiliaryDefinition<'_>> {
    if record.tag != AUXILIARY_DEFINITION || !(0x10..=0x12).contains(&record.revision) {
        return Err(invalid(format!(
            "Unsupported TDR auxiliary definition 0x{:04X}:0x{:04X}.",
            record.tag, record.revision
        )));
    }
    // FUN_01CBF9D0 reads the name and two words, followed by the descriptor list.
    let mut at = 0;
    let name = if record.revision < 0x12 {
        ArchiveText::Legacy(obss::read_string_bytes(record.payload, &mut at).map_err(invalid)?)
    } else {
        ArchiveText::Unicode(read_utf16(record, &mut at)?)
    };
    let row_width_bytes = u16::from_le_bytes(field_at(record, at + 2)?);
    let [count] = field_at(record, at + 4)?;
    let count = usize::from(count);
    let size = match (record.revision, count) {
        (_, 0) => 0,
        (0x10, count) => 3 * (count + 1),
        (_, count) => 4 * count,
    };
    let descriptors = &record.payload[at + 5..];
    if descriptors.len() != size {
        return Err(invalid(
            "TDR auxiliary descriptor count does not match the definition size.",
        ));
    }
    Ok(AuxiliaryDefinition {
        name,
        row_width_bytes,
        descriptors,
    })
}
