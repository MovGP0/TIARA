//! `GIF image` import and export boundary (TIARA-8a4.36.45).
//!
//! Export writes one static, indexed frame composited over white. Pictures
//! with more than 256 colours are quantized. Import reads one frame covering
//! the whole picture and refuses animated or cropped images by name.
#![forbid(unsafe_code)]

use std::io;

use tiara_format_ports::{Export, ExportMapper, Format, Import, ImportMapper, Raster};

pub mod codec;
pub mod mapper;

use mapper::RasterMapper;

pub const FORMAT: Format = Format {
    id: "gif",
    name: "GIF image",
    extensions: &["gif"],
};

/// Adapter for static pictures stored as single-frame GIF files.
pub struct Gif;

impl Import<Raster> for Gif {
    type Error = io::Error;

    fn import(&self, bytes: &[u8]) -> io::Result<Raster> {
        RasterMapper.to_model(codec::GifFile::parse(bytes)?.image())
    }
}

impl Export<Raster> for Gif {
    type Error = io::Error;

    fn export(&self, model: &Raster, output: &mut dyn io::Write) -> io::Result<()> {
        codec::write(output, &RasterMapper.to_record(model)?)
    }
}

#[cfg(test)]
mod tests;
