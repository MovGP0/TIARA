//! Enhanced metafile record stream and picture mapping (TIARA-8a4.36.42).
//! The adapter preserves opaque drawing commands without executing them.
//! See MS-EMF sections 2.2.9, 2.3.4 and `EMR_STRETCHDIBITS`.
#![forbid(unsafe_code)]

use std::io::{self, Write};
use tiara_circuit::schematic_file::{EmbeddedPicture, PictureContent};
use tiara_format_ports::{Export, ExportMapper, Format, Import, ImportMapper, Raster};

pub const FORMAT: Format = Format {
    id: "emf",
    name: "Enhanced metafile",
    extensions: &["emf"],
};

/// Includes the record header, any optional payload and alignment padding.
#[derive(Clone, Copy, Debug)]
pub struct Record<'a> {
    pub kind: u32,
    pub bytes: &'a [u8],
}

#[derive(Debug)]
pub struct Metafile {
    bytes: Vec<u8>,
}

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Malformed or unsupported enhanced metafile record stream.",
    )
}

fn field(bytes: &[u8], at: usize) -> io::Result<u32> {
    Ok(u32::from_le_bytes(
        bytes
            .get(at..at + 4)
            .ok_or_else(invalid)?
            .try_into()
            .map_err(|_| invalid())?,
    ))
}

fn read_record(bytes: &[u8]) -> io::Result<(Record<'_>, &[u8])> {
    let kind = field(bytes, 0)?;
    let size = usize::try_from(field(bytes, 4)?).map_err(|_| invalid())?;
    if size < 8 || !size.is_multiple_of(4) || kind == 0 {
        return Err(invalid());
    }
    let (record, rest) = bytes.split_at_checked(size).ok_or_else(invalid)?;
    Ok((
        Record {
            kind,
            bytes: record,
        },
        rest,
    ))
}

impl Metafile {
    /// Validate record boundaries and the header/EOF contract, without decoding
    /// drawing operands or dropping vendor records.
    /// # Errors
    /// Rejects inconsistent, incomplete and oversized record streams.
    pub fn parse(bytes: &[u8]) -> io::Result<Self> {
        let (header, mut rest) = read_record(bytes)?;
        if header.kind != 1
            || header.bytes.len() < 88
            || bytes.len() > 64 * 1024 * 1024
            || field(bytes, 40)? != 0x464d_4520
            || usize::try_from(field(bytes, 48)?) != Ok(bytes.len())
        {
            return Err(invalid());
        }
        let count = field(bytes, 52)?;
        if !(3..=1_000_000).contains(&count) {
            return Err(invalid());
        }
        for index in 1..count {
            let (record, tail) = read_record(rest)?;
            let last = index == count - 1;
            if record.kind == 1
                || (record.kind == 14) != last
                || (last
                    && (record.bytes.len() < 20
                        || !tail.is_empty()
                        || usize::try_from(field(record.bytes, record.bytes.len() - 4)?)
                            != Ok(record.bytes.len())))
            {
                return Err(invalid());
            }
            rest = tail;
        }
        Ok(Self {
            bytes: bytes.to_vec(),
        })
    }

    pub fn records(&self) -> impl Iterator<Item = Record<'_>> {
        let mut bytes = self.bytes.as_slice();
        std::iter::from_fn(move || {
            let (record, rest) = read_record(bytes).ok()?;
            bytes = rest;
            Some(record)
        })
    }

    /// # Errors
    /// Forwards destination write failures.
    pub fn write(&self, out: &mut dyn Write) -> io::Result<()> {
        out.write_all(&self.bytes)
    }
}

pub struct Mapper;
pub struct Emf;

impl ImportMapper<Metafile, EmbeddedPicture> for Mapper {
    type Error = io::Error;
    fn to_model(&self, file: &Metafile) -> io::Result<EmbeddedPicture> {
        EmbeddedPicture::from_enhanced_metafile(&file.bytes).map_err(io::Error::other)
    }
}
impl ExportMapper<EmbeddedPicture, Metafile> for Mapper {
    type Error = io::Error;
    fn to_record(&self, model: &EmbeddedPicture) -> io::Result<Metafile> {
        let Some(PictureContent::EnhancedMetafile { bytes, .. }) = model.content() else {
            return Err(io::Error::other(
                "The picture contains no enhanced metafile.",
            ));
        };
        Metafile::parse(bytes)
    }
}
impl Import<EmbeddedPicture> for Emf {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<EmbeddedPicture> {
        Mapper.to_model(&Metafile::parse(bytes)?)
    }
}
impl Export<EmbeddedPicture> for Emf {
    type Error = io::Error;
    fn export(&self, model: &EmbeddedPicture, out: &mut dyn Write) -> io::Result<()> {
        Mapper.to_record(model)?.write(out)
    }
}

