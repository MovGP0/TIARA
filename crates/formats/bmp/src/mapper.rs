//! Translation between 24-bit bitmap records and TIARA rasters.

use std::{convert::Infallible, io};

use tiara_format_ports::{ExportMapper, ImportMapper, Raster};

use crate::codec::Bitmap;

/// A bitmap has no alpha channel. Import makes every pixel opaque; export
/// composites straight alpha over white, which loses transparency.
pub struct RasterMapper;

impl ImportMapper<Bitmap, Raster> for RasterMapper {
    type Error = io::Error;

    fn to_model(&self, record: &Bitmap) -> io::Result<Raster> {
        let rgba = record
            .rgb
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[red, green, blue]| [red, green, blue, u8::MAX])
            .collect();
        Raster::new(record.width, record.height, rgba)
    }
}

impl ExportMapper<Raster, Bitmap> for RasterMapper {
    type Error = Infallible;

    fn to_record(&self, model: &Raster) -> Result<Bitmap, Infallible> {
        Ok(Bitmap {
            width: model.width(),
            height: model.height(),
            rgb: model.rgb_on_white(),
        })
    }
}
