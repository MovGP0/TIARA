//! Native Post-processor definitions in the analysis record stream.
//! Record 0xf400 has a counted list. Only the name changed to UTF-16 at
//! revision 0x11. Each expression is a list of short strings with object IDs.
//! Keep layouts we cannot interpret opaque, including unknown analysis modes.

use std::collections::BTreeMap;

use super::{END_RECORD_TAG, Error, NativeRecord, latin1};
use crate::schematic_document::SavedCurve;

const TAG: u16 = 0xf400;
type Curves = BTreeMap<String, Vec<SavedCurve>>;

struct Entry<'a> {
    original: &'a [u8],
    curve: Option<(&'static str, SavedCurve)>,
}

fn take<'a>(input: &mut &'a [u8], size: usize) -> Option<&'a [u8]> {
    let (data, rest) = input.split_at_checked(size)?;
    *input = rest;
    Some(data)
}

fn count(input: &mut &[u8]) -> Option<usize> {
    usize::try_from(u32::from_le_bytes(take(input, 4)?.try_into().ok()?)).ok()
}

fn expression(input: &mut &[u8]) -> Option<String> {
    let size = usize::from(take(input, 1)?[0]);
    let text = take(input, size)?.strip_suffix(&[0])?;
    if text.contains(&0) || count(input)? != 0 {
        return None;
    }
    Some(latin1(text))
}

fn entries(record: &NativeRecord) -> Option<Vec<Entry<'_>>> {
    let mut input = record.data.as_slice();
    let mut result = Vec::new();
    if !matches!(record.version, 0x10 | 0x11) {
        return None;
    }
    for _ in 0..count(&mut input)? {
        let start = input;
        let length = count(&mut input)?;
        let name = if record.version == 0x10 {
            latin1(take(&mut input, length)?)
        } else {
            let bytes = take(&mut input, length.checked_mul(2)?)?;
            let units: Vec<_> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(u16::from_le_bytes)
                .collect();
            String::from_utf16(&units).ok()?
        };
        let flags = take(&mut input, 3)?;
        if count(&mut input)? != 1 {
            return None;
        }
        let first = expression(&mut input)?;
        let second = match count(&mut input)? {
            0 => None,
            1 => Some(expression(&mut input)?),
            _ => return None,
        };
        let key = match take(&mut input, 1)?[0] {
            2 => Some("sweep"),
            3 => Some("time"),
            // Both native revisions use mode 4 for single AC equations.
            // Modes 7 and 8 also contain (s) references. Keep them opaque.
            4 if second.is_none() => Some("frequency"),
            _ => None,
        };
        let curve = key
            .filter(|_| flags == [1, u8::from(second.is_some()), 0])
            .map(|key| {
                let (expression, x_expression) = match second {
                    Some(y) => (y, Some(first)),
                    None => (first, None),
                };
                (
                    key,
                    SavedCurve {
                        name,
                        expression,
                        x_expression,
                        inputs: Vec::new(),
                    },
                )
            });
        result.push(Entry {
            original: &start[..start.len() - input.len()],
            curve,
        });
    }
    input.is_empty().then_some(result)
}

pub(super) fn read(records: &[NativeRecord]) -> Curves {
    let mut records = records.iter().filter(|r| r.tag == TAG);
    let mut curves = Curves::new();
    if let Some(items) = records.next().and_then(entries)
        && records.next().is_none()
    {
        for (key, curve) in items.into_iter().filter_map(|entry| entry.curve) {
            curves.entry(key.to_owned()).or_default().push(curve);
        }
    }
    curves
}

// Native formulas refer to signals by name. The draft's extra signal binding
// diagnostics are not serialized into the native expression fields.
pub(super) fn matches(original: &Curves, requested: &Curves) -> bool {
    original.len() == requested.len()
        && original.iter().all(|(key, group)| {
            requested.get(key).is_some_and(|other| {
                group.len() == other.len() && group.iter().zip(other).all(|(a, b)| same_curve(a, b))
            })
        })
}

