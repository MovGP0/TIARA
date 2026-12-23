//! `TINA circuit` import and export boundary (TIARA-8a4.36.4).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "tsc",
    name: "TINA circuit",
    extensions: &["tsc"],
};

use flate2::{Compression, Decompress, FlushDecompress, Status, write::ZlibEncoder};
use std::{fmt, io::Write, ops::Range};
use tiara_obss::{END_TAG as END_RECORD_TAG, VERSION_TAG as VERSION_RECORD_TAG};

const MAGIC: &[u8; 7] = &tiara_obss::MAGIC;
const CIRCUIT_DESCRIPTION: &str = "Circuit Description";
const CIRCUIT_VERSION: &str = "V1.10";
pub const EMBEDDED_CIRCUIT_TAG: u16 = 0x0200;
pub const CIRCUIT_NAME: &str = "$Circuit$";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub tag: u16,
    pub version: u16,
    pub data: Vec<u8>,
}

/// The leading version record. Retain all six short strings and any
/// vendor-specific fields exactly, separately from the storage flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Descriptor {
    pub revision: u16,
    pub fields: Vec<u8>,
    pub flags: u32,
}

impl Default for Descriptor {
    fn default() -> Self {
        let mut fields = Vec::new();
        for value in [CIRCUIT_DESCRIPTION, CIRCUIT_VERSION, "", "", "TINA", ""] {
            fields.push(u8::try_from(value.len() + 1).unwrap_or_default());
            fields.extend(value.as_bytes());
            fields.push(0);
        }
        Self {
            revision: 0,
            fields,
            flags: 1,
        }
    }
}

impl Descriptor {
    fn validate(&self) -> Result<(), Error> {
        let mut at = 0;
        let description = read_obss_string(&self.fields, &mut at)?;
        let version = read_obss_string(&self.fields, &mut at)?;
        if description != CIRCUIT_DESCRIPTION {
            return Err(Error::NotACircuit);
        }
        if version != CIRCUIT_VERSION {
            return Err(Error::UnsupportedCircuitVersion(version));
        }
        Ok(())
    }
}

/// Embedded circuits omit the version record and start with a circuit group.
#[derive(Debug, Clone)]
pub struct Container {
    pub revision: u32,
    pub descriptor: Option<Descriptor>,
    pub records: Vec<Record>,
    original_zlib: Option<Vec<u8>>,
}

impl Container {
    #[must_use]
    pub const fn new(descriptor: Option<Descriptor>, records: Vec<Record>) -> Self {
        Self {
            revision: 0,
            descriptor,
            records,
            original_zlib: None,
        }
    }

    #[must_use]
    pub const fn compressed(&self) -> bool {
        matches!(&self.descriptor,Some(d) if d.flags&1!=0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Io(String),
    NotACircuit,
    UnsupportedCircuitVersion(String),
    Corrupt(String),
    RecordTooLarge,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(message) | Self::Corrupt(message) => f.write_str(message),
            Self::NotACircuit => f.write_str("this is not a native TINA circuit"),
            Self::UnsupportedCircuitVersion(v) => write!(f, "unsupported TINA circuit version {v}"),
            Self::RecordTooLarge => f.write_str("TSC record exceeds the 32-bit size field"),
        }
    }
}
impl std::error::Error for Error {}
impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

/// # Errors
/// Checks the V1.10 descriptor, zlib stream, record lengths and optional end marker.
pub fn decode(source: &[u8]) -> Result<Container, Error> {
    let (version_record, version_end) = read_version_record(source)?;
    let (fields, flags) = version_record
        .split_last_chunk::<4>()
        .map(|(data, tail)| (data, u32::from_le_bytes(*tail)))
        .ok_or_else(|| Error::Corrupt("missing TSC flags".into()))?;
    let descriptor = Descriptor {
        revision: read_u16(source, 13).ok_or(Error::NotACircuit)?,
        fields: fields.to_vec(),
        flags,
    };
    descriptor.validate()?;
    let stored = &source[version_end..];
    let (records, original_zlib) = if flags & 1 == 0 {
        (parse_records(stored)?, None)
    } else {
        (parse_records(&inflate(stored)?)?, Some(stored.to_vec()))
    };
    Ok(Container {
        revision: read_u32(source, 7).ok_or(Error::NotACircuit)?,
        descriptor: Some(descriptor),
        records,
        original_zlib,
    })
}

