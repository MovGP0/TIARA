//! `TINA analysis parameter record` import and export boundary (TIARA-8a4.36.66).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "analysis-parameters",
    name: "TINA analysis parameter record",
    extensions: &["prm"],
};

use std::io::{self, Cursor};
mod text;
pub use text::{AnsiTextCodec, AsciiText};

pub const MAX_FILE_SIZE: usize = 4 * 1024 * 1024;
pub const CONFIGURATION_SIZE: usize = 400;
pub const TAG: u16 = 0xf28c;

fn invalid(message: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// The F28C record in a circuit or a standalone parameter file. Older
/// revisions contain only a prefix, sometimes with a different field layout.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Parameters {
    pub revision: u16,
    pub configuration: Vec<u8>,
    pub comment: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParameterFile {
    pub reserved: [u8; 4],
    /// File type, version, date, description, product and copyright, in order.
    pub header: [String; 6],
    /// Empty short strings may omit their NUL terminator.
    pub omitted_terminators: [bool; 6],
    pub parameters: Parameters,
}

/// Width before the counted comment, when the revision is known.
#[must_use]
pub const fn configuration_size(revision: u16) -> Option<usize> {
    Some(match revision {
        0x10 => 0xa8,
        0x11 => 0xb0,
        0x12 => 0xc8,
        0x13 => 0xd0,
        0x14 => 0xd8,
        0x15..=0x17 => 0xe8,
        0x18 => 0xf0,
        0x19 => 0xf8,
        0x20 => 0x108,
        0x21 | 0x22 => 0x118,
        0x23 | 0x24 => CONFIGURATION_SIZE,
        _ => return None,
    })
}

/// Split a circuit payload without interpreting the host's ANSI code page.
/// # Errors
/// Rejects unknown revisions, truncated counts and extra bytes.
pub fn split_payload(revision: u16, bytes: &[u8]) -> io::Result<(&[u8], &[u8])> {
    let width =
        configuration_size(revision).ok_or_else(|| invalid("Unsupported F28C revision."))?;
    let (data, tail) = bytes
        .split_at_checked(width)
        .ok_or_else(|| invalid("Truncated configuration."))?;
    if revision < 0x22 {
        if !tail.is_empty() {
            return Err(invalid("Unexpected bytes after legacy configuration."));
        }
        return Ok((data, tail));
    }
    let (count, comment) = tail
        .split_first_chunk::<4>()
        .ok_or_else(|| invalid("Missing comment count."))?;
    let units = usize::try_from(i32::from_le_bytes(*count)).map_err(invalid)?;
    let width = if revision == 0x24 { 2 } else { 1 };
    if units.checked_mul(width) != Some(comment.len()) {
        return Err(invalid("PRM comment count does not match its record size."));
    }
    Ok((data, comment))
}

/// # Errors
/// Rejects malformed payloads and invalid text in the selected code page.
pub fn decode_payload(
    revision: u16,
    bytes: &[u8],
    codec: &impl AnsiTextCodec,
) -> io::Result<Parameters> {
    let (data, text) = split_payload(revision, bytes)?;
    let comment = match revision {
        0x24 => {
            let units = text
                .as_chunks::<2>()
                .0
                .iter()
                .map(|unit| u16::from_le_bytes(*unit))
                .collect::<Vec<_>>();
            String::from_utf16(&units).map_err(invalid)?
        }
        0x22 | 0x23 => codec.decode(text)?,
        _ => String::new(),
    };
    Ok(Parameters {
        revision,
        configuration: data.to_vec(),
        comment,
    })
}

/// # Errors
/// Rejects a wrong configuration size or a comment the revision cannot store.
pub fn encode_payload(record: &Parameters, codec: &impl AnsiTextCodec) -> io::Result<Vec<u8>> {
    if configuration_size(record.revision) != Some(record.configuration.len()) {
        return Err(invalid("Unsupported F28C revision or configuration size."));
    }
    let mut payload = record.configuration.clone();
    if record.revision < 0x22 {
        if !record.comment.is_empty() {
            return Err(invalid("Legacy analysis parameters have no comment."));
        }
    } else if record.revision == 0x24 {
        let count = i32::try_from(record.comment.encode_utf16().count()).map_err(invalid)?;
        payload.extend(count.to_le_bytes());
        payload.extend(record.comment.encode_utf16().flat_map(u16::to_le_bytes));
    } else {
        let bytes = codec.encode(&record.comment)?;
        payload.extend(i32::try_from(bytes.len()).map_err(invalid)?.to_le_bytes());
        payload.extend(bytes);
    }
    Ok(payload)
}

/// # Errors
/// Rejects an invalid header, unsupported standalone revision or oversized file.
pub fn encode(file: &ParameterFile, codec: &impl AnsiTextCodec) -> io::Result<Vec<u8>> {
    if file.header[0] != "Analysis parameters" || file.header[1] != "V1.00" {
        return Err(invalid("Unsupported PRM file type or format version."));
    }
    let mut header = Vec::new();
    for (field, omitted) in file.header.iter().zip(file.omitted_terminators) {
        if field.is_empty() && omitted {
            header.push(0);
        } else {
            text::short_write(&mut header, field, codec)?;
        }
    }
    header.extend_from_slice(&0_u32.to_le_bytes());
    if !matches!(file.parameters.revision, 0x22..=0x24)
        || file.parameters.comment.len() > MAX_FILE_SIZE
    {
        return Err(invalid("Invalid PRM revision or oversized comment."));
    }
    let payload = encode_payload(&file.parameters, codec)?;
    let mut bytes = tiara_obss::MAGIC.to_vec();
    bytes.extend_from_slice(&file.reserved);
    for (tag, revision, data) in [
        (2_u16, 0_u16, header.as_slice()),
        (TAG, file.parameters.revision, payload.as_slice()),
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

/// # Errors
/// Refuses malformed, unsupported or ambiguous containers without mutation.
pub fn decode(bytes: &[u8], codec: &impl AnsiTextCodec) -> io::Result<ParameterFile> {
    if bytes.len() > MAX_FILE_SIZE {
        return Err(invalid("PRM file exceeds 4 MiB."));
    }
    let mut container = tiara_obss::Container::open(Cursor::new(bytes)).map_err(invalid)?;
    let records = container.records().map_err(invalid)?;
    let [header, parameter, ending] = records.as_slice() else {
        return Err(invalid(
            "PRM requires exactly one version record, one configuration record and its end marker.",
        ));
    };
    if header.tag != 2
        || header.sub != 0
        || parameter.tag != TAG
        || !ending.ends_the_file()
        || ending.sub != 0
        || ending.size != 0
        || ending.next() != u64::try_from(bytes.len()).map_err(invalid)?
    {
        return Err(invalid("Invalid PRM record identity, order or end marker."));
    }
    let header_bytes = container.read(*header).map_err(invalid)?;

    if !matches!(parameter.sub, 0x22..=0x24) {
        return Err(invalid("Unsupported PRM revision."));
    }
    let mut rest = header_bytes.as_slice();
    let mut header = std::array::from_fn(|_| String::new());
    let mut omitted_terminators = [false; 6];
    for (field, omitted) in header.iter_mut().zip(&mut omitted_terminators) {
        *omitted = rest.first() == Some(&0);
        *field = text::short_read(&mut rest, codec)?;
    }
    if header[0] != "Analysis parameters" || header[1] != "V1.00" || rest != 0_u32.to_le_bytes() {
        return Err(invalid(
            "Unsupported PRM file type, format version or header flags.",
        ));
    }
    let payload = container.read(*parameter).map_err(invalid)?;
    Ok(ParameterFile {
        reserved: bytes[7..11].try_into().map_err(invalid)?,
        header,
        omitted_terminators,
        parameters: decode_payload(parameter.sub, &payload, codec)?,
    })
}
