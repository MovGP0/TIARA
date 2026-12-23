//! Syntax of uncompressed 24-bit Windows bitmaps (`BI_RGB`).
//!
//! The file is a 14-byte `BITMAPFILEHEADER`, a `BITMAPINFOHEADER` and the
//! pixel array. Each row holds blue, green, red bytes and is padded with zero
//! bytes to a multiple of four. A positive height stores rows bottom-up; a
//! negative height stores them top-down.

use std::io::{self, Write};

use tiara_format_ports::Raster;

/// One decoded or encodable bitmap: top-down rows of red, green, blue bytes
/// without row padding. Padding and row order belong to the file syntax only.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

const FILE_HEADER_SIZE: u32 = 14;
const INFO_HEADER_SIZE: u32 = 40;
const PIXEL_OFFSET: u32 = FILE_HEADER_SIZE + INFO_HEADER_SIZE;
const BI_RGB: u32 = 0;
const BITS_PER_PIXEL: u16 = 24;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn unsupported(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, message)
}

/// Bytes in one unpadded row and in one stored, padded row.
fn row_sizes(width: u32) -> Option<(usize, usize)> {
    let row = usize::try_from(width).ok()?.checked_mul(3)?;
    let stride = row.checked_add(3)? & !3;
    Some((row, stride))
}

fn too_large() -> io::Error {
    io::Error::other("Picture dimensions exceed the supported range.")
}

/// # Errors
/// Rejects a pixel buffer that does not match the dimensions, and reports
/// output failures.
pub fn write(output: &mut dyn Write, bitmap: &Bitmap) -> io::Result<()> {
    Raster::check_size(bitmap.width, bitmap.height)?;
    let (row, stride) = row_sizes(bitmap.width).ok_or_else(too_large)?;
    let rows = usize::try_from(bitmap.height).map_err(|_| too_large())?;
    if row.checked_mul(rows) != Some(bitmap.rgb.len()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Picture dimensions and pixel count differ.",
        ));
    }
    let image_size = stride.checked_mul(rows).ok_or_else(too_large)?;
    let image_size = u32::try_from(image_size).map_err(|_| too_large())?;
    let file_size = image_size.checked_add(PIXEL_OFFSET);
    let file_size = file_size.ok_or_else(too_large)?;
    let width = i32::try_from(bitmap.width).map_err(|_| too_large())?;
    let height = i32::try_from(bitmap.height).map_err(|_| too_large())?;

    let mut header = Vec::with_capacity(54);
    header.extend_from_slice(b"BM");
    header.extend_from_slice(&file_size.to_le_bytes());
    header.extend_from_slice(&[0; 4]); // bfReserved1, bfReserved2
    header.extend_from_slice(&PIXEL_OFFSET.to_le_bytes());
    header.extend_from_slice(&INFO_HEADER_SIZE.to_le_bytes());
    header.extend_from_slice(&width.to_le_bytes());
    header.extend_from_slice(&height.to_le_bytes()); // positive: bottom-up
    header.extend_from_slice(&1_u16.to_le_bytes()); // biPlanes
    header.extend_from_slice(&BITS_PER_PIXEL.to_le_bytes());
    header.extend_from_slice(&BI_RGB.to_le_bytes());
    header.extend_from_slice(&image_size.to_le_bytes());
    // Resolution unstated, all colours used, all colours important.
    header.extend_from_slice(&[0; 16]);
    output.write_all(&header)?;

    // The padding stays zero because only the first `row` bytes are rewritten.
    let mut line = vec![0_u8; stride];
    for source in bitmap.rgb.chunks_exact(row).rev() {
        let pixels = source.as_chunks::<3>().0;
        for (target, &[red, green, blue]) in line.as_chunks_mut::<3>().0.iter_mut().zip(pixels) {
            target.copy_from_slice(&[blue, green, red]);
        }
        output.write_all(&line)?;
    }
    Ok(())
}

fn field<const N: usize>(bytes: &[u8], at: usize) -> io::Result<[u8; N]> {
    bytes
        .get(at..)
        .and_then(<[u8]>::first_chunk::<N>)
        .copied()
        .ok_or_else(|| invalid("The bitmap header is truncated."))
}

