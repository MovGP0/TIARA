//! Standard and placeable Windows metafiles (TIARA-8a4.36.48).
//! See MS-WMF sections 2.3.2 and 2.3.5.30. No drawing commands are executed here.
#![forbid(unsafe_code)]

use std::io;
use tiara_circuit::schematic_file::EmbeddedPicture;
use tiara_format_ports::{Format, Import, ImportMapper};

pub const FORMAT: Format = Format {
    id: "wmf",
    name: "Windows metafile",
    extensions: &["wmf"],
};

/// Aldus placeable header. Bounds are signed logical units, in LTRB order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Placeable {
    pub bounds: [i16; 4],
    pub units_per_inch: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Header {
    pub kind: u16,
    pub version: u16,
    pub words: u32,
    pub objects: u16,
    pub max_record_words: u32,
}

/// The native schematic stores the original standard header and ordered
/// records. Only the optional outer placement envelope is remapped.
#[derive(Debug)]
pub struct Metafile<'a> {
    header: Header,
    placement: Option<Placeable>,
    window: Option<[u16; 2]>,
    standard: &'a [u8],
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn word(bytes: &[u8], offset: usize) -> io::Result<u16> {
    let pair = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| invalid("Truncated WMF word."))?;
    Ok(u16::from_le_bytes([pair[0], pair[1]]))
}
fn dword(bytes: &[u8], offset: usize) -> io::Result<u32> {
    Ok(u32::from(word(bytes, offset)?) | (u32::from(word(bytes, offset + 2)?) << 16))
}
fn signed(bytes: &[u8], offset: usize) -> io::Result<i16> {
    Ok(word(bytes, offset)?.cast_signed())
}

fn window_extent(standard: &[u8], header: Header) -> io::Result<Option<[u16; 2]>> {
    let mut rest = standard
        .get(18..)
        .ok_or_else(|| invalid("Truncated WMF header."))?;
    let mut largest = 0;
    let mut window = None;
    let mut count = 0_u32;
    loop {
        let size = dword(rest, 0)?;
        let function = word(rest, 4)?;
        let bytes = size
            .checked_mul(2)
            .and_then(|n| usize::try_from(n).ok())
            .filter(|n| *n >= 6)
            .ok_or_else(|| invalid("Invalid WMF record length."))?;
        let (record, tail) = rest
            .split_at_checked(bytes)
            .ok_or_else(|| invalid("Truncated WMF record."))?;
        largest = largest.max(size);
        if function == 0 {
            if size != 3 || !tail.is_empty() || count == 0 || largest != header.max_record_words {
                return Err(invalid("Invalid WMF ending or record sizes."));
            }
            break;
        }
        if function == 0x0626 {
            return Err(invalid("WMF escape records are unsupported."));
        }
        if function == 0x020c {
            let extent = [
                signed(record, 8)?.unsigned_abs(),
                signed(record, 6)?.unsigned_abs(),
            ];
            if size != 5 || extent.contains(&0) {
                return Err(invalid("Invalid WMF window extent."));
            }
            window.get_or_insert(extent);
        }
        count += 1;
        if count > 1_000_000 {
            return Err(invalid("Too many WMF records."));
        }
        rest = tail;
    }
    Ok(window)
}

impl<'a> Metafile<'a> {
    /// # Errors
    /// Rejects inconsistent sizes, invalid placement, missing EOF and escapes.
    pub fn parse(bytes: &'a [u8]) -> io::Result<Self> {
        if bytes.len() > 64 * 1024 * 1024 {
            return Err(invalid("WMF exceeds the 64 MiB limit."));
        }
        let (placement, standard) = if dword(bytes, 0)? == 0x9ac6_cdd7 {
            let (prefix, standard) = bytes
                .split_at_checked(22)
                .ok_or_else(|| invalid("Truncated WMF placeable header."))?;
            if prefix
                .as_chunks::<2>()
                .0
                .iter()
                .fold(0, |sum, w| sum ^ u16::from_le_bytes(*w))
                != 0
            {
                return Err(invalid("Invalid WMF placeable checksum."));
            }
            let bounds = [
                signed(prefix, 6)?,
                signed(prefix, 8)?,
                signed(prefix, 10)?,
                signed(prefix, 12)?,
            ];
            let units_per_inch = word(prefix, 14)?;
            if units_per_inch == 0 || bounds[2] <= bounds[0] || bounds[3] <= bounds[1] {
                return Err(invalid("Invalid WMF placement bounds or resolution."));
            }
            (
                Some(Placeable {
                    bounds,
                    units_per_inch,
                }),
                standard,
            )
        } else {
            (None, bytes)
        };
        let header = Header {
            kind: word(standard, 0)?,
            version: word(standard, 4)?,
            words: dword(standard, 6)?,
            objects: word(standard, 10)?,
            max_record_words: dword(standard, 12)?,
        };
        if !matches!(header.kind, 1 | 2)
            || word(standard, 2)? != 9
            || !matches!(header.version, 0x100 | 0x300)
            || header
                .words
                .checked_mul(2)
                .and_then(|n| usize::try_from(n).ok())
                != Some(standard.len())
        {
            return Err(invalid("Invalid WMF header, version or file length."));
        }
        let window = window_extent(standard, header)?;
        Ok(Self {
            header,
            placement,
            window,
            standard,
        })
    }