fn read_version_record(source: &[u8]) -> Result<(&[u8], usize), Error> {
    let Some(header) = source.get(..MAGIC.len()) else {
        return Err(Error::NotACircuit);
    };
    if header != MAGIC {
        return Err(Error::NotACircuit);
    }

    let version_tag = read_u16(source, 11).ok_or(Error::NotACircuit)?;
    if version_tag != VERSION_RECORD_TAG {
        return Err(Error::NotACircuit);
    }
    let version_size = read_u32(source, 15).ok_or(Error::NotACircuit)? as usize;
    let version_start = 19_usize;
    let version_end = version_start
        .checked_add(version_size)
        .filter(|end| *end <= source.len())
        .ok_or_else(|| Error::Corrupt("the TSC description runs past the file".to_owned()))?;
    let version_record = &source[version_start..version_end];
    if version_record.len() < 4 {
        return Err(Error::Corrupt(
            "the TSC description has no storage flags".to_owned(),
        ));
    }
    Ok((version_record, version_end))
}

fn inflate(source: &[u8]) -> Result<Vec<u8>, Error> {
    let mut decoder = Decompress::new(true);
    let mut bytes = Vec::new();
    let mut buffer = [0; 16384];
    loop {
        let consumed = usize::try_from(decoder.total_in()).map_err(|_| Error::RecordTooLarge)?;
        let produced = decoder.total_out();
        let status = decoder
            .decompress(&source[consumed..], &mut buffer, FlushDecompress::None)
            .map_err(|why| {
                Error::Corrupt(format!("the compressed TSC payload is invalid: {why}"))
            })?;
        let count =
            usize::try_from(decoder.total_out() - produced).map_err(|_| Error::RecordTooLarge)?;
        bytes
            .try_reserve(count)
            .map_err(|_| Error::RecordTooLarge)?;
        bytes.extend_from_slice(&buffer[..count]);
        if status == Status::StreamEnd {
            if usize::try_from(decoder.total_in()) != Ok(source.len()) {
                return Err(Error::Corrupt(
                    "bytes after the compressed TSC payload".into(),
                ));
            }
            return Ok(bytes);
        }
        if count == 0 && usize::try_from(decoder.total_in()) == Ok(consumed) {
            return Err(Error::Corrupt("incomplete compressed TSC payload".into()));
        }
    }
}

fn parse_records(payload: &[u8]) -> Result<Vec<Record>, Error> {
    let (records, consumed) = parse_record_prefix(payload)?;
    if consumed != payload.len() {
        return Err(Error::Corrupt(
            "the TSC payload contains bytes after its end record".to_owned(),
        ));
    }
    Ok(records)
}

/// Read through the first terminator, leaving any clipboard padding to the caller.
/// # Errors
/// Rejects truncated headers and record bodies.
pub fn parse_record_prefix(payload: &[u8]) -> Result<(Vec<Record>, usize), Error> {
    let mut records = Vec::new();
    let mut at = 0;
    while at < payload.len() {
        if payload.len() - at < 8 {
            return Err(Error::Corrupt(format!(
                "the TSC record header at byte {at} is incomplete"
            )));
        }
        let tag = read_u16(payload, at)
            .ok_or_else(|| Error::Corrupt(format!("the TSC record at byte {at} has no tag")))?;
        let version = read_u16(payload, at + 2)
            .ok_or_else(|| Error::Corrupt(format!("the TSC record at byte {at} has no version")))?;
        let size = read_u32(payload, at + 4)
            .ok_or_else(|| Error::Corrupt(format!("the TSC record at byte {at} has no size")))?
            as usize;
        let data_at = at + 8;
        let end = data_at
            .checked_add(size)
            .filter(|end| *end <= payload.len())
            .ok_or_else(|| {
                Error::Corrupt(format!("TSC record 0x{tag:04X} runs past the payload"))
            })?;
        records.push(Record {
            tag,
            version,
            data: payload[data_at..end].to_vec(),
        });
        at = end;

        if tag == END_RECORD_TAG {
            break;
        }
    }
    Ok((records, at))
}

// Standalone files can terminate exactly at a record boundary (e.g. LT8609).
// An explicit end marker, when present, must still be the last record.
fn validate_end(records: &[Record]) -> Result<(), Error> {
    if records
        .iter()
        .position(|r| r.tag == END_RECORD_TAG)
        .is_some_and(|i| i + 1 != records.len())
    {
        return Err(Error::Corrupt("misplaced TSC end record".into()));
    }
    Ok(())
}

