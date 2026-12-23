use std::mem::size_of;

use tiara_circuit::schematic_file::EmbeddedPicture;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, GetDIBits, GetObjectW, HBITMAP,
    HORZRES, HORZSIZE, HPALETTE, RealizePalette, SRCCOPY, SelectPalette, StretchDIBits, VERTRES,
    VERTSIZE,
};

use super::{Recording, Reference, bytes, device_resolution, last_error};

const RECORD_ERROR: &str = "Windows could not record the clipboard bitmap.";

pub(in super::super) struct Bitmap {
    width: i32,
    height: i32,
    pixels: Vec<u8>,
}

impl Bitmap {
    /// The bitmap and optional palette handles must remain valid during the read.
    pub(in super::super) unsafe fn read(
        bitmap: HBITMAP,
        palette: HPALETTE,
    ) -> Result<Self, String> {
        const MAX_PIXELS: i32 = 15 * 1024 * 1024;
        let mut description = BITMAP::default();
        let size = i32::try_from(size_of::<BITMAP>()).map_err(|error| error.to_string())?;
        // SAFETY: The guard or caller keeps the bitmap alive. The pointer has
        // room for the full bitmap description requested by GetObjectW.
        if unsafe { GetObjectW(bitmap, size, (&raw mut description).cast()) } != size {
            return Err(last_error(
                "Windows could not describe the clipboard bitmap",
            ));
        }
        let (width, height) = (description.bmWidth, description.bmHeight);
        let pixel_count = width
            .checked_mul(height)
            .filter(|&count| width > 0 && height > 0 && count <= MAX_PIXELS)
            .ok_or("The clipboard bitmap dimensions are out of range.")?;
        let mut pixels =
            vec![0; usize::try_from(pixel_count * 4).map_err(|error| error.to_string())?];
        let reference = Reference::new(RECORD_ERROR)?;
        let mut info = bitmap_info(width, height)?;
        // SAFETY: The bitmap is not selected into this DC. Its palette remains
        // live until the DC is released, and the 32-bit scan lines fit the buffer.
        unsafe {
            if !palette.is_null()
                && (SelectPalette(reference.0, palette, 1).is_null()
                    || RealizePalette(reference.0) == u32::MAX)
            {
                return Err(last_error(
                    "Windows could not realize the clipboard bitmap palette",
                ));
            }
            let lines = u32::try_from(height).map_err(|error| error.to_string())?;
            if GetDIBits(
                reference.0,
                bitmap,
                0,
                lines,
                pixels.as_mut_ptr().cast(),
                &raw mut info,
                DIB_RGB_COLORS,
            ) != height
            {
                return Err(last_error(
                    "Windows could not read the clipboard bitmap pixels",
                ));
            }
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    #[cfg(feature = "desktop")]
    pub(in super::super) fn into_gif(mut self) -> Result<EmbeddedPicture, String> {
        // GetDIBits returns top-down BGRX. Its unused fourth byte is not alpha.
        for pixel in self.pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
            pixel[3] = 255;
        }
        let raster = tiara_format_ports::Raster::new(
            self.width.unsigned_abs(),
            self.height.unsigned_abs(),
            self.pixels,
        )
        .map_err(|why| why.to_string())?;
        crate::result_image::embed_bitmap(&raster, true)
    }

    pub(in super::super) fn into_picture(self) -> Result<EmbeddedPicture, String> {
        let reference = Reference::new(RECORD_ERROR)?;
        let frame_length = |length, pixels, millimetres| {
            let (pixels, units) = device_resolution(reference.0, pixels, millimetres)?;
            i32::try_from(((i64::from(length) * units + pixels / 2) / pixels).max(1))
                .map_err(|error| error.to_string())
        };
        let frame = RECT {
            left: 0,
            top: 0,
            right: frame_length(self.width, HORZRES, HORZSIZE)?,
            bottom: frame_length(self.height, VERTRES, VERTSIZE)?,
        };
        let recording = Recording::new(&reference, &frame, RECORD_ERROR)?;
        let info = bitmap_info(self.width, self.height)?;
        // SAFETY: The recording DC is live. The source buffer matches the
        // 32-bit top-down header, with no stride padding or indexed palette.
        let lines = unsafe {
            StretchDIBits(
                recording.0,
                0,
                0,
                self.width,
                self.height,
                0,
                0,
                self.width,
                self.height,
                self.pixels.as_ptr().cast(),
                &raw const info,
                DIB_RGB_COLORS,
                SRCCOPY,
            )
        };
        if lines != self.height {
            return Err(last_error(RECORD_ERROR));
        }
        let metafile = recording.finish(RECORD_ERROR)?;
        // SAFETY: The guard owns the metafile until the bytes are copied.
        let bytes = unsafe { bytes(metafile.handle())? };
        EmbeddedPicture::from_bitmap_metafile(&bytes).map_err(|error| error.to_string())
    }
}

fn bitmap_info(width: i32, height: i32) -> Result<BITMAPINFO, String> {
    Ok(BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: u32::try_from(size_of::<BITMAPINFOHEADER>())
                .map_err(|error| error.to_string())?,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..BITMAPINFOHEADER::default()
        },
        ..BITMAPINFO::default()
    })
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::path::Path;
    use std::ptr::{copy_nonoverlapping, null_mut};

    use tiara_circuit::schematic_document::{Point, Sheet};
    use tiara_circuit::schematic_file::{self, PictureContent};
    use windows_sys::Win32::Graphics::Gdi::{CreateDIBSection, DeleteObject};

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    struct BitmapHandle(HBITMAP);

    impl Drop for BitmapHandle {
        fn drop(&mut self) {
            // SAFETY: The guard owns this unselected test bitmap.
            unsafe { DeleteObject(self.0) };
        }
    }

    fn test_bitmap(width: i32, height: i32, source: &[u8]) -> Result<BitmapHandle, String> {
        let info = bitmap_info(width, height)?;
        let mut pixels = null_mut();
        // SAFETY: The header and out pointer are valid. A null mapping handle
        // requests GDI-owned storage for width by height 32-bit pixels.
        let handle = unsafe {
            CreateDIBSection(
                null_mut(),
                &raw const info,
                DIB_RGB_COLORS,
                &raw mut pixels,
                null_mut(),
                0,
            )
        };
        if handle.is_null() {
            return Err(last_error("Windows could not create the bitmap fixture"));
        }
        let guard = BitmapHandle(handle);
        if pixels.is_null() || usize::try_from(width * height * 4) != Ok(source.len()) {
            return Err("The bitmap fixture does not match the allocated DIB.".into());
        }
        // SAFETY: The validated source fills exactly the newly allocated DIB.
        unsafe { copy_nonoverlapping(source.as_ptr(), pixels.cast(), source.len()) };
        Ok(guard)
    }

    #[cfg(feature = "desktop")]
    #[test]
    fn clipboard_bitmap_gif_mode_reads_bgrx_and_forces_opaque_pixels() -> TestResult {
        use tiara_format_ports::Import;
        let handle = test_bitmap(2, 1, &[3, 2, 1, 0, 255, 0, 0, 0])?;
        // SAFETY: The fixture owns the live unselected true-colour bitmap.
        let bitmap = unsafe { Bitmap::read(handle.0, null_mut())? };
        let image = bitmap.into_gif()?;
        let gif = crate::editor::schematic_picture_preview(&image)?;
        let decoded = tiara_format_gif::Gif.import(&gif)?;
        assert_eq!(decoded.rgba(), [1, 2, 3, 255, 0, 0, 255, 255]);
        Ok(())
    }

    #[test]
    fn clipboard_bitmap_replays_every_true_color_pixel_in_the_original_order() -> TestResult {
        let (width, height) = (23, 19);
        // More than 256 colors and independently distinct rows and columns.
        let expected = (0_u32..u32::try_from(width * height)?)
            .flat_map(|index| {
                let [low, high, _, _] = index.to_le_bytes();
                [low, high, low.wrapping_mul(3), 255]
            })
            .collect::<Vec<_>>();
        let bgra = expected
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[2], p[1], p[0], 0])
            .collect::<Vec<_>>();
        let handle = test_bitmap(width, height, &bgra)?;
        // SAFETY: The fixture owns the live unselected bitmap. It has no palette.
        let bitmap = unsafe { Bitmap::read(handle.0, null_mut())? };
        assert_eq!((bitmap.width, bitmap.height), (width, height));
        let image = bitmap.into_picture()?;
        let png = crate::editor::schematic_picture_preview(&image)?;
        let mut reader = png::Decoder::new(Cursor::new(png)).read_info()?;
        let mut pixels = vec![
            0;
            reader
                .output_buffer_size()
                .ok_or("Missing preview buffer size")?
        ];
        let header = reader.next_frame(&mut pixels)?;
        // The workbench renders small native pictures at twice their sheet resolution.
        assert_eq!(
            (header.width, header.height),
            (u32::try_from(width * 2)?, u32::try_from(height * 2)?)
        );
        let expected_stride = usize::try_from(width * 4)?;
        for (y, row) in pixels[..header.buffer_size()]
            .chunks_exact(expected_stride * 2)
            .enumerate()
        {
            let source = &expected[(y / 2) * expected_stride..][..expected_stride];
            for (x, pixel) in row.as_chunks::<4>().0.iter().enumerate() {
                assert_eq!(
                    pixel,
                    &source[(x / 2) * 4..][..4],
                    "Color changed at {x},{y}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn clipboard_bitmap_keeps_its_picture_mode_and_metafile_through_native_save() -> TestResult {
        let handle = test_bitmap(2, 1, &[1, 2, 3, 0, 4, 5, 6, 0])?;
        // SAFETY: The fixture owns the live unselected bitmap. It has no palette.
        let bitmap = unsafe { Bitmap::read(handle.0, null_mut())? };
        let image = bitmap.into_picture()?;
        let Some(PictureContent::EnhancedMetafile { bytes, .. }) = image.content() else {
            return Err("The clipboard picture lost its metafile payload.".into());
        };
        assert_ne!(image, EmbeddedPicture::from_enhanced_metafile(bytes)?);
        assert_eq!(
            image
                .appearance()
                .ok_or("Missing picture appearance")?
                .border_width,
            1
        );
        let mut sheet = Sheet::default();
        sheet
            .place_picture(Point::new(8, -4), image.clone())
            .ok_or("Picture placement failed")?;
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp/tauri-draft-tests");
        std::fs::create_dir_all(&folder)?;
        let path = folder.join(format!("{}-clipboard-bitmap.tsc", std::process::id()));
        schematic_file::write(&path, &mut sheet)?;
        let reopened = schematic_file::read(&path)?;
        std::fs::remove_file(path)?;
        let stored = reopened
            .pictures()
            .first()
            .ok_or("No reopened clipboard picture")?;
        assert_eq!(stored.native_anchor(), [64, -32]);
        assert_eq!(stored.image(), &image);
        Ok(())
    }
}
