use std::io::{self, Write};

use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};
use tiara_format_ports::{Export, Import, Raster};

use crate::Png;
use crate::codec::{Chunk, MAX_INPUT_BYTES, PngFile, SIGNATURE};

fn sample() -> io::Result<Raster> {
    // Includes a fully transparent pixel with colour, which premultiplied
    // storage would lose, and a half-transparent one.
    Raster::new(
        3,
        2,
        vec![
            255, 0, 0, 255, 0, 255, 0, 128, 10, 20, 30, 0, //
            1, 2, 3, 4, 200, 100, 50, 255, 0, 0, 0, 255,
        ],
    )
}

fn exported(raster: &Raster) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    Png.export(raster, &mut bytes)?;
    Ok(bytes)
}

fn ihdr(width: u32, height: u32) -> io::Result<Chunk> {
    let mut data = Vec::with_capacity(13);
    data.extend_from_slice(&width.to_be_bytes());
    data.extend_from_slice(&height.to_be_bytes());
    data.extend_from_slice(&[8, 6, 0, 0, 0]);
    Chunk::new(*b"IHDR", data)
}

fn is_invalid<T>(result: io::Result<T>) -> bool {
    result.is_err_and(|error| {
        matches!(
            error.kind(),
            io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof
        )
    })
}

#[test]
fn export_writes_rgba8_header_and_round_trips_straight_alpha() -> io::Result<()> {
    let raster = sample()?;
    let bytes = exported(&raster)?;
    assert!(bytes.starts_with(&SIGNATURE));
    let file = PngFile::parse(&bytes)?;
    let header = file.header()?;
    assert_eq!((header.width, header.height), (3, 2));
    assert_eq!((header.bit_depth, header.color_type), (8, 6));
    assert_eq!(
        file.chunks.last().map(Chunk::kind),
        Some(*b"IEND"),
        "the stream must end with IEND"
    );
    assert_eq!(Png.import(&bytes)?, raster);
    Ok(())
}

#[test]
fn unchanged_file_reserializes_byte_for_byte_with_opaque_chunks() -> io::Result<()> {
    let mut file = PngFile::parse(&exported(&sample()?)?)?;
    file.chunks
        .insert(1, Chunk::new(*b"tEXt", b"Comment\0kept".to_vec())?);
    file.chunks
        .insert(2, Chunk::new(*b"prVt", vec![0, 1, 2, 255])?);
    file.trailer = b"after IEND".to_vec();
    let bytes = file.to_bytes()?;

    let reread = PngFile::parse(&bytes)?;
    assert_eq!(reread, file);
    assert_eq!(reread.to_bytes()?, bytes);
    assert_eq!(Png.import(&bytes)?, sample()?);
    Ok(())
}

#[test]
fn grey_alpha_expands_to_straight_rgba() -> io::Result<()> {
    let mut bytes = Vec::new();
    PngEncoder::new(&mut bytes)
        .write_image(&[40, 0, 220, 77], 2, 1, ExtendedColorType::La8)
        .map_err(io::Error::other)?;
    let raster = Png.import(&bytes)?;
    assert_eq!(raster.rgba(), [40, 40, 40, 0, 220, 220, 220, 77]);
    Ok(())
}

#[test]
fn malformed_files_are_rejected() -> io::Result<()> {
    let bytes = exported(&sample()?)?;
    assert!(is_invalid(Png.import(&[])));
    assert!(is_invalid(Png.import(b"not a png")));

    let truncated = bytes.get(..bytes.len() - 5).unwrap_or_default();
    assert!(is_invalid(Png.import(truncated)));

    // A changed byte inside the IHDR data breaks its CRC.
    let mut corrupt = bytes.clone();
    if let Some(byte) = corrupt.get_mut(SIGNATURE.len() + 8 + 12) {
        *byte ^= 1;
    }
    assert!(is_invalid(Png.import(&corrupt)));

    let mut file = PngFile::parse(&bytes)?;
    file.chunks.swap(0, 1);
    assert!(is_invalid(Png.import(&file.to_bytes()?)));

    let mut file = PngFile::parse(&bytes)?;
    file.chunks.retain(|chunk| chunk.kind() != *b"IDAT");
    assert!(is_invalid(Png.import(&file.to_bytes()?)));

    // Valid chunk structure around image data that does not inflate.
    let file = PngFile {
        chunks: vec![
            ihdr(2, 2)?,
            Chunk::new(*b"IDAT", vec![1, 2, 3, 4])?,
            Chunk::new(*b"IEND", Vec::new())?,
        ],
        trailer: Vec::new(),
    };
    assert!(Png.import(&file.to_bytes()?).is_err());

    assert!(is_invalid(PngFile::parse(&vec![0; MAX_INPUT_BYTES + 1])));
    Ok(())
}

#[test]
fn oversized_dimensions_are_refused_from_the_header() -> io::Result<()> {
    let side = 4097;
    assert!(u64::from(side) * u64::from(side) > u64::from(Raster::MAX_PIXELS));
    for (width, height) in [(side, side), (0, 1), (u32::MAX, 2)] {
        let file = PngFile {
            chunks: vec![
                ihdr(width, height)?,
                Chunk::new(*b"IDAT", vec![0x78, 0x9C])?,
                Chunk::new(*b"IEND", Vec::new())?,
            ],
            trailer: Vec::new(),
        };
        let error = Png.import(&file.to_bytes()?).err();
        assert_eq!(
            error.as_ref().map(ToString::to_string),
            Raster::check_size(width, height)
                .err()
                .as_ref()
                .map(ToString::to_string)
        );
    }
    Ok(())
}

#[test]
fn animated_png_is_refused() -> io::Result<()> {
    let mut file = PngFile::parse(&exported(&sample()?)?)?;
    file.chunks
        .insert(1, Chunk::new(*b"acTL", vec![0, 0, 0, 1, 0, 0, 0, 0])?);
    assert!(file.is_animated());
    let error = Png.import(&file.to_bytes()?).err();
    assert_eq!(
        error.as_ref().map(io::Error::kind),
        Some(io::ErrorKind::Unsupported)
    );
    Ok(())
}

#[test]
fn chunk_types_must_be_letters() {
    assert!(Chunk::new(*b"ID1T", Vec::new()).is_err());
}

struct FailingWriter;

impl Write for FailingWriter {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("disk full"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn writer_failure_is_reported() -> io::Result<()> {
    let error = Png.export(&sample()?, &mut FailingWriter).err();
    assert_eq!(
        error.as_ref().map(ToString::to_string),
        Some("disk full".to_owned())
    );
    Ok(())
}
