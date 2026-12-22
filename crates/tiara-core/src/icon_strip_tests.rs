use super::{ENABLED_STRIP, Error, Strip};
use std::path::PathBuf;

#[test]
fn every_strip_error_has_a_specific_message() {
    assert_eq!(Error::Io("disk error".to_owned()).to_string(), "disk error");
    assert_eq!(Error::NotABitmap.to_string(), "this is not a bitmap");
    assert_eq!(
        Error::NotFourBitColour.to_string(),
        "this is not a sixteen-colour bitmap"
    );
    assert_eq!(
        Error::CutShort.to_string(),
        "the bitmap ends in the middle of its pixels"
    );
}

/// A bitmap of the kind the bar uses: two tiles of two by two.
fn a_strip() -> Vec<u8> {
    let across = 4_i32;
    let down = 2_i32;
    // Two pixels a byte, rows padded out to four bytes.
    let row_bytes = 4_usize;
    let start = 14 + 40 + 64;
    let mut bytes = vec![0_u8; start];
    bytes[0] = b'B';
    bytes[1] = b'M';
    bytes[10..14].copy_from_slice(&u32::try_from(start).unwrap().to_le_bytes());
    bytes[14..18].copy_from_slice(&40_u32.to_le_bytes());
    bytes[18..22].copy_from_slice(&across.to_le_bytes());
    bytes[22..26].copy_from_slice(&down.to_le_bytes());
    bytes[26..28].copy_from_slice(&1_u16.to_le_bytes());
    bytes[28..30].copy_from_slice(&4_u16.to_le_bytes());

    // Colour 1 is red and colour 2 is green; the rest are black.
    bytes[14 + 40 + 4..14 + 40 + 8].copy_from_slice(&[0, 0, 0xFF, 0]);
    bytes[14 + 40 + 8..14 + 40 + 12].copy_from_slice(&[0, 0xFF, 0, 0]);

    // The bottom row first: colours 1,1,2,2 then the top row 2,2,1,1.
    bytes.extend_from_slice(&[0x11, 0x22, 0, 0][..row_bytes]);
    bytes.extend_from_slice(&[0x22, 0x11, 0, 0][..row_bytes]);
    bytes
}

#[test]
fn a_strip_says_how_many_pictures_it_holds() {
    let strip = Strip::from_bytes(&a_strip()).unwrap();
    assert_eq!(strip.across(), 4);
    assert_eq!(strip.down(), 2);
    assert_eq!(strip.count(), 2);
}

#[test]
fn a_picture_comes_out_the_right_way_up() {
    let strip = Strip::from_bytes(&a_strip()).unwrap();
    let first = strip.picture(0).unwrap();

    // Two by two, four bytes a pixel.
    assert_eq!(first.len(), 2 * 2 * 4);
    // The top left is green, because the file writes the bottom row
    // first and the top row is 2,2,1,1.
    assert_eq!(&first[0..4], &[0, 0xFF, 0, 0xFF]);
    // And the bottom left is red.
    assert_eq!(&first[8..12], &[0xFF, 0, 0, 0xFF]);
}

#[test]
fn the_second_picture_is_the_next_one_along() {
    let strip = Strip::from_bytes(&a_strip()).unwrap();
    let second = strip.picture(1).unwrap();

    // Its top left is the other colour.
    assert_eq!(&second[0..4], &[0xFF, 0, 0, 0xFF]);
    assert_eq!(strip.picture(2), None);
}

#[test]
fn something_that_is_not_a_bitmap_is_refused() {
    assert_eq!(Strip::from_bytes(b"not a bitmap"), Err(Error::NotABitmap));
    assert_eq!(Strip::from_bytes(&[]), Err(Error::NotABitmap));
}

#[test]
fn a_bitmap_of_another_kind_is_refused_rather_than_misread() {
    let mut deeper = a_strip();
    // Twenty-four bits a pixel, which this does not read.
    deeper[28..30].copy_from_slice(&24_u16.to_le_bytes());
    assert_eq!(Strip::from_bytes(&deeper), Err(Error::NotFourBitColour));

    let mut squashed = a_strip();
    squashed[30..34].copy_from_slice(&1_u32.to_le_bytes());
    assert_eq!(Strip::from_bytes(&squashed), Err(Error::NotFourBitColour));
}

#[test]
fn a_bitmap_that_ends_too_soon_is_refused() {
    let whole = a_strip();
    assert_eq!(
        Strip::from_bytes(&whole[..whole.len() - 2]),
        Err(Error::CutShort)
    );
}

#[test]
fn the_installed_strip_holds_the_bars_pictures() {
    // Read at run time and never committed.
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from) else {
        return;
    };
    let path = super::file_in(&installation);
    if !path.is_file() {
        return;
    }

    let strip = Strip::read(&path).unwrap();
    // 7,308 across and 29 down, which is 252 pictures of 29 by 29.
    assert_eq!(strip.down(), 29);
    assert_eq!(strip.count(), strip.across() / 29);
    assert!(strip.count() > 200, "{} pictures is too few", strip.count());

    let first = strip.picture(0).unwrap();
    assert_eq!(first.len(), 29 * 29 * 4);
    // Every picture in it comes out, and the one past the end does not.
    assert!(strip.picture(strip.count() - 1).is_some());
    assert!(strip.picture(strip.count()).is_none());
    assert!(path.ends_with(ENABLED_STRIP));
}
