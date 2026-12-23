//! GIF syntax through the `gif` crate, limited to one full-screen frame.

use std::{
    borrow::Cow,
    io::{self, Write},
};

use tiara_format_ports::Raster;

/// One static GIF picture as stored: a colour table of red, green, blue
/// triples, an optional transparent index and one index per pixel, top-down.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IndexedImage {
    pub width: u16,
    pub height: u16,
    pub palette: Vec<u8>,
    pub transparent: Option<u8>,
    pub indices: Vec<u8>,
}

fn unsupported(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, message)
}

fn decoding(error: gif::DecodingError) -> io::Error {
    match error {
        gif::DecodingError::Io(error) => error,
        other @ gif::DecodingError::Format(_) => io::Error::new(io::ErrorKind::InvalidData, other),
    }
}

fn encoding(error: gif::EncodingError) -> io::Error {
    match error {
        gif::EncodingError::Io(error) => error,
        other @ gif::EncodingError::Format(_) => io::Error::new(io::ErrorKind::InvalidInput, other),
    }
}

/// # Errors
/// Rejects malformed data and oversized screens, and refuses animated files
/// and frames that do not cover the whole logical screen.
pub fn read(bytes: &[u8]) -> io::Result<IndexedImage> {
    if bytes.len() > 64 << 20 || bytes.last() != Some(&0x3b) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid GIF size or missing trailer.",
        ));
    }
    let mut options = gif::DecodeOptions::new();
    options.check_lzw_end_code(true);
    if let Some(limit) = std::num::NonZeroU64::new(u64::from(Raster::MAX_PIXELS)) {
        options.set_memory_limit(gif::MemoryLimit::Bytes(limit));
    }
    options.set_color_output(gif::ColorOutput::Indexed);
    let mut decoder = options.read_info(bytes).map_err(decoding)?;
    let (width, height) = (decoder.width(), decoder.height());
    Raster::check_size(u32::from(width), u32::from(height))?;

    let Some(frame) = decoder.read_next_frame().map_err(decoding)? else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "The GIF file contains no image.",
        ));
    };
    let covers_screen =
        frame.left == 0 && frame.top == 0 && frame.width == width && frame.height == height;
    if !covers_screen {
        return Err(unsupported(
            "Cropped GIF images are not supported; the frame must cover the whole picture.",
        ));
    }
    let transparent = frame.transparent;
    let indices = frame.buffer.to_vec();
    let palette = decoder.palette().map_err(decoding)?.to_vec();

    match decoder.next_frame_info() {
        Ok(Some(_)) => Err(unsupported("Animated GIF images are not supported.")),
        Ok(None) => Ok(()),
        Err(error) => Err(decoding(error)),
    }?;

    Ok(IndexedImage {
        width,
        height,
        palette,
        transparent,
        indices,
    })
}

/// # Errors
/// Rejects inconsistent records and reports encoding or output failures.
pub fn write(output: &mut dyn Write, image: &IndexedImage) -> io::Result<()> {
    let pixels = usize::from(image.width) * usize::from(image.height);
    let colours = image.palette.len();
    let table_fits = (3..=768).contains(&colours) && colours.is_multiple_of(3);
    if image.indices.len() != pixels || !table_fits {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "The GIF colour table or pixel count is inconsistent.",
        ));
    }
    let mut encoder =
        gif::Encoder::new(output, image.width, image.height, &[]).map_err(encoding)?;
    let frame = gif::Frame {
        width: image.width,
        height: image.height,
        palette: Some(image.palette.clone()),
        transparent: image.transparent,
        buffer: Cow::Borrowed(image.indices.as_slice()),
        ..gif::Frame::default()
    };
    encoder.write_frame(&frame).map_err(encoding)?;
    // Writes the trailer and reports a failure that dropping would hide.
    encoder.into_inner()?;
    Ok(())
}

/// Immutable view of a decoded picture and the original file.
///
/// Rewriting the
/// unchanged file retains opaque metadata, original byte order and padding.
/// Mapping through a raster instead produces a fresh, canonical file.
pub struct GifFile<'a> {
    original: &'a [u8],
    image: IndexedImage,
}
impl<'a> GifFile<'a> {
    /// # Errors
    /// Reports malformed data or unsupported image features.
    pub fn parse(bytes: &'a [u8]) -> io::Result<Self> {
        Ok(Self {
            original: bytes,
            image: read(bytes)?,
        })
    }
    #[must_use]
    pub const fn image(&self) -> &IndexedImage {
        &self.image
    }
    /// # Errors
    /// Forwards destination write failures.
    pub fn write(&self, out: &mut dyn Write) -> io::Result<()> {
        out.write_all(self.original)
    }
}
