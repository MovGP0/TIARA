//! `Bitmap image` import and export boundary (TIARA-8a4.36.43).
//!
//! Export writes an uncompressed 24-bit bitmap composited over white, with
//! each row padded to four bytes. Import reads the same kind of file, stored
//! bottom-up or top-down, and refuses other bit depths and compression by name.
#![forbid(unsafe_code)]

use std::io;

use tiara_format_ports::{Export, ExportMapper, Format, Import, ImportMapper, Raster};

pub mod codec;
pub mod mapper;

use mapper::RasterMapper;

pub const FORMAT: Format = Format {
    id: "bmp",
    name: "Bitmap image",
    extensions: &["bmp"],
};

/// Adapter for static pictures stored as uncompressed 24-bit Windows bitmaps.
pub struct Bmp;

impl Import<Raster> for Bmp {
    type Error = io::Error;

    fn import(&self, bytes: &[u8]) -> io::Result<Raster> {
        RasterMapper.to_model(codec::BitmapFile::parse(bytes)?.image())
    }
}

impl Export<Raster> for Bmp {
    type Error = io::Error;

    fn export(&self, model: &Raster, output: &mut dyn io::Write) -> io::Result<()> {
        let Ok(record) = RasterMapper.to_record(model);
        codec::write(output, &record)
    }
}

#[cfg(test)]
mod tests;
