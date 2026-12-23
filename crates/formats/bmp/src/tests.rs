use std::io;

use tiara_format_ports::{Export, Import, Raster};

use super::Bmp;

fn export(raster: &Raster) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    Bmp.export(raster, &mut bytes)?;
    Ok(bytes)
}

const fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

const fn i32_at(bytes: &[u8], at: usize) -> i32 {
    i32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

const fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

/// Every stored row is three bytes per pixel rounded up to a multiple of four.
const fn stride(width: usize) -> usize {
    (width * 3).div_ceil(4) * 4
}

/// Opaque copy of the composite the exporter must have written.
fn opaque_on_white(raster: &Raster) -> io::Result<Raster> {
    let rgba = raster
        .rgb_on_white()
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2], 255])
        .collect();
    Raster::new(raster.width(), raster.height(), rgba)
}

fn sample() -> io::Result<Raster> {
    let top = [255, 0, 0, 255, 0, 128, 255, 128];
    let bottom = [10, 20, 30, 255, 0, 0, 0, 0];
    Raster::new(2, 2, [top, bottom].concat())
}

#[test]
fn exports_24_bit_bottom_up_rows_over_white() -> io::Result<()> {
    let raster = sample()?;
    let bytes = export(&raster)?;
    let rgb = raster.rgb_on_white();
    let padded = stride(2);

    assert_eq!(&bytes[..2], b"BM");
    assert_eq!(u32_at(&bytes, 2) as usize, bytes.len());
    assert_eq!(bytes.len(), 54 + 2 * padded);
    assert_eq!(u32_at(&bytes, 10), 54);
    assert_eq!(u32_at(&bytes, 14), 40);
    assert_eq!(i32_at(&bytes, 18), 2);
    assert_eq!(i32_at(&bytes, 22), 2, "positive height means bottom-up");
    assert_eq!(u16_at(&bytes, 26), 1);
    assert_eq!(u16_at(&bytes, 28), 24);
    assert_eq!(u32_at(&bytes, 30), 0, "BI_RGB");
    assert_eq!(u32_at(&bytes, 34) as usize, 2 * padded);

    // The first stored row is the bottom picture row, in blue-green-red order.
    let mut expected = Vec::new();
    for row in [&rgb[6..12], &rgb[0..6]] {
        expected.extend(
            row.as_chunks::<3>()
                .0
                .iter()
                .flat_map(|p| [p[2], p[1], p[0]]),
        );
        expected.resize(expected.len() + padded - 6, 0);
    }
    assert_eq!(&bytes[54..], expected);
    Ok(())
}

#[test]
fn pads_every_row_to_four_bytes_with_zeros() -> io::Result<()> {
    for width in 1..=5_u32 {
        let pixels = usize::try_from(width * 3).map_err(io::Error::other)?;
        let raster = Raster::new(width, 3, vec![255; pixels * 4])?;
        let bytes = export(&raster)?;
        let padded = stride(width as usize);
        let row = width as usize * 3;
        assert_eq!(bytes.len(), 54 + 3 * padded, "width {width}");
        for line in bytes[54..].chunks_exact(padded) {
            assert!(line[..row].iter().all(|&b| b == 255));
            assert!(line[row..].iter().all(|&b| b == 0), "width {width}");
        }
    }
    Ok(())
}

#[test]
fn round_trip_keeps_colours_and_drops_alpha() -> io::Result<()> {
    let raster = sample()?;
    let restored = Bmp.import(&export(&raster)?)?;
    assert_eq!(restored, opaque_on_white(&raster)?);
    assert_ne!(restored, raster, "alpha cannot survive a 24-bit bitmap");
    Ok(())
}

#[test]
fn reads_top_down_rows_and_rejects_a_short_final_row() -> io::Result<()> {
    let raster = Raster::new(1, 2, vec![1, 2, 3, 255, 4, 5, 6, 255])?;
    let bottom_up = export(&raster)?;
    let padded = stride(1);

    let mut top_down = bottom_up[..54].to_vec();
    top_down[22..26].copy_from_slice(&(-2_i32).to_le_bytes());
    top_down.extend_from_slice(&bottom_up[54 + padded..]);
    top_down.extend_from_slice(&bottom_up[54..54 + padded]);
    assert_eq!(Bmp.import(&top_down)?, raster);

    let short = &bottom_up[..bottom_up.len() - (padded - 3)];
    assert!(Bmp.import(short).is_err());
    Ok(())
}

#[test]
fn refuses_malformed_and_unsupported_bitmaps() -> io::Result<()> {
    let valid = export(&sample()?)?;
    let kind = |bytes: &[u8]| Bmp.import(bytes).map(|_| ()).map_err(|e| e.kind());

    assert_eq!(kind(b""), Err(io::ErrorKind::InvalidData));
    assert_eq!(kind(b"GIF89a"), Err(io::ErrorKind::InvalidData));
    assert_eq!(kind(&valid[..30]), Err(io::ErrorKind::InvalidData));
    assert_eq!(
        kind(&valid[..valid.len() - 4]),
        Err(io::ErrorKind::InvalidData)
    );

    let patched = |at: usize, value: &[u8]| {
        let mut bytes = valid.clone();
        bytes[at..at + value.len()].copy_from_slice(value);
        bytes
    };
    assert!(Bmp.import(&patched(10, &0_u32.to_le_bytes())).is_err());
    assert!(Bmp.import(&patched(14, &u32::MAX.to_le_bytes())).is_err());
    assert!(Bmp.import(&patched(18, &i32::MAX.to_le_bytes())).is_err());
    let os2 = patched(14, &12_u32.to_le_bytes());
    let palette = patched(28, &8_u16.to_le_bytes());
    let rle = patched(30, &1_u32.to_le_bytes());
    let planes = patched(26, &2_u16.to_le_bytes());
    let empty = patched(18, &0_i32.to_le_bytes());
    let negative = patched(18, &(-2_i32).to_le_bytes());
    assert_eq!(kind(&os2), Err(io::ErrorKind::Unsupported));
    assert_eq!(kind(&palette), Err(io::ErrorKind::Unsupported));
    assert_eq!(kind(&rle), Err(io::ErrorKind::Unsupported));
    assert_eq!(kind(&planes), Err(io::ErrorKind::InvalidData));
    assert!(kind(&empty).is_err());
    assert_eq!(kind(&negative), Err(io::ErrorKind::InvalidData));
    Ok(())
}

#[test]
fn unchanged_file_retains_opaque_data_and_short_writes_fail() -> io::Result<()> {
    let image = Raster::new(1, 1, vec![10, 20, 30, 255])?;
    let mut bytes = export(&image)?;
    bytes[38..42].copy_from_slice(&3780_i32.to_le_bytes());
    let parsed = super::codec::BitmapFile::parse(&bytes)?;
    let mut copy = Vec::new();
    parsed.write(&mut copy)?;
    assert_eq!(copy, bytes);
    assert!(Bmp.export(&image, &mut io::Cursor::new([0_u8; 2])).is_err());
    Ok(())
}
