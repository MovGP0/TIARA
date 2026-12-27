//! `TINA device symbol library` import boundary (TIARA-8a4.36.17).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "ddb",
    name: "TINA device symbol library",
    extensions: &["ddb"],
};

use std::io::Cursor;
use tiara_obss::{Container, END_TAG, Error, FIRST_RECORD, MAGIC};

pub const DEVICE_TAG: u16 = 0x0301;
pub const EXTRA_BYTE_ABOVE: u16 = 0x0100;

/// Counted bytes including any terminator and unused bytes after it.
/// Zero-length and a single NUL are distinct on disk.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShortString(pub Vec<u8>);

impl ShortString {
    #[must_use]
    pub fn text(&self) -> &[u8] {
        self.0.split(|b| *b == 0).next().unwrap_or_default()
    }
    /// # Errors
    /// The length including the NUL must fit one byte.
    pub fn from_text(text: &str) -> Result<Self, Error> {
        if text.contains('\0') || text.len() >= 255 {
            return Err(Error::StringRunsPastTheEnd);
        }
        let mut raw = text.as_bytes().to_vec();
        raw.push(0);
        Ok(Self(raw))
    }
    fn put(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        out.push(u8::try_from(self.0.len()).map_err(|_| Error::StringRunsPastTheEnd)?);
        out.extend(&self.0);
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Device {
    pub kind: u32,
    pub flags: u8,
    pub extra: Option<u8>,
    pub name: ShortString,
    pub label: ShortString,
    pub reserved: u16,
    pub numbers: Vec<u32>,
    pub elements: Vec<Element>,
}

#[derive(Clone, Debug, Copy, Default, PartialEq, Eq)]
pub struct Bounds {
    pub left: i16,
    pub top: i16,
    pub right: i16,
    pub bottom: i16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Element {
    /// Original variant code. Older records use two styles per orientation.
    pub count: u32,
    pub bounds: [Bounds; 3],
    pub numbers: [u32; 3],
    pub drawing: [Vec<Primitive>; 2],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Primitive {
    pub kind: u32,
    pub version: u32,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Record {
    Device { version: u16, device: Device },
    Other { tag: u16, sub: u16, data: Vec<u8> },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Library {
    pub revision: u32,
    pub records: Vec<Record>,
    pub end_sub: u16,
    pub end_data: Vec<u8>,
    pub trailer: Vec<u8>,
}

fn invalid(message: &str) -> Error {
    Error::Io(message.to_owned())
}

impl Library {
    /// # Errors
    /// Requires complete OBSS records through the end marker and valid device lengths.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let mut container = Container::open(Cursor::new(bytes))?;
        let mut library = Self {
            revision: container.version(),
            ..Self::default()
        };
        for rec in container.records()? {
            let data = container.read(rec)?;
            match rec.tag {
                END_TAG => {
                    library.end_sub = rec.sub;
                    library.end_data = data;
                    let end = usize::try_from(rec.next())
                        .map_err(|_| invalid("Invalid DDB end offset"))?;
                    library.trailer = bytes[end..].to_vec();
                    return Ok(library);
                }
                DEVICE_TAG => library.records.push(Record::Device {
                    version: rec.sub,
                    device: read_device(&data, rec.sub, rec.data_at)?,
                }),
                tag => library.records.push(Record::Other {
                    tag,
                    sub: rec.sub,
                    data,
                }),
            }
        }
        Err(invalid("Missing DDB end marker"))
    }

    /// # Errors
    /// Rejects inconsistent versions, reserved tags and unrepresentable field sizes.
    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        let mut out = Vec::with_capacity(FIRST_RECORD);
        out.extend(MAGIC);
        out.extend(self.revision.to_le_bytes());
        for rec in &self.records {
            rec.append_to(&mut out)?;
        }
        record(&mut out, END_TAG, self.end_sub, &self.end_data)?;
        out.extend(&self.trailer);
        Ok(out)
    }
}

impl Record {
    /// Append one framed record to a DDB stream.
    ///
    /// # Errors
    /// Invalid devices, reserved tags and oversized records are rejected.
    pub fn append_to(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        match self {
            Self::Device { version, device } => {
                record(out, DEVICE_TAG, *version, &device.encode(*version)?)?;
            }
            Self::Other {
                tag: DEVICE_TAG | END_TAG,
                ..
            } => return Err(invalid("Reserved DDB tag")),
            Self::Other { tag, sub, data } => record(out, *tag, *sub, data)?,
        }
        Ok(())
    }
}

fn length(out: &mut Vec<u8>, size: usize) -> Result<(), Error> {
    out.extend(
        u32::try_from(size)
            .map_err(|_| invalid("DDB count exceeds 32 bits"))?
            .to_le_bytes(),
    );
    Ok(())
}
fn record(out: &mut Vec<u8>, tag: u16, sub: u16, data: &[u8]) -> Result<(), Error> {
    out.extend(tag.to_le_bytes());
    out.extend(sub.to_le_bytes());
    length(out, data.len())?;
    out.extend(data);
    Ok(())
}
impl Device {
    /// # Errors
    /// Checks the version-specific header and every length prefix.
    pub fn encode(&self, version: u16) -> Result<Vec<u8>, Error> {
        if (version > EXTRA_BYTE_ABOVE) != self.extra.is_some() {
            return Err(invalid("DDB header/version mismatch"));
        }
        let mut out = self.kind.to_le_bytes().to_vec();
        out.push(self.flags);
        out.extend(self.extra);
        self.name.put(&mut out)?;
        self.label.put(&mut out)?;
        out.extend(self.reserved.to_le_bytes());
        length(&mut out, self.numbers.len())?;
        for n in &self.numbers {
            out.extend(n.to_le_bytes());
        }
        length(&mut out, self.elements.len())?;
        for element in &self.elements {
            out.extend(element.count.to_le_bytes());
            for b in element.bounds {
                for n in [b.left, b.top, b.right, b.bottom] {
                    out.extend(n.to_le_bytes());
                }
            }
            for n in element.numbers {
                out.extend(n.to_le_bytes());
            }
            for list in &element.drawing {
                length(&mut out, list.len())?;
                for p in list {
                    out.extend(p.kind.to_le_bytes());
                    out.extend(p.version.to_le_bytes());
                    length(&mut out, p.body.len())?;
                    out.extend(&p.body);
                }
            }
        }
        Ok(out)
    }
}

/// One device, out of the bytes of its record.
///
/// `version` is the record's sub number, which is what the recovered reader
/// turns on.
///
/// # Errors
///
/// [`Error::RecordRunsPastTheEnd`] if the record ends in the middle of
/// something, or if anything is left over once the device has been read.
pub fn read_device(data: &[u8], version: u16, at: u64) -> Result<Device, Error> {
    let (device, consumed) = read_device_prefix(data, version, at)?;
    if consumed != data.len() {
        return Err(Error::RecordRunsPastTheEnd {
            at,
            size: u32::try_from(data.len()).unwrap_or(u32::MAX),
        });
    }
    Ok(device)
}

/// Reads an embedded device followed by other macro fields.
///
/// # Errors
/// Returns the same bounded decode errors as [`read_device`].
pub fn read_device_prefix(data: &[u8], version: u16, at: u64) -> Result<(Device, usize), Error> {
    let mut reader = Reader { data, at: 0 };
    let short = || Error::RecordRunsPastTheEnd {
        at,
        size: u32::try_from(data.len()).unwrap_or(u32::MAX),
    };

    let kind = reader.number().ok_or_else(short)?;
    let flags = reader.byte().ok_or_else(short)?;
    let extra = if version > EXTRA_BYTE_ABOVE {
        Some(reader.byte().ok_or_else(short)?)
    } else {
        None
    };
    let name = reader.text()?;
    let label = reader.text()?;
    let reserved = reader.small().ok_or_else(short)?.cast_unsigned();

    let how_many = reader.number().ok_or_else(short)?;
    let mut numbers = Vec::new();
    for _ in 0..how_many {
        numbers.push(reader.number().ok_or_else(short)?);
    }

    let how_many = reader.number().ok_or_else(short)?;
    let mut elements = Vec::new();
    for _ in 0..how_many {
        elements.push(reader.element(short)?);
    }

    Ok((
        Device {
            kind,
            flags,
            extra,
            name,
            label,
            reserved,
            numbers,
            elements,
        },
        reader.at,
    ))
}

/// Where the reading has got to in one record.
struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn byte(&mut self) -> Option<u8> {
        let b = *self.data.get(self.at)?;
        self.at += 1;
        Some(b)
    }

    /// A four-byte number, which is what `FUN_01d31720` reads.
    fn number(&mut self) -> Option<u32> {
        let bytes = self.data.get(self.at..self.at + 4)?;
        self.at += 4;
        Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// A two-byte number.
    fn small(&mut self) -> Option<i16> {
        let bytes = self.data.get(self.at..self.at + 2)?;
        self.at += 2;
        Some(i16::from_le_bytes([bytes[0], bytes[1]]))
    }

    /// A string, counted the way the container counts them.
    fn text(&mut self) -> Result<ShortString, Error> {
        let n = usize::from(self.byte().ok_or(Error::StringRunsPastTheEnd)?);
        let raw = self
            .data
            .get(self.at..self.at + n)
            .ok_or(Error::StringRunsPastTheEnd)?;
        self.at += n;
        Ok(ShortString(raw.to_vec()))
    }

    /// A rectangle: four small numbers.
    fn bounds(&mut self) -> Option<Bounds> {
        Some(Bounds {
            left: self.small()?,
            top: self.small()?,
            right: self.small()?,
            bottom: self.small()?,
        })
    }

    /// One part of a device's drawing.
    fn element(&mut self, short: impl Fn() -> Error + Copy) -> Result<Element, Error> {
        let count = self.number().ok_or_else(short)?;
        let mut bounds = [Bounds::default(); 3];
        for one in &mut bounds {
            *one = self.bounds().ok_or_else(short)?;
        }
        let mut numbers = [0_u32; 3];
        for one in &mut numbers {
            *one = self.number().ok_or_else(short)?;
        }
        let drawing = [self.drawing(short)?, self.drawing(short)?];

        Ok(Element {
            count,
            bounds,
            numbers,
            drawing,
        })
    }

    /// One list of primitives.
    fn drawing(&mut self, short: impl Fn() -> Error + Copy) -> Result<Vec<Primitive>, Error> {
        let how_many = self.number().ok_or_else(short)?;
        let mut found = Vec::new();
        for _ in 0..how_many {
            found.push(self.primitive(short)?);
        }
        Ok(found)
    }

    /// One primitive, which says how long it is.
    fn primitive(&mut self, short: impl Fn() -> Error + Copy) -> Result<Primitive, Error> {
        let kind = self.number().ok_or_else(short)?;
        let version = self.number().ok_or_else(short)?;
        let length = self.number().ok_or_else(short)? as usize;
        let body = self
            .data
            .get(self.at..self.at + length)
            .ok_or_else(short)?
            .to_vec();
        self.at += length;
        Ok(Primitive {
            kind,
            version,
            body,
        })
    }
}
