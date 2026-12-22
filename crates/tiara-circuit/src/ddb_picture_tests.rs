use super::{Picture, PixelRun};
use crate::ddb_device::Place;

/// Original synthetic pixels; no installation artwork is copied into tests.
fn picture_body(modern: bool, top_down: bool, colored: bool) -> Vec<u8> {
    let mut bitmap = vec![0_u8; 54 + 20 * 3];
    bitmap[..2].copy_from_slice(b"BM");
    let length = u32::try_from(bitmap.len()).unwrap();
    for (at, value) in [(2, length), (10, 54), (14, 40), (18, 6), (34, 60)] {
        bitmap[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    let height: i32 = if top_down { -3 } else { 3 };
    bitmap[22..26].copy_from_slice(&height.to_le_bytes());
    bitmap[26..30].copy_from_slice(&[1, 0, 24, 0]);
    let green = if colored { [0, 255, 0] } else { [0, 0, 0] };
    for (y, first) in [
        [[255, 255, 255], green],
        [[0, 0, 0], [128, 128, 128]],
        [[0, 0, 0], [128, 128, 128]],
    ]
    .into_iter()
    .enumerate()
    {
        let row = if top_down { y } else { 2 - y };
        for (x, rgb) in first.into_iter().chain([[255, 0, 0]; 4]).enumerate() {
            let at = 54 + row * 20 + x * 3;
            bitmap[at..at + 3].copy_from_slice(&[rgb[2], rgb[1], rgb[0]]);
        }
    }
    let mut body = Vec::new();
    body.extend_from_slice(&(-8_i16).to_le_bytes());
    body.extend_from_slice(&(-4_i16).to_le_bytes());
    body.extend_from_slice(&[3, 1, 0, 0]);
    body.extend_from_slice(&length.to_le_bytes());
    body.extend_from_slice(&4_u32.to_le_bytes());
    if modern {
        body.extend_from_slice(&2.0_f32.to_le_bytes());
    }
    body.extend_from_slice(&bitmap);
    body.extend_from_slice(b"note");
    body
}

#[test]
fn picture_reads_the_first_frame_origin_scale_color_key_and_exact_pixels() {
    let body = picture_body(true, false, true);
    let picture = Picture::decode(&body, 0x105).unwrap();
    assert_eq!(picture.at, Place { x: -8, y: -4 });
    assert_eq!(
        (picture.width, picture.height, picture.frame_count),
        (2, 3, 3)
    );
    assert!((picture.pixels_per_unit() - 2.0).abs() < f32::EPSILON);
    assert!(!picture.monochrome);
    assert_eq!(
        picture.runs.as_ref(),
        &[
            PixelRun {
                x: 1,
                y: 0,
                width: 1,
                height: 1,
                rgb: [0, 255, 0]
            },
            PixelRun {
                x: 0,
                y: 1,
                width: 1,
                height: 2,
                rgb: [0, 0, 0]
            },
            PixelRun {
                x: 1,
                y: 1,
                width: 1,
                height: 2,
                rgb: [128, 128, 128]
            },
        ]
    );
}

#[test]
fn picture_top_down_and_bottom_up_rows_have_the_same_result() {
    assert_eq!(
        Picture::decode(&picture_body(true, true, true), 0x105),
        Picture::decode(&picture_body(true, false, true), 0x105)
    );
}

#[test]
fn picture_legacy_version_uses_scale_one_and_the_old_payload_offset() {
    let picture = Picture::decode(&picture_body(false, false, false), 0x103).unwrap();
    assert!((picture.pixels_per_unit() - 1.0).abs() < f32::EPSILON);
    assert!(picture.monochrome);
    assert_eq!(picture.frame_count, 3);
}

#[test]
fn picture_rejects_truncated_payload_and_invalid_lengths() {
    let body = picture_body(true, false, true);
    for length in 0..body.len() {
        assert!(
            Picture::decode(&body[..length], 0x105).is_none(),
            "length {length}"
        );
    }
    let mut extra = body.clone();
    extra.push(0);
    assert!(Picture::decode(&extra, 0x105).is_none());
    let mut invalid = body;
    invalid[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Picture::decode(&invalid, 0x105).is_none());
}

#[test]
fn picture_rejects_zero_frames_bad_scale_and_unsupported_bitmap_headers() {
    let body = picture_body(true, false, true);
    for scale in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::MIN_POSITIVE] {
        let mut invalid = body.clone();
        invalid[16..20].copy_from_slice(&scale.to_le_bytes());
        assert!(Picture::decode(&invalid, 0x105).is_none());
    }
    for (at, bytes) in [
        (4, vec![0]),
        (4, vec![4]),
        (20, vec![0, 0]),
        (20 + 26, vec![2, 0]),
        (20 + 28, vec![32, 0]),
        (20 + 30, vec![1, 0, 0, 0]),
        (20 + 22, i32::MIN.to_le_bytes().to_vec()),
        (20 + 10, vec![0; 4]),
        (20 + 2, u32::MAX.to_le_bytes().to_vec()),
    ] {
        let mut invalid = body.clone();
        invalid[at..at + bytes.len()].copy_from_slice(&bytes);
        assert!(Picture::decode(&invalid, 0x105).is_none(), "field {at}");
    }
}

#[test]
fn installed_picture_payloads_are_decoded_in_the_actual_library_route() {
    let Some(root) = std::env::var_os("TIARA_TINA_HOME") else {
        return;
    };
    let mut count = 0;
    for path in std::fs::read_dir(root)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("ddb"))
        })
    {
        let mut container = crate::obss::Container::open(std::io::BufReader::new(
            std::fs::File::open(&path).unwrap(),
        ))
        .unwrap();
        for device in crate::ddb_device::read_all(&mut container).unwrap() {
            for primitive in device
                .elements
                .first()
                .into_iter()
                .flat_map(|element| element.drawing.iter().flatten())
                .filter(|primitive| primitive.kind == 106)
            {
                assert!(
                    matches!(primitive.figure(), crate::ddb_device::Figure::Picture(_)),
                    "{} device {}",
                    path.display(),
                    device.name
                );
                count += 1;
            }
        }
    }
    assert!(count > 0);
    println!("Decoded {count} installed picture bodies");
}
