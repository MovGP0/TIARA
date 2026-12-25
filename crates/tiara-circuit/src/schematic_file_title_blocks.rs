//! Native title block records. `FUN_010bb4e0` and `FUN_010bb580` use two
//! string lists after the signed position, followed by the alignment byte.
//! Keep unknown revisions and extra object metadata opaque.
use super::{Error, NativeRecord};
use crate::schematic_document::TitleData;
use std::collections::BTreeSet;

pub(super) const TAG: u16 = 0x0108;
const VERSION: u16 = 0x0101;
const MAX_ROWS: usize = 4096;
const MAX_BYTES: usize = 2 * 1024 * 1024;

fn number(input: &mut &[u8]) -> Option<usize> {
    usize::try_from(u32::from_le_bytes(input.split_off(..4)?.try_into().ok()?)).ok()
}

fn rows(input: &mut &[u8]) -> Option<Vec<String>> {
    let count = number(input)?;
    if count > MAX_ROWS {
        return None;
    }
    (0..count)
        .map(|_| {
            let bytes = number(input)?.checked_mul(2)?;
            let units = input
                .split_off(..bytes)?
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(u16::from_le_bytes);
            let text = char::decode_utf16(units)
                .collect::<Result<String, _>>()
                .ok()?;
            (number(input)? == 0).then_some(text)
        })
        .collect()
}

pub(super) fn project(record: &NativeRecord) -> Option<TitleData> {
    if record.tag != TAG || record.version != VERSION || record.data.len() > MAX_BYTES {
        return None;
    }
    let mut input = record.data.as_slice();
    let x = i16::from_le_bytes(input.split_off(..2)?.try_into().ok()?);
    let y = i16::from_le_bytes(input.split_off(..2)?.try_into().ok()?);
    let template = rows(&mut input)?;
    let mut seen = BTreeSet::new();
    let mut fields = Vec::new();
    for row in rows(&mut input)? {
        let (key, value) = row.split_once('=')?;
        let index = key.strip_prefix('F')?.parse::<u16>().ok()?;
        if !seen.insert(index) || key != format!("F{index}") {
            return None;
        }
        fields.push((index, value.to_owned()));
    }
    match input {
        [alignment @ 0..=4] => Some(TitleData {
            anchor: [x, y],
            template,
            fields,
            alignment: *alignment,
        }),
        _ => None,
    }
}

fn append<'a>(
    data: &mut Vec<u8>,
    rows: impl ExactSizeIterator<Item = &'a String>,
) -> Result<(), Error> {
    let number = |size| {
        u32::try_from(size)
            .map(u32::to_le_bytes)
            .map_err(|_| Error::NativeWriteUnsupported)
    };
    if rows.len() > MAX_ROWS {
        return Err(Error::NativeWriteUnsupported);
    }
    data.extend(number(rows.len())?);
    for row in rows {
        let len = row.encode_utf16().count();
        if len > MAX_BYTES / 2 || data.len() + 8 + len * 2 > MAX_BYTES {
            return Err(Error::NativeWriteUnsupported);
        }
        data.extend(number(len)?);
        data.extend(row.encode_utf16().flat_map(u16::to_le_bytes));
        data.extend([0; 4]);
    }
    Ok(())
}

pub(super) fn encode(block: &TitleData) -> Result<NativeRecord, Error> {
    let mut data: Vec<_> = block
        .anchor
        .into_iter()
        .flat_map(i16::to_le_bytes)
        .collect();
    append(&mut data, block.template.iter())?;
    let fields = block
        .fields
        .iter()
        .map(|(i, value)| format!("F{i}={value}"))
        .collect::<Vec<_>>();
    append(&mut data, fields.iter())?;
    data.push(block.alignment);
    let record = NativeRecord {
        tag: TAG,
        version: VERSION,
        data,
    };
    if project(&record).as_ref() != Some(block) {
        return Err(Error::NativeWriteUnsupported);
    }
    Ok(record)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schematic_document::Sheet;
    use crate::schematic_file::{checked, decode, decode_container};

    #[test]
    fn native_title_block_lists_and_placement_round_trip() -> Result<(), Box<dyn std::error::Error>>
    {
        let data = TitleData {
            anchor: [-23, 17],
            alignment: 4,
            template: vec!["VER=1.2".into(), "Text0=0,0,1,Ω".into()],
            fields: vec![(2, "A4".into()), (0, "V=5 🧪".into())],
        };
        let record = encode(&data)?;
        for len in 0..record.data.len() {
            let mut short = record.clone();
            short.data.truncate(len);
            assert!(project(&short).is_none());
        }
        let mut future = record;
        future.version += 1;
        assert!(project(&future).is_none());
        let mut sheet = Sheet::default();
        sheet.place("R", crate::schematic_document::Point::default());
        sheet
            .set_title_block(None, data.clone())
            .ok_or("no insertion")?;
        let (bytes, _) = checked::encode(sheet.document())?;
        let loaded = decode(&bytes)?;
        assert_eq!(loaded.title_blocks()[0].data, data);
        let mut reopened = Sheet::holding(loaded);
        reopened.select(reopened.document().title_blocks()[0].id, false);
        reopened.delete_selection();
        let (bytes, _) = checked::encode(reopened.document())?;
        assert!(decode(&bytes)?.title_blocks().is_empty());
        Ok(())
    }

    #[test]
    fn native_title_block_keeps_template_and_unsorted_field_order()
    -> Result<(), Box<dyn std::error::Error>> {
        let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("images/titles.tsc");
        let bytes = std::fs::read(path)?;
        let container = decode_container(&bytes)?;
        let source = container
            .records
            .iter()
            .find(|r| r.tag == TAG)
            .ok_or("missing title block")?;
        let block = project(source).ok_or("unsupported title record")?;
        assert_eq!(&encode(&block)?, source);
        assert_eq!(
            block.fields,
            [
                (0, "Probe Δ".into()),
                (2, "3".into()),
                (1, "A4".into()),
                (3, "A".into())
            ]
        );
        let mut sheet = Sheet::holding(decode(&bytes)?);
        assert_eq!(sheet.document().title_blocks()[0].data, block);
        let mut changed = block;
        changed.fields[0].1 = "New title".to_owned();
        let id = sheet.document().title_blocks()[0].id;
        assert_eq!(sheet.set_title_block(Some(id), changed.clone()), Some(id));
        let (updated, _) = checked::encode(sheet.document())?;
        let updated = decode(&updated)?;
        assert_eq!(updated.title_blocks()[0].data, changed);
        assert_eq!(
            updated.title_blocks()[1..],
            sheet.document().title_blocks()[1..]
        );
        Ok(())
    }
}
