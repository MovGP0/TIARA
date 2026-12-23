//! JPEG marker-segment codec.
//!
//! [`JpegFile`] holds every marker segment as stored, including fill bytes,
//! application segments, comments and entropy-coded scan data, plus any bytes
//! after `EOI`. Writing an unchanged file reproduces the original bytes.
//! Pixel decoding belongs to the mapping service, not to this module.

use std::io::{self, Write};

/// Largest accepted file. It covers a maximum raster at very high quality.
pub const MAX_INPUT_BYTES: usize = 128 << 20;

pub const SOI: u8 = 0xD8;
pub const EOI: u8 = 0xD9;
pub const SOS: u8 = 0xDA;
pub const DQT: u8 = 0xDB;
pub const TEM: u8 = 0x01;

/// The data following a marker.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Body {
    /// `SOI`, `EOI` or `TEM`: the marker stands alone.
    Empty,
    /// A length-prefixed segment. The two length bytes are not stored.
    Payload(Vec<u8>),
    /// `SOS`: the scan header, then the entropy-coded data with its stuffed
    /// zero bytes and restart markers, up to the next marker.
    Scan { header: Vec<u8>, entropy: Vec<u8> },
}

/// One marker and its data.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Segment {
    /// Extra `0xFF` fill bytes written before the marker's own `0xFF`.
    pub fill: usize,
    pub marker: u8,
    pub body: Body,
}

/// The start-of-frame fields TIARA reads before decoding.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Frame {
    /// `SOF0` to `SOF15`, giving the coding process.
    pub marker: u8,
    pub precision: u8,
    /// Zero means the height follows in a `DNL` segment.
    pub height: u16,
    pub width: u16,
    pub components: u8,
}

impl Frame {
    fn parse(marker: u8, payload: &[u8]) -> io::Result<Self> {
        let (&[precision, h0, h1, w0, w1, components], specifications) = payload
            .split_first_chunk::<6>()
            .ok_or_else(|| invalid("The JPEG frame header is too short."))?;
        if components == 0 || specifications.len() < usize::from(components) * 3 {
            return Err(invalid("The JPEG frame header is too short."));
        }
        Ok(Self {
            marker,
            precision,
            height: u16::from_be_bytes([h0, h1]),
            width: u16::from_be_bytes([w0, w1]),
            components,
        })
    }
}

/// A JPEG file as a sequence of marker segments.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JpegFile {
    /// Segments from `SOI` through `EOI`, in file order.
    pub segments: Vec<Segment>,
    /// Bytes after `EOI`, kept unchanged.
    pub trailer: Vec<u8>,
}

impl JpegFile {
    /// Reads the marker structure without decoding image data.
    ///
    /// # Errors
    /// Rejects oversized input, a missing `SOI`, truncated segments or scans,
    /// a missing `EOI`, stray restart markers and files without a frame
    /// header before the first scan.
    pub fn parse(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() > MAX_INPUT_BYTES {
            return Err(invalid("The JPEG file exceeds the supported input size."));
        }
        let mut rest = bytes
            .strip_prefix(&[0xFF, SOI])
            .ok_or_else(|| invalid("The JPEG start-of-image marker is missing."))?;
        let mut segments = vec![Segment {
            fill: 0,
            marker: SOI,
            body: Body::Empty,
        }];
        loop {
            if segments.len() >= 65_536 {
                return Err(invalid("Too many JPEG segments."));
            }
            let prefix = rest.iter().take_while(|&&byte| byte == 0xFF).count();
            if prefix == 0 {
                return Err(if rest.is_empty() {
                    truncated()
                } else {
                    invalid("A JPEG marker was expected.")
                });
            }
            take(&mut rest, prefix)?;
            let [marker] = take_array(&mut rest)?;
            let body = match marker {
                EOI | TEM => Body::Empty,
                0x00 | SOI | 0xD0..=0xD7 => {
                    return Err(invalid("A JPEG marker appears out of place."));
                }
                _ => {
                    let length = usize::from(u16::from_be_bytes(take_array(&mut rest)?));
                    let length = length
                        .checked_sub(2)
                        .ok_or_else(|| invalid("A JPEG segment length is too small."))?;
                    let payload = take(&mut rest, length)?.to_vec();
                    if marker == SOS {
                        Body::Scan {
                            header: payload,
                            entropy: take_entropy(&mut rest)?.to_vec(),
                        }
                    } else {
                        Body::Payload(payload)
                    }
                }
            };
            segments.push(Segment {
                fill: prefix - 1,
                marker,
                body,
            });
            if marker == EOI {
                break;
            }
        }
        let file = Self {
            segments,
            trailer: rest.to_vec(),
        };
        file.frame()?;
        Ok(file)
    }

