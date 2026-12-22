use std::mem::size_of;
use std::ptr::{NonNull, null_mut};

use tiara_circuit::schematic_file::PictureContent;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    DeleteDC, DeleteEnhMetaFile, DeleteObject, GdiFlush, HBITMAP, HDC, HENHMETAFILE, HGDIOBJ,
    MM_ANISOTROPIC, PlayEnhMetaFile, SelectObject, SetEnhMetaFileBits,
};
use windows_sys::Win32::System::DataExchange::{METAFILEPICT, SetWinMetaFileBits};

struct Metafile(HENHMETAFILE);

impl Metafile {
    fn open(content: PictureContent<'_>) -> Result<Self, String> {
        let length = |bytes: &[u8]| u32::try_from(bytes.len()).map_err(|error| error.to_string());
        // SAFETY: Each input buffer is live and accessible for its checked length.
        // The returned handles, when non-null, are owned by this adapter.
        let handle = unsafe {
            match content {
                PictureContent::EnhancedMetafile { bytes, .. } => {
                    SetEnhMetaFileBits(length(bytes)?, bytes.as_ptr())
                }
                PictureContent::LegacyMetafile { bytes, .. } => {
                    // FUN_010b6c40 uses anisotropic conversion without a suggested extent.
                    let mapping = METAFILEPICT {
                        mm: MM_ANISOTROPIC,
                        xExt: 0,
                        yExt: 0,
                        hMF: null_mut(),
                    };
                    SetWinMetaFileBits(
                        length(bytes)?,
                        bytes.as_ptr(),
                        null_mut(),
                        &raw const mapping,
                    )
                }
                PictureContent::Gif(_) => {
                    return Err("The picture is not a Windows metafile.".into());
                }
            }
        };
        if handle.is_null() {
            return Err("Windows could not open the stored schematic metafile.".into());
        }
        Ok(Self(handle))
    }
}

impl Drop for Metafile {
    fn drop(&mut self) {
        // SAFETY: This adapter owns the metafile and no playback is pending.
        unsafe { DeleteEnhMetaFile(self.0) };
    }
}

struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    pixels: NonNull<u32>,
    pixel_count: usize,
    target: RECT,
}

impl Surface {
    fn new([width, height]: [i32; 2]) -> Result<Self, String> {
        if !(1..=2048).contains(&width) || !(1..=2048).contains(&height) {
            return Err("The schematic picture preview dimensions are out of range.".into());
        }
        let pixel_count = usize::try_from(width * height).map_err(|error| error.to_string())?;
        let info = BITMAPINFO {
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
        };
        // SAFETY: The null reference DC requests a compatible memory DC. The
        // bitmap header and out pointer are valid for CreateDIBSection.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return Err("Windows could not allocate a picture drawing context.".into());
            }
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(
                dc,
                &raw const info,
                DIB_RGB_COLORS,
                &raw mut bits,
                null_mut(),
                0,
            );
            if let Some(pixels) = NonNull::new(bits.cast::<u32>()).filter(|_| !bitmap.is_null()) {
                let previous = SelectObject(dc, bitmap);
                if !previous.is_null() {
                    return Ok(Self {
                        dc,
                        bitmap,
                        previous,
                        pixels,
                        pixel_count,
                        target: RECT {
                            left: 0,
                            top: 0,
                            right: width,
                            bottom: height,
                        },
                    });
                }
            }
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            DeleteDC(dc);
        }
        Err("Windows could not allocate the schematic picture bitmap.".into())
    }

    fn paint(&mut self, metafile: &Metafile, background: u32) -> Result<&[u32], String> {
        // SAFETY: The surface owns an allocated 32-bit bitmap of pixel_count
        // pixels. Its DC and the borrowed metafile are valid for the duration
        // of playback. Flush GDI before either reading or rewriting its bits.
        unsafe {
            if GdiFlush() == 0 {
                return Err("Windows could not synchronize the picture surface.".into());
            }
            std::slice::from_raw_parts_mut(self.pixels.as_ptr(), self.pixel_count).fill(background);
            let played = PlayEnhMetaFile(self.dc, metafile.0, &raw const self.target);
            let flushed = GdiFlush();
            if played == 0 || flushed == 0 {
                return Err("Windows could not draw the schematic metafile.".into());
            }
            Ok(std::slice::from_raw_parts(
                self.pixels.as_ptr(),
                self.pixel_count,
            ))
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: Restore the original bitmap before releasing the replacement
        // bitmap and its memory DC. These handles belong to this surface.
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

pub(super) fn preview(
    content: PictureContent<'_>,
    size: [i32; 2],
    background: Option<u32>,
) -> Result<Vec<u8>, String> {
    let metafile = Metafile::open(content)?;
    let mut surface = Surface::new(size)?;
    let mut rgba = Vec::with_capacity(surface.pixel_count * 4);
    if let Some(color) = background {
        let [red, green, blue, _] = color.to_le_bytes();
        let pixels = surface.paint(&metafile, u32::from_be_bytes([0, red, green, blue]))?;
        for pixel in pixels {
            let [_, red, green, blue] = pixel.to_be_bytes();
            rgba.extend([red, green, blue, 255]);
        }
    } else {
        let black = surface.paint(&metafile, 0)?.to_vec();
        let white = surface.paint(&metafile, 0x00ff_ffff)?;
        for (dark, light) in black.into_iter().zip(white.iter().copied()) {
            rgba.extend(transparent_pixel(dark, light));
        }
    }

    let mut bytes = Vec::new();
    let [width, height] = size;
    let mut encoder = png::Encoder::new(
        &mut bytes,
        u32::try_from(width).map_err(|error| error.to_string())?,
        u32::try_from(height).map_err(|error| error.to_string())?,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
    writer
        .write_image_data(&rgba)
        .map_err(|error| error.to_string())?;
    writer.finish().map_err(|error| error.to_string())?;
    Ok(bytes)
}

fn transparent_pixel(dark: u32, light: u32) -> [u8; 4] {
    let [_, red, green, blue] = dark.to_be_bytes();
    let [_, light_red, light_green, light_blue] = light.to_be_bytes();
    // The white pass adds 255 * (1 - alpha) to each premultiplied channel.
    // Median coverage is stable for GDI's subpixel text rendering.
    let mut uncovered = [
        light_red.saturating_sub(red),
        light_green.saturating_sub(green),
        light_blue.saturating_sub(blue),
    ];
    uncovered.sort_unstable();
    let alpha = 255 - uncovered[1];
    if alpha == 0 {
        return [0; 4];
    }
    let alpha = u32::from(alpha);
    let straight = |channel: u8| {
        let expanded = (u32::from(channel) * 255 + alpha / 2) / alpha;
        u8::try_from(expanded).unwrap_or(255)
    };
    [
        straight(red),
        straight(green),
        straight(blue),
        255 - uncovered[1],
    ]
}
