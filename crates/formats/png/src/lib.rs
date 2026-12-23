//! `PNG image` import and export boundary (TIARA-8a4.36.46).
//!
//! Scope: one static PNG picture to and from a straight-alpha RGBA8
//! [`Raster`]. Every colour type and bit depth is read; 16-bit samples are
//! reduced to 8 bits. Animated PNG (`APNG`) files are refused rather than
//! reduced to their default image. Export always writes 8-bit RGBA.
//!
//! [`codec`] reads and writes the chunk stream and keeps unknown chunks and
//! trailing bytes. [`mapping`] decodes and encodes pixels. Dimensions are
//! checked with [`Raster::check_size`] from `IHDR` before decompression, input
//! is limited to [`codec::MAX_INPUT_BYTES`] and decoder allocations to
//! [`mapping::MAX_DECODER_BYTES`].
#![forbid(unsafe_code)]

use std::io;

use tiara_format_ports::{Export, ExportMapper, Format, Import, ImportMapper, Raster};

pub mod codec;
pub mod mapping;

use codec::PngFile;
use mapping::RasterMapper;

pub const FORMAT: Format = Format {
    id: "png",
    name: "PNG image",
    extensions: &["png"],
};

/// Static PNG adapter.
#[derive(Clone, Copy, Debug, Default)]
pub struct Png;

impl Import<Raster> for Png {
    type Error = io::Error;

    fn import(&self, bytes: &[u8]) -> io::Result<Raster> {
        RasterMapper.to_model(&PngFile::parse(bytes)?)
    }
}

impl Export<Raster> for Png {
    type Error = io::Error;

    fn export(&self, model: &Raster, output: &mut dyn io::Write) -> io::Result<()> {
        RasterMapper.to_record(model)?.write(output)?;
        output.flush()
    }
}

#[cfg(test)]
mod tests;