fn same_curve(a: &SavedCurve, b: &SavedCurve) -> bool {
    a.name == b.name && a.expression == b.expression && a.x_expression == b.x_expression
}

fn write_count(output: &mut Vec<u8>, size: usize) -> Result<(), Error> {
    output.extend(
        u32::try_from(size)
            .map_err(|_| Error::NativeWriteUnsupported)?
            .to_le_bytes(),
    );
    Ok(())
}

fn narrow(text: &str) -> Result<Vec<u8>, Error> {
    text.chars()
        .map(|ch| {
            u8::try_from(ch).ok().filter(|b| *b != 0).ok_or_else(|| {
                Error::Corrupt(
                    "This formula cannot be represented in the native circuit character set."
                        .into(),
                )
            })
        })
        .collect()
}

fn write_entry(
    output: &mut Vec<u8>,
    version: u16,
    key: &str,
    curve: &SavedCurve,
) -> Result<(), Error> {
    if version == 0x10 {
        let name = narrow(&curve.name)?;
        write_count(output, name.len())?;
        output.extend(name);
    } else {
        write_count(output, curve.name.encode_utf16().count())?;
        output.extend(curve.name.encode_utf16().flat_map(u16::to_le_bytes));
    }
    output.extend([1, u8::from(curve.x_expression.is_some()), 0]);
    for text in curve
        .x_expression
        .iter()
        .chain(std::iter::once(&curve.expression))
    {
        let field = narrow(text)?;
        let size = u8::try_from(field.len() + 1).map_err(|_| {
            Error::Corrupt(
                "Each native TSC formula expression can contain at most 254 bytes.".into(),
            )
        })?;
        write_count(output, 1)?;
        output.push(size);
        output.extend(field);
        output.push(0);
        write_count(output, 0)?;
    }
    if curve.x_expression.is_none() {
        write_count(output, 0)?;
    }
    output.push(match key {
        "sweep" => 2,
        "time" => 3,
        "frequency" if curve.x_expression.is_none() => 4,
        _ => return Err(Error::NativeWriteUnsupported),
    });
    Ok(())
}

pub(super) fn update(records: &mut Vec<NativeRecord>, requested: &Curves) -> Result<(), Error> {
    if matches(&read(records), requested) {
        return Ok(());
    }
    let mut positions = records.iter().enumerate().filter(|(_, r)| r.tag == TAG);
    let existing = positions.next();
    if positions.next().is_some() {
        return Err(Error::Corrupt(
            "Multiple native formula lists cannot be edited safely.".into(),
        ));
    }
    let version = existing.map_or(0x11, |(_, r)| r.version);
    let items = if let Some((_, record)) = existing {
        entries(record).ok_or_else(|| {
            Error::Corrupt("The native formula list has an unsupported layout.".into())
        })?
    } else {
        Vec::new()
    };
    let mut remaining: BTreeMap<_, _> = requested
        .iter()
        .map(|(key, curves)| (key.as_str(), curves.iter()))
        .collect();
    let mut data = Vec::new();
    write_count(
        &mut data,
        items.iter().filter(|e| e.curve.is_none()).count()
            + requested.values().map(Vec::len).sum::<usize>(),
    )?;
    for entry in items {
        if let Some((key, original)) = entry.curve {
            let Some(curve) = remaining.get_mut(key).and_then(Iterator::next) else {
                continue;
            };
            if !same_curve(&original, curve) {
                write_entry(&mut data, version, key, curve)?;
                continue;
            }
        }
        data.extend(entry.original);
    }
    for (key, group) in remaining {
        for curve in group {
            write_entry(&mut data, version, key, curve)?;
        }
    }
    if let Some((index, _)) = existing {
        records[index].data = data;
    } else {
        let index = records
            .iter()
            .position(|r| r.tag > TAG || r.tag == END_RECORD_TAG)
            .unwrap_or(records.len());
        records.insert(
            index,
            NativeRecord {
                tag: TAG,
                version,
                data,
            },
        );
    }
    Ok(())
}

#[cfg(test)]
#[path = "schematic_file_curves_tests.rs"]
mod tests;