/// Native 0x023a fixtures store a u32 byte count immediately before the
/// embedded OBSS stream. Its first record is 0x0200, named `$Circuit$`.
///
/// Unknown symbol data before and after this bounded stream stays opaque.
/// # Errors
/// Rejects truncated or ambiguous embedded streams.
pub fn embedded_range(data: &[u8]) -> Result<Option<Range<usize>>, Error> {
    let mut found: Option<Range<usize>> = None;
    for (start, header) in data.windows(MAGIC.len()).enumerate() {
        if header != MAGIC
            || start < 4
            || found.as_ref().is_some_and(|range| range.contains(&start))
        {
            continue;
        }
        if read_u16(data, start + 11) != Some(EMBEDDED_CIRCUIT_TAG) {
            continue;
        }
        let size = read_u32(data, start - 4)
            .ok_or_else(|| Error::Corrupt("a macro has no body length".to_owned()))?
            as usize;
        let end = start
            .checked_add(size)
            .filter(|end| *end <= data.len())
            .ok_or_else(|| {
                Error::Corrupt("a macro body runs past its component record".to_owned())
            })?;
        if found.is_some() {
            return Err(Error::Corrupt(
                "a macro contains ambiguous circuit bodies".to_owned(),
            ));
        }
        decode_embedded(&data[start..end])?;
        found = Some(start..end);
    }
    Ok(found)
}

/// # Errors
/// Requires a bare OBSS group with the native circuit name.
pub fn decode_embedded(source: &[u8]) -> Result<Container, Error> {
    if !source.starts_with(MAGIC) {
        return Err(Error::NotACircuit);
    }
    let records = parse_records(
        source
            .get(tiara_obss::FIRST_RECORD..)
            .ok_or(Error::NotACircuit)?,
    )?;
    validate_group(&records)?;
    Ok(Container {
        revision: read_u32(source, 7).ok_or(Error::NotACircuit)?,
        descriptor: None,
        records,
        original_zlib: None,
    })
}

fn validate_group(records: &[Record]) -> Result<(), Error> {
    let first = records
        .first()
        .filter(|r| r.tag == EMBEDDED_CIRCUIT_TAG)
        .ok_or(Error::NotACircuit)?;
    if read_obss_string(&first.data, &mut 0)? != CIRCUIT_NAME
        || records.last().is_none_or(|r| r.tag != END_RECORD_TAG)
    {
        return Err(Error::Corrupt(
            "the embedded macro circuit descriptor is invalid".into(),
        ));
    }
    Ok(())
}

/// # Errors
/// Reports short strings that extend past their enclosing record.
pub fn read_obss_string(data: &[u8], at: &mut usize) -> Result<String, Error> {
    let length = usize::from(*data.get(*at).ok_or_else(|| {
        Error::Corrupt("the TSC description contains an incomplete string".to_owned())
    })?);
    *at += 1;
    let end = at
        .checked_add(length)
        .filter(|end| *end <= data.len())
        .ok_or_else(|| {
            Error::Corrupt("the TSC description contains an invalid string length".to_owned())
        })?;
    let value = latin1(&data[*at..end]).trim_end_matches('\0').to_owned();
    *at = end;
    Ok(value)
}

fn latin1(data: &[u8]) -> String {
    data.iter().map(|byte| char::from(*byte)).collect()
}

fn read_u16(data: &[u8], at: usize) -> Option<u16> {
    let bytes: [u8; 2] = data.get(at..at + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(bytes))
}

fn read_u32(data: &[u8], at: usize) -> Option<u32> {
    let bytes: [u8; 4] = data.get(at..at + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

fn append_header(output: &mut Vec<u8>, tag: u16, version: u16, size: usize) -> Result<(), Error> {
    let size = u32::try_from(size).map_err(|_| Error::RecordTooLarge)?;
    output.extend(tag.to_le_bytes());
    output.extend(version.to_le_bytes());
    output.extend(size.to_le_bytes());
    Ok(())
}

/// Write the native record sequence, retaining the original compressed bytes
/// when no records changed, even for streams produced by other compressors.
/// # Errors
/// Reports invalid descriptors, misplaced terminators or oversized records.
pub fn encode(container: &Container) -> Result<Vec<u8>, Error> {
    validate_end(&container.records)?;
    let mut source = MAGIC.to_vec();
    source.extend(container.revision.to_le_bytes());
    if let Some(descriptor) = &container.descriptor {
        descriptor.validate()?;
        append_header(
            &mut source,
            VERSION_RECORD_TAG,
            descriptor.revision,
            descriptor
                .fields
                .len()
                .checked_add(4)
                .ok_or(Error::RecordTooLarge)?,
        )?;
        source.extend_from_slice(&descriptor.fields);
        source.extend(descriptor.flags.to_le_bytes());
    } else {
        validate_group(&container.records)?;
    }
    let mut payload = Vec::new();
    for record in &container.records {
        append_header(&mut payload, record.tag, record.version, record.data.len())?;
        payload.extend_from_slice(&record.data);
    }
    if !container.compressed() {
        source.extend(payload);
    } else if let Some(original) = &container.original_zlib
        && inflate(original)? == payload
    {
        source.extend_from_slice(original);
    } else {
        let mut encoder = ZlibEncoder::new(source, Compression::default());
        encoder.write_all(&payload)?;
        source = encoder.finish()?;
    }
    Ok(source)
}
