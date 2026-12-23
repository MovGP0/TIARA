//! RIFF/WAVE wire records. Unknown chunks, extension bytes and padding are
//! preserved when re-encoding a parsed document.
use std::io::{self, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chunk<'a> {
    pub id: [u8; 4],
    pub body: &'a [u8],
    pub padding: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaveFile<'a> {
    pub chunks: Vec<Chunk<'a>>,
}

impl<'a> WaveFile<'a> {
    /// # Errors
    /// Rejects invalid RIFF sizes, partial chunks and missing alignment bytes.
    pub fn read(bytes: &'a [u8]) -> Result<Self, &'static str> {
        let invalid = "invalid RIFF/WAVE header";
        if bytes.get(..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
            return Err(invalid);
        }
        let size = u32_at(bytes, 4).ok_or(invalid)? as usize;
        let end = size.checked_add(8).ok_or(invalid)?;
        let mut rest = bytes.get(12..end).ok_or(invalid)?;
        let mut chunks = Vec::new();
        while !rest.is_empty() {
            let (header, bytes) = rest
                .split_at_checked(8)
                .ok_or("truncated WAV chunk header")?;
            let id: [u8; 4] = header[..4].try_into().map_err(|_| invalid)?;
            let len = u32_at(header, 4).ok_or(invalid)? as usize;
            let (body, tail) = bytes.split_at_checked(len).ok_or("truncated WAV chunk")?;
            rest = tail;
            let padding = if len.is_multiple_of(2) || (id == *b"data" && tail.is_empty()) {
                None
            } else {
                let (pad, next) = tail.split_first().ok_or("missing WAV chunk padding")?;
                rest = next;
                Some(*pad)
            };
            chunks.push(Chunk { id, body, padding });
        }
        Ok(Self { chunks })
    }

    /// # Errors
    /// Checks all sizes and padding before writing. Reports output failures.
    pub fn write(&self, out: &mut dyn Write) -> io::Result<()> {
        let mut size = 4_u32;
        let invalid = || {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid WAV chunk size or padding",
            )
        };
        for (index, chunk) in self.chunks.iter().enumerate() {
            let len = u32::try_from(chunk.body.len()).map_err(|_| invalid())?;
            // Some encoders omit the last pad for odd-length sample data.
            let unpadded_final =
                index + 1 == self.chunks.len() && chunk.id == *b"data" && chunk.padding.is_none();
            if !unpadded_final && chunk.padding.is_some() != (len % 2 == 1) {
                return Err(invalid());
            }
            size = size
                .checked_add(8 + u32::from(chunk.padding.is_some()))
                .and_then(|n| n.checked_add(len))
                .ok_or_else(invalid)?;
        }
        out.write_all(b"RIFF")?;
        out.write_all(&size.to_le_bytes())?;
        out.write_all(b"WAVE")?;
        for chunk in &self.chunks {
            out.write_all(&chunk.id)?;
            let len = u32::try_from(chunk.body.len()).map_err(|_| invalid())?;
            out.write_all(&len.to_le_bytes())?;
            out.write_all(chunk.body)?;
            if let Some(pad) = chunk.padding {
                out.write_all(&[pad])?;
            }
        }
        Ok(())
    }
}

pub(crate) fn u16_at(bytes: &[u8], start: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        bytes.get(start..start + 2)?.try_into().ok()?,
    ))
}

pub(crate) fn u32_at(bytes: &[u8], start: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(start..start + 4)?.try_into().ok()?,
    ))
}

/// Constructs a 44-byte uncompressed PCM `RIFF`/`WAVE` header.
///
/// Reimplements Ghidra function `FUN_016d2470` at `0x016D2470`. The sample
/// count is the count of stored channel values, not the count of frames.
#[must_use]
pub fn pcm_wave_header(sample_value_count: u32, sample_rate: u32, channel_count: u16) -> [u8; 44] {
    let block_alignment = channel_count.wrapping_mul(2);
    let byte_rate = sample_rate.wrapping_mul(u32::from(block_alignment));
    let data_size = sample_value_count.wrapping_mul(2);

    let mut header = [0_u8; 44];
    header[0..4].copy_from_slice(b"RIFF");
    write_u32(&mut header, 4, data_size.wrapping_add(36));
    header[8..12].copy_from_slice(b"WAVE");
    header[12..16].copy_from_slice(b"fmt ");
    write_u32(&mut header, 16, 16);
    write_u16(&mut header, 20, 1);
    write_u16(&mut header, 22, channel_count);
    write_u32(&mut header, 24, sample_rate);
    write_u32(&mut header, 28, byte_rate);
    write_u16(&mut header, 32, block_alignment);
    write_u16(&mut header, 34, 16);
    header[36..40].copy_from_slice(b"data");
    write_u32(&mut header, 40, data_size);
    header
}

fn write_u16(header: &mut [u8; 44], offset: usize, value: u16) {
    header[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_u32(header: &mut [u8; 44], offset: usize, value: u32) {
    header[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// Write interleaved samples using the historical 16-bit accumulator layout.
///
/// # Errors
/// Returns an error for an oversized buffer or a failed write.
pub fn write_pcm16(
    samples: &[i16],
    rate: u32,
    channels: u16,
    writer: &mut dyn Write,
) -> io::Result<()> {
    let sample_value_count = u32::try_from(samples.len())
        .ok()
        .filter(|count| *count <= (u32::MAX - 36) / 2)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "the PCM sample buffer exceeds the WAV size field",
            )
        })?;
    let header = pcm_wave_header(sample_value_count, rate, channels);
    writer.write_all(&header)?;
    let mut buffer = [0; 8192];
    for samples in samples.chunks(buffer.len() / 2) {
        for (bytes, sample) in buffer.as_chunks_mut::<2>().0.iter_mut().zip(samples) {
            bytes.copy_from_slice(&sample.to_le_bytes());
        }
        writer.write_all(&buffer[..samples.len() * 2])?;
    }

    Ok(())
}