/// # Errors
/// Rejects malformed headers and truncated pixel data, and refuses bitmaps
/// other than uncompressed 24-bit ones by name.
pub fn read(bytes: &[u8]) -> io::Result<Bitmap> {
    if !bytes.starts_with(b"BM") {
        return Err(invalid("The file is not a Windows bitmap."));
    }
    if bytes.len() > 128 << 20
        || usize::try_from(u32::from_le_bytes(field(bytes, 2)?)) != Ok(bytes.len())
    {
        return Err(invalid("Invalid bitmap file length."));
    }
    let offset = u32::from_le_bytes(field(bytes, 10)?);
    let info_size = u32::from_le_bytes(field(bytes, 14)?);
    if info_size < INFO_HEADER_SIZE {
        return Err(unsupported(format!(
            "Bitmap headers of {info_size} bytes (OS/2 format) are not supported."
        )));
    }
    if offset
        < info_size
            .checked_add(FILE_HEADER_SIZE)
            .ok_or_else(too_large)?
    {
        return Err(invalid("Bitmap pixels overlap the header."));
    }
    let width = i32::from_le_bytes(field(bytes, 18)?);
    let height = i32::from_le_bytes(field(bytes, 22)?);
    let planes = u16::from_le_bytes(field(bytes, 26)?);
    let bits = u16::from_le_bytes(field(bytes, 28)?);
    let compression = u32::from_le_bytes(field(bytes, 30)?);
    if planes != 1 {
        return Err(invalid("A bitmap must have exactly one colour plane."));
    }
    if bits != BITS_PER_PIXEL {
        return Err(unsupported(format!(
            "{bits}-bit bitmaps are not supported; only 24-bit bitmaps are read."
        )));
    }
    if compression != BI_RGB {
        return Err(unsupported(format!(
            "Compressed bitmaps (method {compression}) are not supported."
        )));
    }
    if width < 0 {
        return Err(invalid("The bitmap width is negative."));
    }
    let width = width.unsigned_abs();
    let top_down = height < 0;
    let height = height.unsigned_abs();
    Raster::check_size(width, height)?;

    let (row, stride) = row_sizes(width).ok_or_else(too_large)?;
    let rows = usize::try_from(height).map_err(|_| too_large())?;
    let truncated = || invalid("The bitmap pixel data is truncated.");
    let needed = stride.checked_mul(rows).ok_or_else(too_large)?;
    let declared = u32::from_le_bytes(field(bytes, 34)?);
    if declared != 0 && usize::try_from(declared) != Ok(needed) {
        return Err(invalid("Bitmap image size conflicts with its dimensions."));
    }
    let start = usize::try_from(offset).map_err(|_| truncated())?;
    let end = start.checked_add(needed).ok_or_else(truncated)?;
    let pixels = bytes.get(start..end).ok_or_else(truncated)?;

    let mut rgb = Vec::with_capacity(row * rows);
    for index in 0..rows {
        let stored = if top_down { index } else { rows - 1 - index };
        let line = &pixels[stored * stride..][..row];
        let line = line.as_chunks::<3>().0;
        rgb.extend(
            line.iter()
                .flat_map(|&[blue, green, red]| [red, green, blue]),
        );
    }
    Ok(Bitmap { width, height, rgb })
}

/// Immutable view of a decoded picture and the original file.
///
/// Rewriting the
/// unchanged file retains opaque metadata, original byte order and padding.
/// Mapping through a raster instead produces a fresh, canonical file.
pub struct BitmapFile<'a> {
    original: &'a [u8],
    image: Bitmap,
}
impl<'a> BitmapFile<'a> {
    /// # Errors
    /// Reports malformed data or unsupported image features.
    pub fn parse(bytes: &'a [u8]) -> io::Result<Self> {
        Ok(Self {
            original: bytes,
            image: read(bytes)?,
        })
    }
    #[must_use]
    pub const fn image(&self) -> &Bitmap {
        &self.image
    }
    /// # Errors
    /// Forwards destination write failures.
    pub fn write(&self, out: &mut dyn Write) -> io::Result<()> {
        out.write_all(self.original)
    }
}