    /// The first start-of-frame header, which must precede the first scan.
    ///
    /// # Errors
    /// Reports a missing or malformed frame header.
    pub fn frame(&self) -> io::Result<Frame> {
        self.segments
            .iter()
            .take_while(|segment| segment.marker != SOS)
            .find_map(|segment| match &segment.body {
                Body::Payload(payload) if is_start_of_frame(segment.marker) => {
                    Some(Frame::parse(segment.marker, payload))
                }
                _ => None,
            })
            .ok_or_else(|| invalid("The JPEG frame header is missing before the first scan."))?
    }

    /// Writes every segment and the trailer.
    ///
    /// # Errors
    /// Reports payloads longer than a segment can hold and output failures.
    pub fn write(&self, output: &mut dyn Write) -> io::Result<()> {
        for segment in &self.segments {
            for _ in 0..segment.fill {
                output.write_all(&[0xFF])?;
            }
            output.write_all(&[0xFF, segment.marker])?;
            match &segment.body {
                Body::Empty => {}
                Body::Payload(payload) => {
                    write_length(output, payload)?;
                    output.write_all(payload)?;
                }
                Body::Scan { header, entropy } => {
                    write_length(output, header)?;
                    output.write_all(header)?;
                    output.write_all(entropy)?;
                }
            }
        }
        output.write_all(&self.trailer)
    }

    /// The encoded file.
    ///
    /// # Errors
    /// Reports segments that cannot be represented.
    pub fn to_bytes(&self) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        self.write(&mut bytes)?;
        Ok(bytes)
    }
}

/// `SOF0` to `SOF15`, excluding `DHT`, `JPG` and `DAC`, which share the range.
#[must_use]
pub const fn is_start_of_frame(marker: u8) -> bool {
    matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF)
}

fn write_length(output: &mut dyn Write, payload: &[u8]) -> io::Result<()> {
    let length = payload
        .len()
        .checked_add(2)
        .and_then(|length| u16::try_from(length).ok())
        .ok_or_else(|| invalid("A JPEG segment exceeds 65533 bytes."))?;
    output.write_all(&length.to_be_bytes())
}

/// Entropy-coded data runs until a `0xFF` that starts a marker other than a
/// stuffed zero or a restart marker. Fill bytes before that marker are left
/// for the segment reader.
fn take_entropy<'a>(rest: &mut &'a [u8]) -> io::Result<&'a [u8]> {
    let data = *rest;
    let mut position = 0;
    while let Some(tail) = data.get(position..) {
        let Some(offset) = tail.iter().position(|&byte| byte == 0xFF) else {
            break;
        };
        let start = position + offset;
        let fill = tail.get(offset..).map_or(0, |run| {
            run.iter().take_while(|&&byte| byte == 0xFF).count()
        });
        let next = start + fill;
        match data.get(next) {
            None => break,
            Some(0x00 | 0xD0..=0xD7) => position = next + 1,
            Some(_) => {
                let (entropy, tail) = data.split_at_checked(start).ok_or_else(truncated)?;
                *rest = tail;
                return Ok(entropy);
            }
        }
    }
    Err(truncated())
}

fn take<'a>(rest: &mut &'a [u8], count: usize) -> io::Result<&'a [u8]> {
    let slice = *rest;
    let (head, tail) = slice.split_at_checked(count).ok_or_else(truncated)?;
    *rest = tail;
    Ok(head)
}

fn take_array<const N: usize>(rest: &mut &[u8]) -> io::Result<[u8; N]> {
    let slice = *rest;
    let (head, tail) = slice.split_first_chunk::<N>().ok_or_else(truncated)?;
    let head = *head;
    *rest = tail;
    Ok(head)
}

fn truncated() -> io::Error {
    io::Error::new(io::ErrorKind::UnexpectedEof, "The JPEG file is truncated.")
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
