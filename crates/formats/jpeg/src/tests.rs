use std::io::{self, Write};

use tiara_format_ports::{Export, Import, Raster};

use crate::Jpeg;
use crate::codec::{
    Body, DQT, EOI, JpegFile, MAX_INPUT_BYTES, SOI, SOS, Segment, is_start_of_frame,
};
use crate::mapping::QUALITY;

/// A uniform 16 x 16 picture, two whole chroma-subsampled blocks wide, so
/// lossy coding leaves the colour within a few levels.
fn uniform(pixel: [u8; 4]) -> io::Result<Raster> {
    Raster::new(16, 16, pixel.repeat(16 * 16))
}

fn exported(raster: &Raster) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    Jpeg.export(raster, &mut bytes)?;
    Ok(bytes)
}

fn assert_near(raster: &Raster, expected: [u8; 4]) {
    for pixel in raster.rgba().as_chunks::<4>().0 {
        for (actual, wanted) in pixel.iter().zip(expected) {
            assert!(
                actual.abs_diff(wanted) <= 3,
                "{pixel:?} is not near {expected:?}"
            );
        }
    }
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
fn export_writes_marker_structure_and_round_trips() -> io::Result<()> {
    let colour = [10, 200, 30, 255];
    let bytes = exported(&uniform(colour)?)?;
    let file = JpegFile::parse(&bytes)?;
    assert_eq!(file.segments.first().map(|s| s.marker), Some(SOI));
    assert_eq!(file.segments.last().map(|s| s.marker), Some(EOI));
    assert!(file.segments.iter().any(|s| s.marker == SOS));
    let frame = file.frame()?;
    assert!(is_start_of_frame(frame.marker));
    assert_eq!((frame.width, frame.height), (16, 16));
    assert_eq!((frame.precision, frame.components), (8, 3));

    let raster = Jpeg.import(&bytes)?;
    assert_eq!((raster.width(), raster.height()), (16, 16));
    assert_near(&raster, colour);
    Ok(())
}

#[test]
fn export_uses_quality_95_tables() -> io::Result<()> {
    let file = JpegFile::parse(&exported(&uniform([0, 0, 0, 255])?)?)?;
    let table = file
        .segments
        .iter()
        .find_map(|segment| match &segment.body {
            Body::Payload(payload) if segment.marker == DQT => Some(payload),
            _ => None,
        });
    // IJG scaling: quality q >= 50 scales the standard tables by 200 - 2q
    // percent, rounded. Both standard tables start with 16 and 17.
    let scale = 200 - 2 * u32::from(QUALITY);
    let first = |base: u32| (base * scale + 50) / 100;
    assert_eq!(first(16), first(17));
    let expected = u8::try_from(first(16)).map_err(io::Error::other)?;
    assert_eq!(
        table.and_then(|payload| payload.get(..2)),
        Some([0, expected].as_slice()),
        "8-bit table 0 must start with the scaled DC step"
    );
    Ok(())
}

#[test]
fn transparency_is_composited_over_white() -> io::Result<()> {
    let clear = Jpeg.import(&exported(&uniform([255, 0, 0, 0])?)?)?;
    assert_near(&clear, [255, 255, 255, 255]);

    let half = Jpeg.import(&exported(&uniform([0, 0, 0, 128])?)?)?;
    let grey = 255 - u8::try_from((255 * 128 + 127) / 255).map_err(io::Error::other)?;
    assert_near(&half, [grey, grey, grey, 255]);
    Ok(())
}

#[test]
fn unchanged_file_reserializes_byte_for_byte_with_opaque_segments() -> io::Result<()> {
    let mut file = JpegFile::parse(&exported(&uniform([90, 60, 30, 255])?)?)?;
    file.segments.insert(
        1,
        Segment {
            fill: 2,
            marker: 0xFE,
            body: Body::Payload(b"kept comment".to_vec()),
        },
    );
    file.segments.insert(
        2,
        Segment {
            fill: 0,
            marker: 0xE5,
            body: Body::Payload(vec![0, 0xFF, 1]),
        },
    );
    file.trailer = b"after EOI".to_vec();
    let bytes = file.to_bytes()?;

    let reread = JpegFile::parse(&bytes)?;
    assert_eq!(reread, file);
    assert_eq!(reread.to_bytes()?, bytes);
    assert_eq!(
        bytes.get(2..7),
        Some([0xFF, 0xFF, 0xFF, 0xFE, 0].as_slice())
    );

    // Fill bytes are a codec concern; decode the opaque segments without them.
    if let Some(comment) = file.segments.get_mut(1) {
        comment.fill = 0;
    }
    assert_near(&Jpeg.import(&file.to_bytes()?)?, [90, 60, 30, 255]);
    Ok(())
}

#[test]
fn malformed_and_truncated_files_are_rejected() -> io::Result<()> {
    let bytes = exported(&uniform([1, 2, 3, 255])?)?;
    assert!(is_invalid(Jpeg.import(&[])));
    assert!(is_invalid(Jpeg.import(b"not a jpeg")));

    for cut in [2, 5, 40, bytes.len() / 2, bytes.len() - 2, bytes.len() - 1] {
        let truncated = bytes.get(..cut).unwrap_or_default();
        assert!(is_invalid(Jpeg.import(truncated)), "cut at {cut}");
    }

    // A segment length below two cannot cover its own length field.
    let mut short = vec![0xFF, SOI, 0xFF, 0xFE, 0, 1];
    short.extend_from_slice(bytes.get(2..).unwrap_or_default());
    assert!(is_invalid(Jpeg.import(&short)));

    let mut file = JpegFile::parse(&bytes)?;
    file.segments
        .retain(|segment| !is_start_of_frame(segment.marker));
    assert!(is_invalid(Jpeg.import(&file.to_bytes()?)));

    let mut stray = JpegFile::parse(&bytes)?;
    stray.segments.insert(
        1,
        Segment {
            fill: 0,
            marker: 0xD3,
            body: Body::Empty,
        },
    );
    assert!(is_invalid(Jpeg.import(&stray.to_bytes()?)));

    assert!(is_invalid(JpegFile::parse(&vec![0; MAX_INPUT_BYTES + 1])));
    Ok(())
}

#[test]
fn oversized_dimensions_are_refused_from_the_frame_header() -> io::Result<()> {
    let side: u16 = 4097;
    assert!(u32::from(side) * u32::from(side) > Raster::MAX_PIXELS);
    for (width, height) in [(side, side), (16, 0)] {
        let mut file = JpegFile::parse(&exported(&uniform([0, 0, 0, 255])?)?)?;
        for segment in &mut file.segments {
            if is_start_of_frame(segment.marker)
                && let Body::Payload(payload) = &mut segment.body
                && let Some(field) = payload.get_mut(1..5)
            {
                let [h0, h1] = height.to_be_bytes();
                let [w0, w1] = width.to_be_bytes();
                field.copy_from_slice(&[h0, h1, w0, w1]);
            }
        }
        assert_eq!(file.frame()?.width, width);
        let error = Jpeg.import(&file.to_bytes()?).err();
        assert_eq!(
            error.as_ref().map(ToString::to_string),
            Raster::check_size(width.into(), height.into())
                .err()
                .as_ref()
                .map(ToString::to_string)
        );
    }
    Ok(())
}

#[test]
fn sides_beyond_jpeg_limits_are_refused_on_export() -> io::Result<()> {
    let raster = Raster::new(65_536, 1, vec![0; 65_536 * 4])?;
    let error = Jpeg.export(&raster, &mut Vec::<u8>::new()).err();
    assert_eq!(
        error.as_ref().map(io::Error::kind),
        Some(io::ErrorKind::Unsupported)
    );
    Ok(())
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
    let error = Jpeg
        .export(&uniform([0, 0, 0, 255])?, &mut FailingWriter)
        .err();
    assert_eq!(
        error.as_ref().map(ToString::to_string),
        Some("disk full".to_owned())
    );
    Ok(())
}
