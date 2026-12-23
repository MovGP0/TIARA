//! `JPEG image` import and export boundary (TIARA-8a4.36.44).
//!
//! Scope: one static JPEG picture to and from a [`Raster`]. Import accepts
//! the 8-bit baseline and progressive processes the decoder supports and
//! yields opaque RGBA8. Export composites straight alpha over white and
//! writes a baseline JFIF file at [`mapping::QUALITY`]. Height defined later
//! by `DNL`, lossless and arithmetic-coded processes are refused when the
//! decoder does not support them.
//!
//! [`codec`] reads and writes the marker segments and keeps application
//! segments, comments, fill bytes and trailing bytes. [`mapping`] decodes and
//! encodes pixels. Dimensions are checked with [`Raster::check_size`] from
//! the frame header before decoding, input is limited to
//! [`codec::MAX_INPUT_BYTES`] and decoder allocations to
//! [`mapping::MAX_DECODER_BYTES`]. Files without `EOI` are rejected as
//! truncated.
#![forbid(unsafe_code)]

use std::io;

use tiara_format_ports::{Export, ExportMapper, Format, Import, ImportMapper, Raster};

pub mod codec;
pub mod mapping;

use codec::JpegFile;
use mapping::RasterMapper;

pub const FORMAT: Format = Format {
    id: "jpeg",
    name: "JPEG image",
    extensions: &["jpg", "jpeg"],
};

/// Static JPEG adapter.
#[derive(Clone, Copy, Debug, Default)]
pub struct Jpeg;

impl Import<Raster> for Jpeg {
    type Error = io::Error;

    fn import(&self, bytes: &[u8]) -> io::Result<Raster> {
        RasterMapper.to_model(&JpegFile::parse(bytes)?)
    }
}

impl Export<Raster> for Jpeg {
    type Error = io::Error;

    fn export(&self, model: &Raster, output: &mut dyn io::Write) -> io::Result<()> {
        RasterMapper.to_record(model)?.write(output)?;
        output.flush()
    }
}

#[cfg(test)]
mod tests;
