//! PNG chunk-stream codec.
//!
//! [`PngFile`] holds the chunks exactly as stored: type, data and CRC, plus
//! any bytes after `IEND`. Ancillary and unknown chunks stay opaque, so
//! writing an unchanged file reproduces the original bytes. Pixel decoding
//! belongs to the mapping service, not to this module.

use std::io::{self, Write};

/// The eight-byte PNG file signature.
pub const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
/// Largest accepted file. It covers a maximum raster stored without compression.
pub const MAX_INPUT_BYTES: usize = 128 << 20;
/// Largest chunk length allowed by the PNG specification.
pub const MAX_CHUNK_BYTES: u32 = 0x7FFF_FFFF;

/// One chunk. The CRC always matches the type and data.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Chunk {
    kind: [u8; 4],
    data: Vec<u8>,
    crc: u32,
}

impl Chunk {
    /// Builds a chunk and calculates its CRC.
    ///
    /// # Errors
    /// Rejects a type that is not four ASCII letters or data longer than
    /// [`MAX_CHUNK_BYTES`].
    pub fn new(kind: [u8; 4], data: Vec<u8>) -> io::Result<Self> {
        check_kind(kind)?;
        if u32::try_from(data.len()).is_ok_and(|length| length <= MAX_CHUNK_BYTES) {
            let crc = crc32(kind, &data);
            Ok(Self { kind, data, crc })
        } else {
            Err(invalid("A PNG chunk exceeds the maximum chunk length."))
        }
    }

    #[must_use]
    pub const fn kind(&self) -> [u8; 4] {
        self.kind
    }

    #[must_use]
    pub const fn data(&self) -> &[u8] {
        self.data.as_slice()
    }

    #[must_use]
    pub const fn crc(&self) -> u32 {
        self.crc
    }
}

/// The `IHDR` fields as stored. Values are not interpreted here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Header {
    pub width: u32,
    pub height: u32,
    pub bit_depth: u8,
    pub color_type: u8,
    pub compression: u8,
    pub filter: u8,
    pub interlace: u8,
}

impl Header {
    fn parse(data: &[u8]) -> io::Result<Self> {
        let fields: [u8; 13] = data
            .try_into()
            .map_err(|_| invalid("The PNG header chunk must contain 13 bytes."))?;
        let [
            w0,
            w1,
            w2,
            w3,
            h0,
            h1,
            h2,
            h3,
            bit_depth,
            color_type,
            compression,
            filter,
            interlace,
        ] = fields;
        Ok(Self {
            width: u32::from_be_bytes([w0, w1, w2, w3]),
            height: u32::from_be_bytes([h0, h1, h2, h3]),
            bit_depth,
            color_type,
            compression,
            filter,
            interlace,
        })
    }
}

/// A PNG file as a sequence of chunks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PngFile {
    /// Chunks from `IHDR` through `IEND`, in file order.
    pub chunks: Vec<Chunk>,
    /// Bytes after `IEND`, kept unchanged.
    pub trailer: Vec<u8>,
}

impl PngFile {
    /// Reads the chunk structure without decompressing image data.
    ///
    /// # Errors
    /// Rejects oversized input, a missing signature, truncated chunks, CRC
    /// mismatches, a missing leading `IHDR`, missing `IDAT` or a missing or
    /// non-empty `IEND`.
    pub fn parse(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() > MAX_INPUT_BYTES {
            return Err(invalid("The PNG file exceeds the supported input size."));
        }
        let mut rest = bytes
            .strip_prefix(&SIGNATURE)
            .ok_or_else(|| invalid("The PNG signature is missing."))?;
        let mut chunks = Vec::new();
        loop {
            if chunks.len() >= 65_536 {
                return Err(invalid("Too many PNG chunks."));
            }
            let length = u32::from_be_bytes(take_array(&mut rest)?);
            if length > MAX_CHUNK_BYTES {
                return Err(invalid("A PNG chunk exceeds the maximum chunk length."));
            }
            let kind = take_array(&mut rest)?;
            check_kind(kind)?;
            let length = usize::try_from(length).map_err(|_| truncated())?;
            let data = take(&mut rest, length)?.to_vec();
            let crc = u32::from_be_bytes(take_array(&mut rest)?);
            if crc32(kind, &data) != crc {
                return Err(invalid("A PNG chunk CRC does not match its data."));
            }
            chunks.push(Chunk { kind, data, crc });
            if kind == *b"IEND" {
                break;
            }
        }
        let file = Self {
            chunks,
            trailer: rest.to_vec(),
        };
        file.header()?;
        if !file.chunks.iter().any(|chunk| chunk.kind == *b"IDAT") {
            return Err(invalid("The PNG file contains no image data."));
        }
        if file
            .chunks
            .last()
            .is_some_and(|chunk| !chunk.data.is_empty())
        {
            return Err(invalid("The PNG end chunk must be empty."));
        }
        Ok(file)
    }

    /// The leading `IHDR` chunk.
    ///
    /// # Errors
    /// Reports a missing or malformed header chunk.
    pub fn header(&self) -> io::Result<Header> {
        let chunk = self
            .chunks
            .first()
            .filter(|chunk| chunk.kind == *b"IHDR")
            .ok_or_else(|| invalid("The PNG header chunk must come first."))?;
        Header::parse(&chunk.data)
    }

    /// True when the file carries `APNG` animation chunks.
    #[must_use]
    pub fn is_animated(&self) -> bool {
        self.chunks
            .iter()
            .any(|chunk| matches!(&chunk.kind, b"acTL" | b"fcTL" | b"fdAT"))
    }

    /// Writes the signature, every chunk and the trailer.
    ///
    /// # Errors
    /// Reports output failures.
    pub fn write(&self, output: &mut dyn Write) -> io::Result<()> {
        output.write_all(&SIGNATURE)?;
        for chunk in &self.chunks {
            let length = u32::try_from(chunk.data.len())
                .map_err(|_| invalid("A PNG chunk exceeds the maximum chunk length."))?;
            output.write_all(&length.to_be_bytes())?;
            output.write_all(&chunk.kind)?;
            output.write_all(&chunk.data)?;
            output.write_all(&chunk.crc.to_be_bytes())?;
        }
        output.write_all(&self.trailer)
    }

    /// The encoded file.
    ///
    /// # Errors
    /// Reports chunks that cannot be represented.
    pub fn to_bytes(&self) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        self.write(&mut bytes)?;
        Ok(bytes)
    }
}

fn check_kind(kind: [u8; 4]) -> io::Result<()> {
    if kind.iter().all(u8::is_ascii_alphabetic) {
        Ok(())
    } else {
        Err(invalid("A PNG chunk type must be four ASCII letters."))
    }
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

/// CRC-32 (ISO 3309) over the chunk type and data, as PNG requires.
fn crc32(kind: [u8; 4], data: &[u8]) -> u32 {
    let mut crc = crc32fast::Hasher::new();
    crc.update(&kind);
    crc.update(data);
    crc.finalize()
}

fn truncated() -> io::Error {
    io::Error::new(io::ErrorKind::UnexpectedEof, "The PNG file is truncated.")
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    #[test]
    fn crc_matches_the_published_check_value() {
        // CRC-32 of the ASCII digits 1..9 is 0xCBF43926 by definition of the check value.
        assert_eq!(super::crc32(*b"1234", b"56789"), 0xCBF4_3926);
    }
}
