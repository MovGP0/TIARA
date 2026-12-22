use std::io;

use crate::diagram_axis::AxisRange;

use super::{
    Archive, DEFAULT_PROVIDER_SAMPLE_RATE, OBJECT_COUNT, Object, ObjectKind, PROVIDER,
    PROVIDER_SIGNALS, Record, decode, invalid, obss,
};

pub(super) struct OwnedRecord {
    pub tag: u16,
    pub revision: u16,
    pub payload: Vec<u8>,
}

impl OwnedRecord {
    pub const fn record(&self) -> Record<'_> {
        Record {
            tag: self.tag,
            revision: self.revision,
            payload: self.payload.as_slice(),
        }
    }
}

/// Owns the payloads of a newly built sample provider.
pub struct NewSampleProvider {
    pub(super) kind: ObjectKind,
    pub(super) records: Vec<OwnedRecord>,
}

impl NewSampleProvider {
    /// Borrows the provider for inclusion in a native archive.
    #[must_use]
    pub fn as_object(&self) -> Object<'_> {
        Object {
            kind: self.kind,
            records: self.records.iter().map(OwnedRecord::record).collect(),
        }
    }
}

pub(super) fn provider_root(id: u32) -> io::Result<OwnedRecord> {
    provider_root_at_sample_rate(id, DEFAULT_PROVIDER_SAMPLE_RATE)
}

pub(super) fn provider_root_at_sample_rate(id: u32, sample_rate: u32) -> io::Result<OwnedRecord> {
    i16::try_from(id).map_err(invalid)?;
    let mut payload = id.to_le_bytes().to_vec();
    // FUN_01CC3FD0 writes the audio rate after the two 16-bit provider fields.
    payload.extend(sample_rate.to_le_bytes());
    for value in [1.0_f64, 50.0, 0.0, 1.0] {
        payload.extend(value.to_le_bytes());
    }
    payload.push(0); // No auxiliary list follows the primary data.
    Ok(OwnedRecord {
        tag: PROVIDER,
        revision: 0x14,
        payload,
    })
}

pub(super) fn provider_list(count: usize, mode: u8) -> io::Result<OwnedRecord> {
    let mut payload = u32::try_from(count)
        .map_err(invalid)?
        .to_le_bytes()
        .to_vec();
    payload.extend(5_000_u32.to_le_bytes());
    payload.extend(1_000_u32.to_le_bytes());
    payload.push(mode);
    write_utf16(&mut payload, "")?;
    Ok(OwnedRecord {
        tag: PROVIDER_SIGNALS,
        revision: 0x12,
        payload,
    })
}

pub(super) fn write_utf16(payload: &mut Vec<u8>, text: &str) -> io::Result<()> {
    if text.contains('\0') {
        return Err(invalid("TDR Unicode text cannot contain NUL."));
    }
    let size = u32::try_from(text.encode_utf16().count()).map_err(invalid)?;
    payload.extend(size.to_le_bytes());
    payload.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    Ok(())
}

pub(super) fn short_text(text: &[u8]) -> io::Result<Vec<u8>> {
    if text.len() > 254 || text.contains(&0) {
        return Err(invalid(
            "TDR legacy text is limited to 254 bytes without NUL.",
        ));
    }
    let length = u8::try_from(text.len() + 1).map_err(invalid)?;
    let mut encoded = Vec::with_capacity(text.len() + 2);
    encoded.push(length);
    encoded.extend_from_slice(text);
    encoded.push(0);
    Ok(encoded)
}

pub(super) fn signal_base(
    name: &str,
    coordinate: Option<AxisRange>,
    shape: u8,
    count: usize,
    signal_id: u16,
) -> io::Result<Vec<u8>> {
    // FUN_01CC08F0 writes the current UTF-16 signal header common to all providers.
    let mut payload = vec![0];
    write_utf16(&mut payload, name)?;
    payload.push(1);
    let coordinates = coordinate.unwrap_or(AxisRange::new(0.0, 0.0));
    payload.extend(coordinates.minimum.to_le_bytes());
    payload.extend(coordinates.maximum.to_le_bytes());
    // FUN_01CC0A60 marks an unset extent. FUN_01ABC400 uses the sample
    // shape to select the native curve implementation.
    payload.extend([u8::from(coordinate.is_none()), shape]);
    payload.extend(u32::try_from(count).map_err(invalid)?.to_le_bytes());
    payload.extend(signal_id.to_le_bytes());
    Ok(payload)
}

/// Serialize the original header and records, preserving compound records and
/// opaque payloads in their saved order.
///
/// # Errors
/// Rejects invalid record framing, objects inconsistent with their records, and
/// sizes that cannot be represented in the native format.
pub fn encode(archive: &Archive<'_>) -> io::Result<Vec<u8>> {
    let mut bytes = obss::MAGIC.to_vec();
    bytes.extend(archive.container_revision.to_le_bytes());
    append_record(&mut bytes, archive.header)?;
    let count = u32::try_from(archive.objects.len())
        .map_err(invalid)?
        .to_le_bytes();
    append_record(
        &mut bytes,
        Record {
            tag: OBJECT_COUNT,
            revision: 0x10,
            payload: &count,
        },
    )?;
    for object in &archive.objects {
        for &record in &object.records {
            append_record(&mut bytes, record)?;
        }
    }
    append_record(
        &mut bytes,
        Record {
            tag: obss::END_TAG,
            revision: 0,
            payload: &[],
        },
    )?;
    if decode(&bytes)? != *archive {
        return Err(invalid(
            "TDR archive objects do not match their stored records.",
        ));
    }
    Ok(bytes)
}

fn append_record(bytes: &mut Vec<u8>, record: Record<'_>) -> io::Result<()> {
    let length = u32::try_from(record.payload.len()).map_err(invalid)?;
    bytes.extend(record.tag.to_le_bytes());
    bytes.extend(record.revision.to_le_bytes());
    bytes.extend(length.to_le_bytes());
    bytes.extend_from_slice(record.payload);
    Ok(())
}
