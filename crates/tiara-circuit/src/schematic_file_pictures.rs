//! Embedded picture records from the TSC schematic stream.
//!
//! `FUN_010b77c0` reads the placement, style and optional metadata.
//! `FUN_010b6e50` reads the placeable metafile header and `FUN_010b7070`
//! reads the alternate length-prefixed raster stream.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{Error, NativeRecord, read_i16, read_obss_string, read_u16, read_u32};
use crate::schematic_document::Picture;

pub(super) const TAG: u16 = 0x0107;
const CURRENT_REVISION: u16 = 0x17;
const PLACEABLE_MAGIC: u32 = 0x9ac6_cdd7;
const ENHANCED_SIGNATURE: u32 = 0x464d_4520;

/// Stored picture media. Metafile extents are the native values, before
/// applying the independent X and Y scales of the schematic object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureContent<'a> {
    EnhancedMetafile { bytes: &'a [u8], extent: [i32; 2] },
    LegacyMetafile { bytes: &'a [u8], extent: [i32; 2] },
    Gif(&'a [u8]),
}

/// Picture frame and fill stored as native `TColor` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PictureAppearance {
    pub border: Option<u32>,
    pub border_width: u8,
    pub background: Option<u32>,
}

/// Editable native picture attributes. The media and other metadata are separate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PictureProperties {
    pub scale: [f64; 2],
    pub appearance: PictureAppearance,
    pub action_link: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Media {
    Enhanced([i32; 2]),
    Legacy([i32; 2]),
    Gif,
    Opaque,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Layout {
    start: usize,
    media: Media,
}

/// The immutable bytes of an embedded picture after its four-byte anchor.
///
/// Sharing the bytes keeps undo snapshots cheap. Unknown media can be
/// retained and saved even when it cannot be projected as supported content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "StoredPicture")]
pub struct EmbeddedPicture {
    revision: u16,
    data: Arc<[u8]>,
    #[serde(skip)]
    layout: Layout,
}

#[derive(Deserialize)]
struct StoredPicture {
    revision: u16,
    data: Arc<[u8]>,
}

impl TryFrom<StoredPicture> for EmbeddedPicture {
    type Error = Error;

    fn try_from(record: StoredPicture) -> Result<Self, Self::Error> {
        Self::from_native(record.revision, record.data)
    }
}

impl EmbeddedPicture {
    fn from_native(revision: u16, data: Arc<[u8]>) -> Result<Self, Error> {
        let layout = layout(revision, &data).ok_or_else(|| {
            Error::Corrupt(format!(
                "Malformed TSC picture record revision 0x{revision:02X}."
            ))
        })?;
        Ok(Self {
            revision,
            data,
            layout,
        })
    }

    /// Wraps standard WMF records in a revision 0x12 native picture. The
    /// legacy envelope uses signed bounds in hundredths of a millimetre.
    ///
    /// # Errors
    /// Rejects empty frames or an inconsistent standard header.
    pub fn from_legacy_metafile(bytes: &[u8], extent: [u16; 2]) -> Result<Self, Error> {
        if extent.contains(&0) {
            return Err(Error::Corrupt("Empty WMF placement.".into()));
        }
        let mut data = new_picture_prefix(false);
        data.truncate(25);
        data.extend([1, 0]); // Empty action link, before the later caption fields.
        let start = data.len();
        data.extend(PLACEABLE_MAGIC.to_le_bytes());
        data.extend(0_u16.to_le_bytes());
        // Keep small frames at the origin. Shift large frames so both endpoints
        // fit in signed WORDs without reducing the original width or height.
        let origin = extent.map(|span| {
            if span > i16::MAX.cast_unsigned() {
                i16::MIN
            } else {
                0
            }
        });
        for value in origin {
            data.extend(value.to_le_bytes());
        }
        for (base, span) in origin.into_iter().zip(extent) {
            data.extend(base.wrapping_add_unsigned(span).to_le_bytes());
        }
        data.extend(2540_u16.to_le_bytes());
        data.extend(0_u32.to_le_bytes());
        data.extend(checksum(&data[start..]).to_le_bytes());
        data.extend(bytes);
        Self::from_native(0x12, data.into())
    }

    /// Builds the native placeable wrapper for an enhanced metafile.
    ///
    /// # Errors
    /// Rejects inconsistent headers and empty or unrepresentable frames.
    pub fn from_enhanced_metafile(bytes: &[u8]) -> Result<Self, Error> {
        Self::from_placeable_enhanced(bytes, false)
    }

    /// Wraps a bitmap recorded in an enhanced metafile and sets native bitmap mode.
    ///
    /// # Errors
    /// Rejects inconsistent headers and empty or unrepresentable frames.
    pub fn from_bitmap_metafile(bytes: &[u8]) -> Result<Self, Error> {
        Self::from_placeable_enhanced(bytes, true)
    }

    fn from_placeable_enhanced(bytes: &[u8], bitmap: bool) -> Result<Self, Error> {
        let extent = enhanced_extent(bytes).ok_or_else(|| {
            Error::Corrupt("The enhanced metafile header has an invalid size or frame.".to_owned())
        })?;
        let mut data = new_picture_prefix(false);
        if bitmap {
            // FUN_010b7e90 makes the frame width negative in bitmap mode.
            // The media discriminator remains zero for an EMF payload.
            data[20] = (-1_i8).to_le_bytes()[0];
        }
        let start = data.len();
        data.extend(PLACEABLE_MAGIC.to_le_bytes());
        data.extend([0; 8]); // Left and top of the placeable frame.
        data.extend(extent[0].to_le_bytes());
        data.extend(extent[1].to_le_bytes());
        data.extend(8_u16.to_le_bytes()); // MM_ANISOTROPIC
        data.extend(checksum(&data[start..]).to_le_bytes());
        data.extend(bytes);
        Self::from_native(CURRENT_REVISION, data.into())
    }

    /// Builds the native length-prefixed raster form of a GIF.
    ///
    /// # Errors
    /// Rejects a missing GIF header, zero dimensions or an unrepresentable size.
    pub fn from_gif(bytes: &[u8]) -> Result<Self, Error> {
        if !is_gif(bytes) {
            return Err(Error::Corrupt(
                "The picture has an invalid GIF header.".to_owned(),
            ));
        }
        let size = u32::try_from(bytes.len()).map_err(|_| Error::NativeWriteUnsupported)?;
        let mut data = new_picture_prefix(true);
        data.extend(size.to_le_bytes());
        data.extend(bytes);
        Self::from_native(CURRENT_REVISION, data.into())
    }

    /// The version of the native picture envelope.
    #[must_use]
    pub const fn revision(&self) -> u16 {
        self.revision
    }

    /// Supported stored media without the surrounding schematic fields.
    #[must_use]
    pub fn content(&self) -> Option<PictureContent<'_>> {
        let layout = self.layout;
        let bytes = self.data.get(layout.start..)?;
        Some(match layout.media {
            Media::Enhanced(extent) => PictureContent::EnhancedMetafile { bytes, extent },
            Media::Legacy(extent) => PictureContent::LegacyMetafile { bytes, extent },
            Media::Gif => PictureContent::Gif(bytes),
            Media::Opaque => return None,
        })
    }

    /// Schematic scaling for a stored metafile. The raster loading path
    /// reconstructs a metafile with unit scaling irrespective of these fields.
    #[must_use]
    pub fn scale(&self) -> Option<[f64; 2]> {
        match self.layout.media {
            Media::Gif => return Some([1.0, 1.0]),
            Media::Opaque => return None,
            _ => {}
        }
        Some([
            f64::from_le_bytes(self.data.get(..8)?.try_into().ok()?),
            f64::from_le_bytes(self.data.get(8..16)?.try_into().ok()?),
        ])
    }

    /// The signed frame width also records a mode flag. Painting uses its
    /// magnitude. The reference draw method treats 0x03000000 as no paint.
    #[must_use]
    pub fn appearance(&self) -> Option<PictureAppearance> {
        if self.revision > CURRENT_REVISION {
            return None;
        }
        let paint = |value| (value != 0x0300_0000).then_some(value);
        if self.revision <= 0x10 {
            return Some(PictureAppearance {
                border: Some(0),
                border_width: 1,
                background: Some(0x00ff_ffff),
            });
        }
        Some(PictureAppearance {
            border: paint(read_u32(&self.data, 16)?),
            border_width: i8::from_le_bytes([*self.data.get(20)?]).unsigned_abs(),
            background: paint(read_u32(&self.data, 21)?),
        })
    }

    /// Bitmap mode fixes the original dimensions in Picture Properties.
    #[must_use]
    pub fn can_scale(&self) -> bool {
        self.scale().is_some() && !matches!(self.layout.media, Media::Gif) && !self.bitmap_mode()
    }

    fn bitmap_mode(&self) -> bool {
        self.revision > 0x10 && self.data.get(20).is_some_and(|width| *width >= 128)
    }

    /// Reads the fields edited by the native Picture Properties dialog.
    #[must_use]
    pub fn properties(&self) -> Option<PictureProperties> {
        let action_link = match self.action_link_offset() {
            Some(mut at) => read_obss_string(&self.data, &mut at).ok()?,
            None => String::new(),
        };
        Some(PictureProperties {
            scale: self.scale()?,
            appearance: self.appearance()?,
            action_link,
        })
    }

    fn action_link_offset(&self) -> Option<usize> {
        match self.revision {
            0x12..=0x14 => Some(25),
            0x15..=CURRENT_REVISION => after_string(&self.data, 26),
            _ => None,
        }
    }

    /// Applies picture properties without decoding or rewriting the media.
    ///
    /// # Errors
    /// Rejects unsupported picture revisions, invalid dimensions, or values
    /// that cannot be represented in the native picture fields.
    pub fn with_properties(&self, properties: &PictureProperties) -> Result<Self, Error> {
        let invalid = |message: &str| Error::Corrupt(message.to_owned());
        let previous = self.properties().ok_or(Error::NativeWriteUnsupported)?;
        if *properties == previous {
            return Ok(self.clone());
        }
        let changed_scale = properties.scale.map(f64::to_bits) != previous.scale.map(f64::to_bits);
        if changed_scale
            && (!self.can_scale()
                || properties
                    .scale
                    .iter()
                    .any(|value| !value.is_finite() || *value <= 0.0))
        {
            return Err(invalid(
                "The picture requires positive scaling and must support resizing.",
            ));
        }
        let style = properties.appearance;
        let width = i16::from(style.border_width);
        let width = if self.bitmap_mode() {
            if width == 0 {
                return Err(invalid("The bitmap border thickness must be at least one."));
            }
            -width
        } else {
            width
        };
        let width = i8::try_from(width)
            .map_err(|_| invalid("The picture border thickness is out of range."))?;
        let mut data = self.data.to_vec();
        let revision = self.revision.max(0x12);
        if self.revision <= 0x10 {
            data.splice(16..16, [0; 9]);
        }
        if self.revision < 0x12 {
            data.insert(25, 0);
        }
        if changed_scale {
            for (bytes, scale) in data[..16]
                .as_chunks_mut::<8>()
                .0
                .iter_mut()
                .zip(properties.scale)
            {
                bytes.copy_from_slice(&scale.to_le_bytes());
            }
        }
        data[16..20].copy_from_slice(&style.border.unwrap_or(0x0300_0000).to_le_bytes());
        data[20] = width.to_le_bytes()[0];
        data[21..25].copy_from_slice(&style.background.unwrap_or(0x0300_0000).to_le_bytes());
        if properties.action_link != previous.action_link {
            let at = self.action_link_offset().unwrap_or(25);
            let end = after_string(&data, at).ok_or(Error::NativeWriteUnsupported)?;
            data.splice(at..end, encode_action_link(&properties.action_link)?);
        }
        Self::from_native(revision, data.into())
    }
}

fn encode_action_link(value: &str) -> Result<Vec<u8>, Error> {
    let invalid = || {
        Error::Corrupt(
            "Use a URL up to 254 characters with Latin-1 characters or percent escapes.".into(),
        )
    };
    let mut stored = vec![0];
    for character in value.chars() {
        if character.is_control() {
            return Err(invalid());
        }
        stored.push(u8::try_from(u32::from(character)).map_err(|_| invalid())?);
    }
    stored[0] = u8::try_from(stored.len()).map_err(|_| invalid())?;
    stored.push(0);
    Ok(stored)
}

fn new_picture_prefix(raster: bool) -> Vec<u8> {
    let mut data = Vec::new();
    data.extend(1_f64.to_le_bytes());
    data.extend(1_f64.to_le_bytes());
    data.extend(0_u32.to_le_bytes()); // No border.
    data.push(1); // The default picture style from FUN_010b7590.
    data.extend(0x00ff_ffff_u32.to_le_bytes());
    data.extend([0, 1, 0, 1, 0]); // No link, empty link name and caption.
    data.push(u8::from(raster));
    data.extend(0_u32.to_le_bytes()); // Empty UTF-16 metadata added in 0x17.
    data
}

// None means a malformed envelope. Opaque preserves an unrecognized
// revision or raster encoding without interpreting its media bytes.
fn layout(revision: u16, data: &[u8]) -> Option<Layout> {
    if revision > CURRENT_REVISION {
        return Some(Layout {
            start: 0,
            media: Media::Opaque,
        });
    }
    let mut at = 16;
    if revision > 0x10 {
        at += 9;
        if revision > 0x14 {
            at = after_string(data, at + 1)?;
        }
        if revision >= 0x12 {
            at = after_string(data, at)?;
        }
    }
    let mut raster = false;
    if revision >= 0x16 {
        raster = *data.get(at)? != 0;
        at += 1;
    }
    if revision >= 0x17 {
        let code_units = usize::try_from(read_u32(data, at)?).ok()?;
        at = (at + 4).checked_add(code_units.checked_mul(2)?)?;
        data.get(..at)?;
    }
    if raster {
        let size = usize::try_from(read_u32(data, at)?).ok()?;
        let start = at + 4;
        let bytes = data.get(start..)?;
        return (size == bytes.len()).then_some(Layout {
            start,
            media: if is_gif(bytes) {
                Media::Gif
            } else {
                Media::Opaque
            },
        });
    }
    metafile_layout(revision, data, at)
}

fn metafile_layout(revision: u16, data: &[u8], at: usize) -> Option<Layout> {
    let legacy = revision < 0x13;
    let header = data.get(at..at + if legacy { 22 } else { 24 })?;
    if read_u32(header, 0)? != PLACEABLE_MAGIC
        || checksum(header.get(..header.len() - 2)?) != read_u16(header, header.len() - 2)?
    {
        return None;
    }
    let start = at + header.len();
    let bytes = data.get(start..)?;
    let media = if legacy {
        let extent = [
            i32::from(read_i16(header, 10)?) - i32::from(read_i16(header, 6)?),
            i32::from(read_i16(header, 12)?) - i32::from(read_i16(header, 8)?),
        ];
        let size = usize::try_from(read_u32(bytes, 6)?).ok()?.checked_mul(2)?;
        if read_u16(bytes, 2)? != 9 || size != bytes.len() {
            return None;
        }
        Media::Legacy(extent)
    } else {
        enhanced_frame(bytes)?;
        Media::Enhanced([
            read_i32(header, 12)?.checked_sub(read_i32(header, 4)?)?,
            read_i32(header, 16)?.checked_sub(read_i32(header, 8)?)?,
        ])
    };
    Some(Layout { start, media })
}

fn after_string(data: &[u8], at: usize) -> Option<usize> {
    let next = at + 1 + usize::from(*data.get(at)?);
    (next <= data.len()).then_some(next)
}

fn checksum(header: &[u8]) -> u16 {
    header
        .as_chunks::<2>()
        .0
        .iter()
        .fold(0, |sum, word| sum ^ u16::from_le_bytes([word[0], word[1]]))
}

fn enhanced_frame(bytes: &[u8]) -> Option<[i32; 4]> {
    let header = usize::try_from(read_u32(bytes, 4)?).ok()?;
    let declared_size = usize::try_from(read_u32(bytes, 48)?).ok()?;
    if read_u32(bytes, 0)? != 1
        || read_u32(bytes, 40)? != ENHANCED_SIGNATURE
        || !(88..=bytes.len()).contains(&header)
        || declared_size != bytes.len()
    {
        return None;
    }
    Some([
        read_i32(bytes, 24)?,
        read_i32(bytes, 28)?,
        read_i32(bytes, 32)?,
        read_i32(bytes, 36)?,
    ])
}

fn enhanced_extent(bytes: &[u8]) -> Option<[i32; 2]> {
    let [left, top, right, bottom] = enhanced_frame(bytes)?;
    let extent = [right.checked_sub(left)?, bottom.checked_sub(top)?];
    extent
        .into_iter()
        .all(|length| length > 0)
        .then_some(extent)
}

fn is_gif(bytes: &[u8]) -> bool {
    matches!(bytes.get(..6), Some(b"GIF87a" | b"GIF89a"))
        && read_u16(bytes, 6).is_some_and(|width| width != 0)
        && read_u16(bytes, 8).is_some_and(|height| height != 0)
}

fn read_i32(data: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

pub(super) fn decode(record: &NativeRecord) -> Result<([i16; 2], EmbeddedPicture), Error> {
    let position = |at| {
        read_i16(&record.data, at)
            .ok_or_else(|| Error::Corrupt("A TSC picture has no anchor.".to_owned()))
    };
    Ok((
        [position(0)?, position(2)?],
        EmbeddedPicture::from_native(record.version, Arc::from(&record.data[4..]))?,
    ))
}

pub(super) fn encode(picture: &Picture) -> NativeRecord {
    let [x, y] = picture.native_anchor();
    let image = picture.image();
    let mut data = Vec::with_capacity(image.data.len() + 4);
    data.extend(x.to_le_bytes());
    data.extend(y.to_le_bytes());
    data.extend_from_slice(&image.data);
    NativeRecord {
        tag: TAG,
        version: image.revision,
        data,
    }
}
