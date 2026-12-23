//! `Intel HEX firmware` import and export boundary (TIARA-8a4.36.68).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "intel-hex",
    name: "Intel HEX firmware",
    extensions: &["hex"],
};

use std::io::{self, Write};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};

/// Records remain in file order. The offset is relative to the most recent
/// extended address record, not a byte index in a contiguous memory dump.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Record {
    Data { offset: u16, bytes: Vec<u8> },
    End,
    ExtendedSegment(u16),
    StartSegment { cs: u16, ip: u16 },
    ExtendedLinear(u16),
    StartLinear(u32),
}

impl Record {
    /// Build a canonical uppercase line, including the two's complement checksum.
    /// # Errors
    /// Intel HEX data records have a one-byte count.
    pub fn to_line(&self) -> io::Result<String> {
        const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
        let (offset, kind, bytes) = match self {
            Self::Data { offset, bytes } => (*offset, 0, bytes.clone()),
            Self::End => (0, 1, Vec::new()),
            Self::ExtendedSegment(segment) => (0, 2, segment.to_be_bytes().to_vec()),
            Self::StartSegment { cs, ip } => (0, 3, [cs.to_be_bytes(), ip.to_be_bytes()].concat()),
            Self::ExtendedLinear(upper) => (0, 4, upper.to_be_bytes().to_vec()),
            Self::StartLinear(address) => (0, 5, address.to_be_bytes().to_vec()),
        };
        let count = u8::try_from(bytes.len())
            .map_err(|_| io::Error::other("HEX data exceeds 255 bytes"))?;
        let [hi, lo] = offset.to_be_bytes();
        let mut data = vec![count, hi, lo, kind];
        data.extend(bytes);
        data.push(checksum(&data));
        let mut output = vec![b':'];

        for byte in data {
            output.push(DIGITS[usize::from(byte >> 4)]);
            output.push(DIGITS[usize::from(byte & 15)]);
        }
        String::from_utf8(output).map_err(io::Error::other)
    }
}

fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0_u8, |sum, byte| sum.wrapping_sub(*byte))
}

fn parse(line: &str) -> io::Result<Record> {
    let hex = line
        .strip_prefix(':')
        .ok_or_else(|| io::Error::other("missing HEX colon"))?;
    if !(10..=520).contains(&hex.len())
        || !hex.len().is_multiple_of(2)
        || !hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(io::Error::other("invalid HEX digits or record size"));
    }
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(io::Error::other))
        .collect::<io::Result<Vec<_>>>()?;
    let payload = &bytes[4..bytes.len() - 1];
    if usize::from(bytes[0]) != payload.len() || checksum(&bytes) != 0 {
        return Err(io::Error::other("HEX byte count or checksum mismatch"));
    }
    let offset = u16::from_be_bytes([bytes[1], bytes[2]]);
    match (bytes[3], offset, payload) {
        (0, _, data) => Ok(Record::Data {
            offset,
            bytes: data.to_vec(),
        }),
        (1, 0, []) => Ok(Record::End),
        (2, 0, &[a, b]) => Ok(Record::ExtendedSegment(u16::from_be_bytes([a, b]))),
        (3, 0, &[a, b, c, d]) => Ok(Record::StartSegment {
            cs: u16::from_be_bytes([a, b]),
            ip: u16::from_be_bytes([c, d]),
        }),
        (4, 0, &[a, b]) => Ok(Record::ExtendedLinear(u16::from_be_bytes([a, b]))),
        (5, 0, &[a, b, c, d]) => Ok(Record::StartLinear(u32::from_be_bytes([a, b, c, d]))),
        _ => Err(io::Error::other(
            "unsupported HEX record type, offset or length",
        )),
    }
}

/// Immutable source lines keep exact case for the PIC18 trailer editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    lines: Vec<(String, Record)>,
}

impl Document {
    /// # Errors
    /// Requires a single terminal EOF and records that fit in a line.
    pub fn new(records: impl IntoIterator<Item = Record>) -> io::Result<Self> {
        let lines = records
            .into_iter()
            .map(|record| Ok((record.to_line()?, record)))
            .collect::<io::Result<Vec<_>>>()?;
        Self::checked(lines)
    }

    fn checked(lines: Vec<(String, Record)>) -> io::Result<Self> {
        let Some(((_, Record::End), rest)) = lines.split_last() else {
            return Err(io::Error::other("missing final HEX EOF record"));
        };
        if rest.iter().any(|(_, r)| *r == Record::End) {
            return Err(io::Error::other("extra data after HEX EOF"));
        }
        Ok(Self { lines })
    }

    fn from_lines<'a>(lines: impl Iterator<Item = &'a str>) -> io::Result<Self> {
        let parsed = lines
            .enumerate()
            .map(|(i, line)| {
                let record = parse(line)
                    .map_err(|e| io::Error::other(format!("HEX line {}: {e}", i + 1)))?;
                Ok((line.to_owned(), record))
            })
            .collect::<io::Result<Vec<_>>>()?;
        Self::checked(parsed)
    }

    pub fn records(&self) -> impl Iterator<Item = &Record> {
        self.lines.iter().map(|(_, record)| record)
    }
}

/// # Errors
/// Checks syntax, byte counts, checksums, record shapes and EOF.
pub fn decode(bytes: &[u8]) -> io::Result<Document> {
    Document::from_lines(
        std::str::from_utf8(bytes)
            .map_err(io::Error::other)?
            .lines(),
    )
}

/// # Errors
/// Returns the first output error. Line endings are normalized to CRLF.
pub fn encode(document: &Document, mut output: impl Write) -> io::Result<()> {
    for (line, _) in &document.lines {
        write!(output, "{line}\r\n")?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy)]
pub struct IntelHex;

impl ImportMapper<Document, Vec<String>> for IntelHex {
    type Error = io::Error;
    fn to_model(&self, document: &Document) -> io::Result<Vec<String>> {
        Ok(document
            .lines
            .iter()
            .map(|(line, _)| line.clone())
            .collect())
    }
}
impl ExportMapper<[String], Document> for IntelHex {
    type Error = io::Error;
    fn to_record(&self, model: &[String]) -> io::Result<Document> {
        Document::from_lines(model.iter().map(String::as_str))
    }
}
impl Import<Vec<String>> for IntelHex {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<Vec<String>> {
        self.to_model(&decode(bytes)?)
    }
}
impl Export<[String]> for IntelHex {
    type Error = io::Error;
    fn export(&self, model: &[String], output: &mut dyn Write) -> io::Result<()> {
        encode(&self.to_record(model)?, output)
    }
}
