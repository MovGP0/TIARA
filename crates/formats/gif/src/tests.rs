use std::{collections::HashSet, io};

use tiara_format_ports::{Export, Import, Raster};

use super::{Gif, codec};

fn export(raster: &Raster) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    Gif.export(raster, &mut bytes)?;
    Ok(bytes)
}

/// Writes frames with the `gif` crate directly, bypassing the adapter.
fn encode(width: u16, height: u16, frames: &[gif::Frame<'_>]) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let encoder = gif::Encoder::new(&mut bytes, width, height, &[]);
    let mut encoder = encoder.map_err(io::Error::other)?;
    for frame in frames {
        encoder.write_frame(frame).map_err(io::Error::other)?;
    }
    encoder.into_inner()?;
    Ok(bytes)
}

fn pixel(left: u16) -> gif::Frame<'static> {
    let mut frame = gif::Frame::from_palette_pixels(1, 1, vec![0], vec![1, 2, 3], None);
    frame.left = left;
    frame
}

fn kind(bytes: &[u8]) -> Result<(), io::ErrorKind> {
    Gif.import(bytes).map(|_| ()).map_err(|e| e.kind())
}

#[test]
fn round_trip_composites_alpha_over_white() -> io::Result<()> {
    let raster = Raster::new(3, 1, vec![255, 0, 0, 255, 0, 128, 255, 128, 9, 9, 9, 0])?;
    let bytes = export(&raster)?;
    assert!(bytes.starts_with(b"GIF8"));

    let expected = raster
        .rgb_on_white()
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2], 255])
        .collect();
    assert_eq!(Gif.import(&bytes)?, Raster::new(3, 1, expected)?);
    Ok(())
}

#[test]
fn quantizes_more_than_256_colours() -> io::Result<()> {
    let width = 300_u16;
    let rgba = (0..width)
        .flat_map(|i| {
            let [low, high] = i.to_le_bytes();
            [low, high * 100, 7, 255]
        })
        .collect();
    let raster = Raster::new(u32::from(width), 1, rgba)?;
    let restored = Gif.import(&export(&raster)?)?;

    assert_eq!((restored.width(), restored.height()), (300, 1));
    let pixels = restored.rgba().as_chunks::<4>().0.iter();
    assert!(pixels.clone().all(|p| p[3] == 255));
    let colours: HashSet<_> = pixels.collect();
    assert!(
        colours.len() <= 256,
        "a GIF frame holds at most 256 colours"
    );
    assert_ne!(restored, raster, "300 distinct colours cannot survive");
    Ok(())
}

#[test]
fn imports_the_transparent_index_as_clear_pixels() -> io::Result<()> {
    let image = codec::IndexedImage {
        width: 2,
        height: 1,
        palette: vec![0, 0, 0, 200, 100, 50],
        transparent: Some(0),
        indices: vec![0, 1],
    };
    let mut bytes = Vec::new();
    codec::write(&mut bytes, &image)?;
    assert_eq!(Gif.import(&bytes)?.rgba(), [0, 0, 0, 0, 200, 100, 50, 255]);
    Ok(())
}

#[test]
fn refuses_animated_and_cropped_images() -> io::Result<()> {
    let animated = encode(1, 1, &[pixel(0), pixel(0)])?;
    assert_eq!(kind(&animated), Err(io::ErrorKind::Unsupported));

    let offset = encode(2, 1, &[pixel(1)])?;
    assert_eq!(kind(&offset), Err(io::ErrorKind::Unsupported));

    let smaller = encode(2, 1, &[pixel(0)])?;
    assert_eq!(kind(&smaller), Err(io::ErrorKind::Unsupported));

    let whole = encode(1, 1, &[pixel(0)])?;
    assert_eq!(Gif.import(&whole)?.rgba(), [1, 2, 3, 255]);
    Ok(())
}

#[test]
fn rejects_a_missing_trailer_or_missing_pixels() -> io::Result<()> {
    let raster = Raster::new(2, 2, vec![50; 16])?;
    let bytes = export(&raster)?;
    assert_eq!(bytes.last(), Some(&0x3B), "GIF trailer");

    assert!(Gif.import(&bytes[..bytes.len() - 1]).is_err());
    assert!(Gif.import(&bytes[..bytes.len() / 2]).is_err());
    Ok(())
}

#[test]
fn refuses_malformed_input_and_oversized_export() -> io::Result<()> {
    assert!(Gif.import(b"").is_err());
    assert!(Gif.import(b"GIF89a").is_err());
    assert!(Gif.import(b"BM not a gif at all").is_err());

    let wide = Raster::new(70_000, 1, vec![0; 280_000])?;
    let error = export(&wide).map(|_| ()).map_err(|e| e.kind());
    assert_eq!(error, Err(io::ErrorKind::Unsupported));
    Ok(())
}

#[test]
fn unchanged_file_retains_opaque_data_and_short_writes_fail() -> io::Result<()> {
    let image = Raster::new(1, 1, vec![10, 20, 30, 255])?;
    let mut bytes = export(&image)?;
    let start = if bytes[10] & 0x80 == 0 {
        13
    } else {
        13 + 3 * (2usize << (bytes[10] & 7))
    };
    bytes.splice(start..start, [0x21, 0xfe, 2, b'h', b'i', 0]);
    let parsed = super::codec::GifFile::parse(&bytes)?;
    let mut copy = Vec::new();
    parsed.write(&mut copy)?;
    assert_eq!(copy, bytes);
    assert!(Gif.export(&image, &mut io::Cursor::new([0_u8; 2])).is_err());
    Ok(())
}
