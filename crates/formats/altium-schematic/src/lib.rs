//! `Altium schematic` export boundary (TIARA-8a4.36.39).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "altium-schematic",
    name: "Altium schematic",
    extensions: &["schdoc"],
};

use std::io::{self, Cursor, Read, Write};
use tiara_format_ports::{Export, Import};

pub mod integrated;
pub mod library;
pub mod library_export;
mod sheet;
pub use sheet::{Component, Direction, Label, Pin, Point, Sheet, Wire};

const HEADER: &str = "|HEADER=Protel for Windows - Schematic Capture Binary File Version 5.0";
const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_RECORDS: usize = 500_000;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Ordered `FileHeader` records. Other streams, unknown records and legacy
/// strings remain byte-for-byte intact when relaying an imported document.
#[derive(Clone, Debug)]
pub struct SchDoc {
    original: Vec<u8>,
    records: Vec<Record>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    pub kind: u32,
    data: Vec<u8>,
}

impl Record {
    /// Returns the original value bytes. Legacy fields may use a local code
    /// page. UTF-8 companion properties are keyed separately with %UTF8%.
    #[must_use]
    pub fn field(&self, key: &str) -> Option<&[u8]> {
        field(&self.data, key)
    }
}

fn field<'a>(data: &'a [u8], key: &str) -> Option<&'a [u8]> {
    data.split(|b| *b == b'|').find_map(|s| {
        let i = s.iter().position(|b| *b == b'=')?;
        s[..i]
            .eq_ignore_ascii_case(key.as_bytes())
            .then_some(&s[i + 1..])
    })
}

fn number(data: &[u8], key: &str) -> io::Result<u32> {
    field(data, key)
        .and_then(|b| std::str::from_utf8(b).ok())
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| invalid("Invalid SchDoc integer"))
}

fn next<'a>(input: &mut &'a [u8]) -> io::Result<&'a [u8]> {
    let (size, rest) = input
        .split_first_chunk::<4>()
        .ok_or_else(|| invalid("Missing SchDoc length"))?;
    let size = u32::from_le_bytes(*size) as usize;
    if size > 0xff_ffff {
        return Err(invalid("Unsupported binary SchDoc frame"));
    }
    let (frame, tail) = rest
        .split_at_checked(size)
        .ok_or_else(|| invalid("Truncated SchDoc frame"))?;
    *input = tail;
    let data = frame
        .strip_suffix(&[0])
        .ok_or_else(|| invalid("Missing SchDoc terminator"))?;
    if data.first() != Some(&b'|') || data.contains(&0) {
        return Err(invalid("Invalid SchDoc property list"));
    }
    Ok(data)
}

impl SchDoc {
    /// Index zero is the sheet. `OwnerIndex` refers to this slice directly.
    #[must_use]
    pub fn records(&self) -> &[Record] {
        &self.records
    }
}

pub struct Altium;

impl Import<SchDoc> for Altium {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<SchDoc> {
        if bytes.len() > MAX_BYTES {
            return Err(invalid("SchDoc too large"));
        }
        let mut compound = cfb::CompoundFile::open(Cursor::new(bytes))?;
        let mut data = Vec::new();
        compound
            .open_stream("FileHeader")?
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut data)?;
        if data.len() > MAX_BYTES {
            return Err(invalid("SchDoc stream too large"));
        }
        let mut input = data.as_slice();
        let header = next(&mut input)?;
        if field(header, "HEADER") != field(HEADER.as_bytes(), "HEADER") {
            return Err(invalid("Expected SchDoc version 5.0"));
        }
        let count = number(header, "Weight")? as usize;
        if count == 0 || count > MAX_RECORDS {
            return Err(invalid("Invalid SchDoc record count"));
        }
        let mut records = Vec::new();
        for index in 0..count {
            let frame = next(&mut input)?;
            let kind = number(frame, "RECORD")?;
            if (index == 0) != (kind == 31) {
                return Err(invalid("Expected one leading SchDoc sheet"));
            }
            records.push(Record {
                kind,
                data: frame.to_vec(),
            });
        }
        if !input.is_empty() {
            return Err(invalid("Unexpected records after SchDoc end"));
        }
        Ok(SchDoc {
            original: bytes.to_vec(),
            records,
        })
    }
}

impl Export<SchDoc> for Altium {
    type Error = io::Error;
    fn export(&self, file: &SchDoc, out: &mut dyn Write) -> io::Result<()> {
        out.write_all(&file.original)
    }
}

fn frame(output: &mut impl Write, properties: &str) -> io::Result<()> {
    if properties.len() >= 0xff_ffff {
        return Err(invalid("SchDoc record too large"));
    }
    let length =
        u32::try_from(properties.len() + 1).map_err(|_| invalid("SchDoc record too large"))?;
    output.write_all(&length.to_le_bytes())?;
    output.write_all(properties.as_bytes())?;
    output.write_all(&[0])
}

impl Export<Sheet> for Altium {
    type Error = io::Error;
    fn export(&self, sheet: &Sheet, out: &mut dyn Write) -> io::Result<()> {
        Self::write_sheet(sheet, None, out)
    }
}

impl Altium {
    /// Attach one current PCB library model per component in sheet order.
    /// Pin designators must already match the physical pad numbers.
    ///
    /// # Errors
    /// Rejects mismatched counts, invalid names and unsupported sheet data.
    pub fn export_with_footprints(
        sheet: &Sheet,
        footprints: &[&str],
        out: &mut dyn Write,
    ) -> io::Result<()> {
        Self::write_sheet(sheet, Some(footprints), out)
    }

    fn write_sheet(
        sheet: &Sheet,
        footprints: Option<&[&str]>,
        out: &mut dyn Write,
    ) -> io::Result<()> {
        let (count, records) = sheet.encode(footprints)?;
        let mut buf = Cursor::new(Vec::new());
        {
            let mut file = cfb::CompoundFile::create(&mut buf)?;
            frame(&mut file.create_stream("Additional")?, HEADER)?;
            frame(
                &mut file.create_stream("Storage")?,
                "|HEADER=Icon storage|Weight=0",
            )?;
            let mut stream = file.create_stream("FileHeader")?;
            frame(
                &mut stream,
                &format!("{HEADER}|Weight={count}|MinorVersion=9|UniqueID=AAAAAAAA"),
            )?;
            stream.write_all(&records)?;
            stream.flush()?;
        }
        let bytes = buf.into_inner();
        if bytes.len() > MAX_BYTES {
            return Err(invalid("SchDoc too large"));
        }
        out.write_all(&bytes)
    }
}
