//! Mapping between [`PngFile`] records and straight-alpha [`Raster`] pixels.

use std::io::{self, Cursor};

use image::codecs::png::{PngDecoder, PngEncoder};
use image::{DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageError, Limits};
use tiara_format_ports::{ExportMapper, ImportMapper, Raster};

use crate::codec::PngFile;

/// Largest decoder allocation: a maximum raster at 16-bit RGBA plus headroom.
pub const MAX_DECODER_BYTES: u64 = Raster::MAX_PIXELS as u64 * 8 + (16 << 20);

/// Converts static PNG files to RGBA8 and RGBA8 to PNG. PNG stores straight
/// alpha, so alpha and colour values pass through unchanged at 8 bits.
#[derive(Clone, Copy, Debug, Default)]
pub struct RasterMapper;

impl ImportMapper<PngFile, Raster> for RasterMapper {
    type Error = io::Error;

    fn to_model(&self, file: &PngFile) -> io::Result<Raster> {
        let header = file.header()?;
        Raster::check_size(header.width, header.height)?;
        if file.is_animated() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Animated PNG files are not supported.",
            ));
        }
        let bytes = file.to_bytes()?;
        let decoder = PngDecoder::with_limits(
            Cursor::new(bytes.as_slice()),
            limits(header.width, header.height),
        )
        .map_err(image_error)?;
        if decoder.dimensions() != (header.width, header.height)
            || decoder.total_bytes() > MAX_DECODER_BYTES
        {
            return Err(invalid("The PNG image size is inconsistent."));
        }
        let image = DynamicImage::from_decoder(decoder)
            .map_err(image_error)?
            .into_rgba8();
        let (width, height) = image.dimensions();
        Raster::new(width, height, image.into_raw())
    }
}

impl ExportMapper<Raster, PngFile> for RasterMapper {
    type Error = io::Error;

    /// Encodes 8-bit RGBA, colour type 6, without interlacing.
    fn to_record(&self, raster: &Raster) -> io::Result<PngFile> {
        let mut bytes = Vec::new();
        PngEncoder::new(&mut bytes)
            .write_image(
                raster.rgba(),
                raster.width(),
                raster.height(),
                ExtendedColorType::Rgba8,
            )
            .map_err(image_error)?;
        PngFile::parse(&bytes)
    }
}

fn limits(width: u32, height: u32) -> Limits {
    let mut limits = Limits::no_limits();
    limits.max_image_width = Some(width);
    limits.max_image_height = Some(height);
    limits.max_alloc = Some(MAX_DECODER_BYTES);
    limits
}

fn image_error(error: ImageError) -> io::Error {
    match error {
        ImageError::IoError(error) => error,
        other => io::Error::new(io::ErrorKind::InvalidData, other),
    }
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