    #[must_use]
    pub const fn header(&self) -> Header {
        self.header
    }
    #[must_use]
    pub const fn placement(&self) -> Option<Placeable> {
        self.placement
    }
    #[must_use]
    pub const fn standard_bytes(&self) -> &[u8] {
        self.standard
    }
}

pub struct Mapper;
impl ImportMapper<Metafile<'_>, EmbeddedPicture> for Mapper {
    type Error = io::Error;
    fn to_model(&self, file: &Metafile<'_>) -> io::Result<EmbeddedPicture> {
        let (dimensions, inch) = if let Some(place) = file.placement {
            let [l, t, r, b] = place.bounds;
            ([r.abs_diff(l), b.abs_diff(t)], place.units_per_inch)
        } else {
            // Device-specific files lack physical units. Use the same 100 px/in
            // reference as the native schematic's legacy picture projection.
            (
                file.window
                    .ok_or_else(|| invalid("WMF needs a placeable header or a window extent."))?,
                100,
            )
        };
        let inch = u32::from(inch);
        let convert = |n| {
            u16::try_from((u32::from(n) * 2540 + inch / 2) / inch)
                .ok()
                .filter(|n| *n > 0)
                .ok_or_else(|| invalid("WMF dimensions exceed the native placement range."))
        };
        let extent = [convert(dimensions[0])?, convert(dimensions[1])?];
        EmbeddedPicture::from_legacy_metafile(file.standard, extent).map_err(io::Error::other)
    }
}

pub struct Wmf;
impl Import<EmbeddedPicture> for Wmf {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<EmbeddedPicture> {
        Mapper.to_model(&Metafile::parse(bytes)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiara_circuit::schematic_file::PictureContent;
    fn standard() -> Vec<u8> {
        [
            1u16, 9, 0x300, 24, 0, 0, 7, 0, 0, 5, 0, 0x020c, 50, 100, 7, 0, 0x041b, 50, 100, 0, 0,
            3, 0, 0,
        ]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect()
    }
    fn placeable() -> Vec<u8> {
        let header = [
            0xcdd7u16,
            0x9ac6,
            0,
            (-10i16).cast_unsigned(),
            0,
            190,
            50,
            100,
            0,
            0,
        ];
        let check = header.iter().fold(0, |c, w| c ^ w);
        header
            .into_iter()
            .chain([check])
            .flat_map(u16::to_le_bytes)
            .chain(standard())
            .collect()
    }
    #[test]
    fn keeps_original_records_and_maps_signed_bounds_to_hundredths_of_a_millimetre()
    -> io::Result<()> {
        for (file, extent) in [(placeable(), [5080, 1270]), (standard(), [2540, 1270])] {
            let picture = Wmf.import(&file)?;
            assert_eq!(
                picture.content(),
                Some(PictureContent::LegacyMetafile {
                    bytes: &standard(),
                    extent
                })
            );
            assert!(picture.can_scale());
        }
        Ok(())
    }
    #[test]
    fn refuses_corrupt_headers_partial_records_and_escapes() {
        let file = placeable();
        for end in 0..file.len() {
            assert!(Wmf.import(&file[..end]).is_err());
        }
        for at in [0, 6, 14, 20, 22, 24, 26, 28, 34, 40, 50, 64, 68] {
            let mut bad = file.clone();
            bad[at] ^= 1;
            assert!(Wmf.import(&bad).is_err(), "accepted corrupt offset {at}");
        }
        let mut escape = standard();
        escape[32..34].copy_from_slice(&0x626u16.to_le_bytes());
        assert!(Wmf.import(&escape).is_err());
    }
}
