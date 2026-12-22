//! Native DDB picture content, separate from application icon artwork.
//!
//! `FUN_01797160` writes the origin, four frame bytes, bitmap/text lengths,
//! scale, and payload. `FUN_00c3bf30` supplies scale one before version 0x104.
//! `FUN_017b7590` selects frame zero from the horizontal strip. `FUN_017b7960`
//! uses the top-left source color as transparent and divides size by scale.
//! This decoder supports the uncompressed 24-bit BMP format found in all
//! 55 first-element pictures in the eleven installed libraries. Other formats
//! are refused. Original primitive bytes remain owned by the DDB reader.

use crate::ddb_device::Place;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A lossless rectangle of identical source pixels, excluding the transparent
/// key. Adjacent rows are combined only when their runs match exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PixelRun {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub rgb: [u8; 3],
}

/// The first frame of a native picture. No installation bytes are embedded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub at: Place,
    pub frame_count: u32,
    pub width: u32,
    pub height: u32,
    pub runs: Arc<[PixelRun]>,
    /// White-backed grayscale content can use the current theme's ink color.
    pub monochrome: bool,
    scale_bits: u32,
}

impl Picture {
    /// Pixels in one native drawing unit. The reader validates this value.
    #[must_use]
    pub const fn pixels_per_unit(&self) -> f32 {
        f32::from_bits(self.scale_bits)
    }

    /// Decode supported picture content. Invalid or unknown encodings fail.
    #[must_use]
    pub fn decode(body: &[u8], version: u32) -> Option<Self> {
        let modern = version >= 0x104;
        let start: usize = if modern { 20 } else { 16 };
        let header = body.get(..start)?;
        let at = Place {
            x: i16::from_le_bytes([header[0], header[1]]),
            y: i16::from_le_bytes([header[2], header[3]]),
        };
        let frames = u32::from(header[4])
            * u32::from(header[5])
            * (u32::from(header[6]) + u32::from(header[7]) + 1);
        let bitmap_size = usize::try_from(number(header, 8)?).ok()?;
        let text_size = usize::try_from(number(header, 12)?).ok()?;
        let end = start.checked_add(bitmap_size)?;
        if end.checked_add(text_size)? != body.len() || frames == 0 {
            return None;
        }
        let scale = if modern {
            f32::from_bits(number(header, 16)?)
        } else {
            1.0
        };
        if !scale.is_finite() || scale <= 0.0 {
            return None;
        }
        let bitmap = body.get(start..end)?;
        let frame = BitmapFrame::decode(bitmap, frames)?;
        let width = u32::try_from(frame.width).ok()?;
        let height = u32::try_from(frame.height).ok()?;
        // The recovered picture object stores its native dimensions as i32.
        if f64::from(width.max(height)) / f64::from(scale) > f64::from(i32::MAX) {
            return None;
        }
        let runs = decode_runs(bitmap, &frame)?;
        let monochrome = frame.key == [255; 3]
            && runs
                .iter()
                .all(|run| run.rgb[0] == run.rgb[1] && run.rgb[1] == run.rgb[2]);
        Some(Self {
            at,
            frame_count: frames,
            width,
            height,
            runs: runs.into(),
            monochrome,
            scale_bits: scale.to_bits(),
        })
    }
}

struct BitmapFrame {
    start: usize,
    stride: usize,
    width: usize,
    height: usize,
    bottom_up: bool,
    key: [u8; 3],
}

impl BitmapFrame {
    fn decode(bitmap: &[u8], frames: u32) -> Option<Self> {
        let header = bitmap.get(..54)?;
        if &header[..2] != b"BM"
            || number(header, 14)? < 40
            || header[26..30] != [1, 0, 24, 0]
            || number(header, 30)? != 0
        {
            return None;
        }
        let across = i32::from_le_bytes(header.get(18..22)?.try_into().ok()?);
        let down = i32::from_le_bytes(header.get(22..26)?.try_into().ok()?);
        let across = usize::try_from(across).ok()?;
        let height = usize::try_from(down.checked_abs()?).ok()?;
        let frames = usize::try_from(frames).ok()?;
        if across == 0 || height == 0 || across % frames != 0 {
            return None;
        }
        let start = usize::try_from(number(header, 10)?).ok()?;
        let dib_end = 14_usize.checked_add(usize::try_from(number(header, 14)?).ok()?)?;
        let stride = across.checked_mul(3)?.checked_add(3)? / 4 * 4;
        let end = start.checked_add(stride.checked_mul(height)?)?;
        let declared = usize::try_from(number(header, 2)?).ok()?;
        if start < dib_end || end > bitmap.len() || declared < end || declared > bitmap.len() {
            return None;
        }
        let top = if down > 0 { height - 1 } else { 0 };
        let key_at = start.checked_add(top.checked_mul(stride)?)?;
        let key = rgb(bitmap.get(key_at..key_at + 3)?)?;
        Some(Self {
            start,
            stride,
            width: across / frames,
            height,
            bottom_up: down > 0,
            key,
        })
    }
}

fn decode_runs(bitmap: &[u8], frame: &BitmapFrame) -> Option<Vec<PixelRun>> {
    let mut runs: Vec<PixelRun> = Vec::new();
    for y in 0..frame.height {
        let row = if frame.bottom_up {
            frame.height - 1 - y
        } else {
            y
        };
        let start = frame.start + row * frame.stride;
        let row = bitmap.get(start..start + frame.width * 3)?;
        for (x, pixel) in row.as_chunks::<3>().0.iter().enumerate() {
            let color = rgb(pixel)?;
            if color == frame.key {
                continue;
            }
            let x = u32::try_from(x).ok()?;
            let y = u32::try_from(y).ok()?;
            if let Some(last) = runs.last_mut()
                && last.y == y
                && last.x + last.width == x
                && last.rgb == color
            {
                last.width += 1;
            } else {
                runs.push(PixelRun {
                    x,
                    y,
                    width: 1,
                    height: 1,
                    rgb: color,
                });
            }
        }
    }
    Some(merge_rows(runs))
}

fn merge_rows(rows: Vec<PixelRun>) -> Vec<PixelRun> {
    let mut runs: Vec<PixelRun> = Vec::new();
    let mut previous = BTreeMap::new();
    for row in rows {
        let key = (row.x, row.width, row.rgb);
        if let Some(&index) = previous.get(&key) {
            let last: &mut PixelRun = &mut runs[index];
            if last.y + last.height == row.y {
                last.height += 1;
                continue;
            }
        }
        previous.insert(key, runs.len());
        runs.push(row);
    }
    runs
}

fn rgb(pixel: &[u8]) -> Option<[u8; 3]> {
    Some([*pixel.get(2)?, *pixel.get(1)?, *pixel.first()?])
}

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

#[cfg(test)]
#[path = "ddb_picture_tests.rs"]
mod tests;
