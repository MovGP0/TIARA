use std::io::{self, Cursor};

use super::super::{NativeAnalysisParameterRecord, StructuredParameterMetadata};
use super::{AnsiTextCodec, MAX_FILE_SIZE, invalid, text};

/// Writes the source-backed revision 24 configuration and UTF-16 comment.
/// Parameter bytes are opaque: this function supplies no row/solver mapping.
/// # Errors
/// Rejects unrepresentable header text and oversized output before writing.
pub fn encode(
    metadata: &StructuredParameterMetadata,
    record: &NativeAnalysisParameterRecord,
    codec: &impl AnsiTextCodec,
) -> io::Result<Vec<u8>> {
    if metadata.title != "Analysis parameters" || metadata.version != "V1.00" {
        return Err(invalid("Unsupported PRM file type or format version."));
    }
    let mut header = Vec::new();
    for field in [
        metadata.title,
        metadata.version,
        metadata.format_date,
        metadata.description,
        &metadata.product,
        metadata.copyright,
    ] {
        text::short_write(&mut header, field, codec)?;
    }
    header.extend_from_slice(&0_u32.to_le_bytes());
    if record.comment.len() > MAX_FILE_SIZE {
        return Err(invalid("PRM comment exceeds the supported file size."));
    }
    let units = record.comment.encode_utf16().collect::<Vec<_>>();
    let count = i32::try_from(units.len()).map_err(invalid)?;
    let mut payload = record.configuration.to_vec();
    payload.extend_from_slice(&count.to_le_bytes());
    payload.extend(units.into_iter().flat_map(u16::to_le_bytes));
    let mut bytes = crate::obss::MAGIC.to_vec();
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    for (tag, revision, data) in [
        (2_u16, 0_u16, header.as_slice()),
        (0xf28c, 0x24, payload.as_slice()),
        (255, 0, &[]),
    ] {
        bytes.extend_from_slice(&tag.to_le_bytes());
        bytes.extend_from_slice(&revision.to_le_bytes());
        bytes.extend_from_slice(&u32::try_from(data.len()).map_err(invalid)?.to_le_bytes());
        bytes.extend_from_slice(data);
    }
    if bytes.len() > MAX_FILE_SIZE {
        return Err(invalid("PRM file exceeds 4 MiB."));
    }
    Ok(bytes)
}

/// Reads revisions 22, 23 and 24 with caller-owned baseline and defaults.
///
/// Repairs the three fields at native offsets 6AA, 6B2 and 6BA exactly as
/// `FUN_014ab7b0`; the meanings of those fields remain outside this codec.
/// # Errors
/// Refuses malformed, unsupported or ambiguous containers without mutation.
pub fn decode(
    bytes: &[u8],
    baseline: &NativeAnalysisParameterRecord,
    defaults: &NativeAnalysisParameterRecord,
    codec: &impl AnsiTextCodec,
) -> io::Result<NativeAnalysisParameterRecord> {
    if bytes.len() > MAX_FILE_SIZE {
        return Err(invalid("PRM file exceeds 4 MiB."));
    }
    let mut container = crate::obss::Container::open(Cursor::new(bytes)).map_err(invalid)?;
    let records = container.records().map_err(invalid)?;
    let [header, parameter, ending] = records.as_slice() else {
        return Err(invalid(
            "PRM requires exactly one version record, one configuration record and its end marker.",
        ));
    };
    if header.tag != 2
        || header.sub != 0
        || parameter.tag != 0xf28c
        || !ending.ends_the_file()
        || ending.sub != 0
        || ending.size != 0
        || ending.next() != u64::try_from(bytes.len()).map_err(invalid)?
    {
        return Err(invalid("Invalid PRM record identity, order or end marker."));
    }
    let header_bytes = container.read(*header).map_err(invalid)?;
    validate_header(&header_bytes, codec)?;
    let payload = container.read(*parameter).map_err(invalid)?;
    let prefix = match parameter.sub {
        0x22 => 280,
        0x23 | 0x24 => 400,
        revision => {
            return Err(invalid(format!(
                "PRM revision 0x{revision:02X} is not supported."
            )));
        }
    };
    let source = payload
        .get(..prefix)
        .ok_or_else(|| invalid("Truncated PRM configuration."))?;
    let comment = read_comment(&payload[prefix..], parameter.sub == 0x24, codec)?;
    let mut record = baseline.clone();
    record.configuration[..prefix].copy_from_slice(source);
    record.comment = comment;
    // Native base 55A: 6AA is always reset for these revisions. 6B2 and 6BA
    // receive defaults only when their loaded values are non-positive.
    for offset in [0x150, 0x158, 0x160] {
        let value = f64::from_le_bytes(std::array::from_fn(|index| {
            record.configuration[offset + index]
        }));
        if offset == 0x150 || value <= 0.0 {
            record.configuration[offset..offset + 8]
                .copy_from_slice(&defaults.configuration[offset..offset + 8]);
        }
    }
    Ok(record)
}

fn validate_header(mut bytes: &[u8], codec: &impl AnsiTextCodec) -> io::Result<()> {
    let mut fields = Vec::new();
    for _ in 0..6 {
        fields.push(text::short_read(&mut bytes, codec)?);
    }
    if fields[0] != "Analysis parameters" || fields[1] != "V1.00" || bytes != 0_u32.to_le_bytes() {
        return Err(invalid(
            "Unsupported PRM file type, format version or header flags.",
        ));
    }
    Ok(())
}

fn read_comment(bytes: &[u8], unicode: bool, codec: &impl AnsiTextCodec) -> io::Result<String> {
    let count_bytes = bytes
        .get(..4)
        .ok_or_else(|| invalid("Truncated PRM comment count."))?;
    let count = i32::from_le_bytes(count_bytes.try_into().map_err(invalid)?);
    let count = usize::try_from(count).map_err(|_| invalid("Negative PRM comment count."))?;
    let size = count
        .checked_mul(if unicode { 2 } else { 1 })
        .ok_or_else(|| invalid("PRM comment length overflows."))?;
    let text = &bytes[4..];
    if size != text.len() {
        return Err(invalid("PRM comment count does not match its record size."));
    }
    if !unicode {
        return codec.decode(text);
    }
    let units = text
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect::<Vec<_>>();
    String::from_utf16(&units).map_err(invalid)
}
