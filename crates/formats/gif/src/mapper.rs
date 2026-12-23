//! Translation between indexed GIF records and TIARA rasters.

use std::io;

use tiara_format_ports::{ExportMapper, ImportMapper, Raster};

use crate::codec::IndexedImage;

/// `gif` documents 10 as its balance of quantizer speed and quality. Pictures
/// with at most 256 colours keep an exact colour table regardless.
const QUANTIZER_SPEED: i32 = 10;

/// Import yields opaque palette colours and fully transparent pixels for the
/// transparent index.
///
/// Export composites straight alpha over white, writes no
/// transparent index and reduces pictures with more than 256 colours.
pub struct RasterMapper;

impl ImportMapper<IndexedImage, Raster> for RasterMapper {
    type Error = io::Error;

    fn to_model(&self, record: &IndexedImage) -> io::Result<Raster> {
        let colours = record.palette.as_chunks::<3>().0;
        let mut rgba = Vec::with_capacity(record.indices.len() * 4);
        for &index in &record.indices {
            if record.transparent == Some(index) {
                rgba.extend_from_slice(&[0; 4]);
                continue;
            }
            let Some(&[red, green, blue]) = colours.get(usize::from(index)) else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "A GIF pixel refers to a colour outside the colour table.",
                ));
            };
            rgba.extend_from_slice(&[red, green, blue, u8::MAX]);
        }
        Raster::new(u32::from(record.width), u32::from(record.height), rgba)
    }
}

impl ExportMapper<Raster, IndexedImage> for RasterMapper {
    type Error = io::Error;

    fn to_record(&self, model: &Raster) -> io::Result<IndexedImage> {
        let side = |value: u32| {
            u16::try_from(value).map_err(|_| {
                io::Error::new(
                    io::ErrorKind::Unsupported,
                    "GIF images are limited to 65535 pixels per side.",
                )
            })
        };
        let width = side(model.width())?;
        let height = side(model.height())?;
        let rgb = model.rgb_on_white();
        let frame = gif::Frame::from_rgb_speed(width, height, &rgb, QUANTIZER_SPEED);
        Ok(IndexedImage {
            width,
            height,
            palette: frame.palette.unwrap_or_default(),
            transparent: None,
            indices: frame.buffer.into_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use tiara_format_ports::{ExportMapper, ImportMapper};

    use super::{IndexedImage, RasterMapper};

    fn record(indices: Vec<u8>, transparent: Option<u8>) -> IndexedImage {
        IndexedImage {
            width: 3,
            height: 1,
            palette: vec![10, 20, 30, 40, 50, 60],
            transparent,
            indices,
        }
    }

    #[test]
    fn maps_palette_entries_and_the_transparent_index() -> io::Result<()> {
        let raster = RasterMapper.to_model(&record(vec![1, 0, 1], Some(0)))?;
        assert_eq!(
            raster.rgba(),
            [40, 50, 60, 255, 0, 0, 0, 0, 40, 50, 60, 255]
        );
        Ok(())
    }

    #[test]
    fn refuses_an_index_beyond_the_colour_table() {
        let error = RasterMapper.to_model(&record(vec![0, 1, 2], None));
        assert_eq!(error.map_err(|e| e.kind()), Err(io::ErrorKind::InvalidData));
    }

    #[test]
    fn export_keeps_an_exact_table_for_few_colours() -> io::Result<()> {
        let raster = tiara_format_ports::Raster::new(2, 1, vec![1, 2, 3, 255, 9, 8, 7, 0])?;
        let image = RasterMapper.to_record(&raster)?;
        let rgb = raster.rgb_on_white();
        let colours = image.palette.as_chunks::<3>().0;
        let restored: Vec<u8> = image
            .indices
            .iter()
            .flat_map(|&i| colours[usize::from(i)])
            .collect();
        assert_eq!(restored, rgb);
        assert_eq!(image.transparent, None);
        Ok(())
    }
}