// A single full-sheet, top-down 32-bit BI_RGB DIB, at two samples per CSS pixel.
fn bitmap_header(w: u32, h: u32) -> io::Result<Vec<u8>> {
    Raster::check_size(w, h)?;
    let size = w * h * 4;
    let length = 88 + 120 + size + 20;
    if length > 64 * 1024 * 1024 {
        return Err(invalid());
    }
    let frame =
        |pixels: u32| u32::try_from((u64::from(pixels) * 2540 + 96) / 192).unwrap_or(u32::MAX);
    // A 1920 pixel reference device spans 254 mm at 192 dpi.
    let header = [
        1,
        88,
        0,
        0,
        w - 1,
        h - 1,
        0,
        0,
        frame(w),
        frame(h),
        0x464d_4520,
        0x10000,
        length,
        3,
        1,
        0,
        0,
        0,
        1920,
        1920,
        254,
        254,
    ];
    let stretch = [
        81,
        120 + size,
        0,
        0,
        w - 1,
        h - 1,
        0,
        0,
        0,
        0,
        w,
        h,
        80,
        40,
        120,
        size,
        0,
        0x00cc_0020,
        w,
        h,
    ];
    let dib = [40, w, h.wrapping_neg(), 0x0020_0001, 0, size, 0, 0, 0, 0];
    let bytes: Vec<_> = header
        .into_iter()
        .chain(stretch)
        .chain(dib)
        .flat_map(u32::to_le_bytes)
        .collect();
    Ok(bytes)
}

const END: [u32; 5] = [14, 20, 0, 16, 20];

/// Check the exact standalone bitmap representation without allocating its pixels.
/// Arbitrary drawing records require a native metafile renderer.
#[must_use]
pub fn bitmap_size(bytes: &[u8]) -> Option<[u32; 2]> {
    let w = field(bytes, 172).ok()?;
    let h = field(bytes, 176).ok()?.wrapping_neg();
    let prefix = bitmap_header(w, h).ok()?;
    let size = usize::try_from(w * h * 4).ok()?;
    let rest = bytes.strip_prefix(prefix.as_slice())?;
    let suffix = rest.get(size..)?;
    suffix
        .iter()
        .copied()
        .eq(END.into_iter().flat_map(u32::to_le_bytes))
        .then_some([w, h])
}

/// Portable decoder for the single bitmap record emitted by this adapter.
pub struct Bitmap;
impl ImportMapper<Metafile, Raster> for Bitmap {
    type Error = io::Error;
    fn to_model(&self, file: &Metafile) -> io::Result<Raster> {
        let [w, h] = bitmap_size(&file.bytes)
            .ok_or_else(|| io::Error::other("This metafile requires Windows vector playback."))?;
        let pixels = &file.bytes[208..file.bytes.len() - 20];
        let rgba = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[b, g, r, _]| [r, g, b, 255])
            .collect();
        Raster::new(w, h, rgba)
    }
}
impl Import<Raster> for Bitmap {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<Raster> {
        self.to_model(&Metafile::parse(bytes)?)
    }
}

impl ExportMapper<Raster, Metafile> for Mapper {
    type Error = io::Error;
    fn to_record(&self, model: &Raster) -> io::Result<Metafile> {
        let mut bytes = bitmap_header(model.width(), model.height())?;
        bytes.extend(
            model
                .rgb_on_white()
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|&[r, g, b]| [b, g, r, 0]),
        );
        bytes.extend(END.into_iter().flat_map(u32::to_le_bytes));
        Ok(Metafile { bytes })
    }
}
impl Export<Raster> for Emf {
    type Error = io::Error;
    fn export(&self, model: &Raster, out: &mut dyn Write) -> io::Result<()> {
        Mapper.to_record(model)?.write(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raster_in_metafile_has_top_down_pixels_and_physical_frame() -> io::Result<()> {
        let image = Raster::new(192, 2, [255, 0, 10, 255].repeat(384))?;
        let mut file = vec![];
        Emf.export(&image, &mut file)?;
        let picture = Emf.import(&file)?;
        let Some(PictureContent::EnhancedMetafile { extent, .. }) = picture.content() else {
            return Err(invalid());
        };
        assert_eq!(extent, [2540, 26]);
        assert_eq!(Bitmap.import(&file)?, image);
        assert_eq!(bitmap_size(&file), Some([192, 2]));
        let mut modified = file.clone();
        modified[88 + 70] = 0;
        assert!(Bitmap.import(&modified).is_err());
        let parsed = Metafile::parse(&file)?;
        assert_eq!(
            parsed.records().map(|r| r.kind).collect::<Vec<_>>(),
            [1, 81, 14]
        );
        assert_eq!(&file[208..212], &[10, 0, 255, 0]);
        assert_eq!(field(&file, 176)?, (-2_i32).cast_unsigned());
        assert!(
            Emf.export(&picture, &mut io::Cursor::new([0_u8; 2]))
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn opaque_records_survive_but_corrupt_framing_is_rejected() -> io::Result<()> {
        let mut file = vec![];
        Emf.export(&Raster::new(1, 1, vec![0; 4])?, &mut file)?;
        file[88..92].copy_from_slice(&0x1234_u32.to_le_bytes());
        let mut restored = vec![];
        Emf.export(&Emf.import(&file)?, &mut restored)?;
        assert_eq!(restored, file);
        for at in [0, 4, 40, 48, 52, 92, file.len() - 20, file.len() - 4] {
            let mut bad = file.clone();
            bad[at] ^= 1;
            assert!(Emf.import(&bad).is_err(), "accepted corrupt offset {at}");
        }
        for end in 0..file.len() {
            assert!(Emf.import(&file[..end]).is_err());
        }
        Ok(())
    }
}
