//! Mapping between [`JpegFile`] records and straight-alpha [`Raster`] pixels.

use std::io::{self, Cursor};

use image::codecs::jpeg::{JpegDecoder, JpegEncoder};
use image::{DynamicImage, ExtendedColorType, ImageDecoder, ImageError, Limits};
use tiara_format_ports::{ExportMapper, ImportMapper, Raster};

use crate::codec::JpegFile;

/// Quality written on export, on the 1 to 100 scale of the IJG tables.
pub const QUALITY: u8 = 95;
/// Largest decoder allocation: a maximum raster at four bytes per pixel
/// (CMYK) twice over, plus headroom for component planes.
pub const MAX_DECODER_BYTES: u64 = Raster::MAX_PIXELS as u64 * 8 + (16 << 20);

/// Converts baseline and progressive JPEG to opaque RGBA8, and RGBA8 to a
/// baseline JPEG composited over white, since JPEG has no alpha channel.
#[derive(Clone, Copy, Debug, Default)]
pub struct RasterMapper;

impl ImportMapper<JpegFile, Raster> for RasterMapper {
    type Error = io::Error;

    fn to_model(&self, file: &JpegFile) -> io::Result<Raster> {
        let frame = file.frame()?;
        let (width, height) = (u32::from(frame.width), u32::from(frame.height));
        Raster::check_size(width, height)?;
        let bytes = file.to_bytes()?;
        let mut decoder = JpegDecoder::new(Cursor::new(bytes.as_slice())).map_err(image_error)?;
        decoder
            .set_limits(limits(width, height))
            .map_err(image_error)?;
        if decoder.dimensions() != (width, height) || decoder.total_bytes() > MAX_DECODER_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "The JPEG image size is inconsistent.",
            ));
        }
        let image = DynamicImage::from_decoder(decoder)
            .map_err(image_error)?
            .into_rgba8();
        let (width, height) = image.dimensions();
        Raster::new(width, height, image.into_raw())
    }
}

impl ExportMapper<Raster, JpegFile> for RasterMapper {
    type Error = io::Error;

    fn to_record(&self, raster: &Raster) -> io::Result<JpegFile> {
        if u16::try_from(raster.width()).is_err() || u16::try_from(raster.height()).is_err() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "JPEG cannot store a side longer than 65535 pixels.",
            ));
        }
        let rgb = raster.rgb_on_white();
        let mut bytes = Vec::new();
        JpegEncoder::new_with_quality(&mut bytes, QUALITY)
            .encode(
                &rgb,
                raster.width(),
                raster.height(),
                ExtendedColorType::Rgb8,
            )
            .map_err(image_error)?;
        JpegFile::parse(&bytes)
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
