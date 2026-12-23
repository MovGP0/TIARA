//! Map integer PCM chunks to normalized channel samples.
use crate::codec::{Chunk, WaveFile, u16_at, u32_at};
use std::borrow::Cow;

#[derive(Debug)]
pub struct PcmWave<'a> {
    data: Cow<'a, [u8]>,
    format: [u8; 16],
    rate: u32,
    channels: u16,
    width: u16,
    block: u16,
    frames: u32,
}

impl<'a> PcmWave<'a> {
    /// Reads uncompressed 8-, 16-, 24-, or 32-bit integer PCM. Ancillary
    /// RIFF chunks and their alignment bytes do not belong to the sample data.
    ///
    /// # Errors
    /// Reports invalid RIFF framing, missing or incomplete frames, or a
    /// sample format that cannot be interpreted as integer PCM.
    pub fn read(bytes: &'a [u8]) -> Result<Self, &'static str> {
        Self::from_record(&WaveFile::read(bytes)?)
    }

    /// # Errors
    /// Requires one format and one complete integer PCM stream.
    pub fn from_record(record: &WaveFile<'a>) -> Result<Self, &'static str> {
        let mut formats = record.chunks.iter().filter(|c| c.id == *b"fmt ");
        let mut streams = record.chunks.iter().filter(|c| c.id == *b"data");
        let format = formats.next().ok_or("missing WAV format chunk")?.body;
        let data = streams.next().ok_or("missing WAV sample data chunk")?.body;
        if formats.next().is_some() || streams.next().is_some() {
            return Err("ambiguous WAV format or sample data chunks");
        }
        let invalid = "inconsistent PCM WAV format";
        if u16_at(format, 0).ok_or(invalid)? != 1 {
            return Err("unsupported WAV encoding (integer PCM required)");
        }
        let channels = u16_at(format, 2).ok_or(invalid)?;
        let rate = u32_at(format, 4).ok_or(invalid)?;
        let bytes_per_second = u32_at(format, 8).ok_or(invalid)?;
        let block = u16_at(format, 12).ok_or(invalid)?;
        let bits = u16_at(format, 14).ok_or(invalid)?;
        let width = match bits {
            8 | 16 | 24 | 32 => bits / 8,
            _ => return Err("unsupported PCM WAV sample width"),
        };
        if channels == 0
            || rate == 0
            || channels.checked_mul(width) != Some(block)
            || rate.checked_mul(u32::from(block)) != Some(bytes_per_second)
        {
            return Err(invalid);
        }
        let block_size = usize::from(block);
        if data.is_empty() || data.len() % block_size != 0 {
            return Err("WAV data needs complete audio frames");
        }
        let frames =
            u32::try_from(data.len() / block_size).map_err(|_| "too many PCM WAV frames")?;
        Ok(Self {
            data: Cow::Borrowed(data),
            format: format[..16].try_into().map_err(|_| invalid)?,
            rate,
            channels,
            width,
            block,
            frames,
        })
    }

    pub(crate) fn into_owned(self) -> PcmWave<'static> {
        PcmWave {
            data: Cow::Owned(self.data.into_owned()),
            ..self
        }
    }

    /// Emit canonical integer PCM, preserving bit depth and sample order.
    #[must_use]
    pub fn to_record(&self) -> WaveFile<'_> {
        WaveFile {
            chunks: vec![
                Chunk {
                    id: *b"fmt ",
                    body: &self.format,
                    padding: None,
                },
                Chunk {
                    id: *b"data",
                    body: &self.data,
                    padding: (self.data.len() % 2 == 1).then_some(0),
                },
            ],
        }
    }
    #[must_use]
    pub const fn sample_rate(&self) -> u32 {
        self.rate
    }

    #[must_use]
    pub const fn frame_count(&self) -> u32 {
        self.frames
    }

    #[must_use]
    pub const fn channel_count(&self) -> u16 {
        self.channels
    }

    /// Full-scale level of a zero-filled frame in this encoding.
    #[must_use]
    pub fn padding_level(&self) -> f64 {
        sample(&[0; 4][..usize::from(self.width)])
    }

    /// Channel zero averages the channels. Other channel numbers are one-based.
    /// PCM is normalized against full scale using the signed sample range.
    #[must_use]
    pub fn samples(&self, channel: u16) -> Option<impl Iterator<Item = f64> + '_> {
        if channel > self.channels {
            return None;
        }
        let width = usize::from(self.width);
        let frames = self.data.chunks_exact(usize::from(self.block));
        Some(frames.map(move |frame| {
            if channel == 0 {
                let total = frame.chunks_exact(width).map(sample).sum::<f64>();
                total / f64::from(self.channels)
            } else {
                let start = usize::from(channel - 1) * width;
                sample(&frame[start..start + width])
            }
        }))
    }
}

fn sample(bytes: &[u8]) -> f64 {
    if let [unsigned] = bytes {
        return (f64::from(*unsigned) - 128.0) / 128.0;
    }
    let mut signed = [0; 4];
    signed[4 - bytes.len()..].copy_from_slice(bytes);
    f64::from(i32::from_le_bytes(signed)) / 2_147_483_648.0
}
