use super::{Shape, ShapeMode, Text, TextRange};
use crate::ddb_device::Place;

fn shape_body(mode: u8) -> Vec<u8> {
    let mut body = vec![mode];
    for value in [3_i16, -7, 23, 17] {
        body.extend(value.to_le_bytes());
    }
    body.extend(0x0012_3456_u32.to_le_bytes());
    body.extend((-2_i32).to_le_bytes());
    body.extend(2_i16.to_le_bytes());
    body
}

fn text_body(text: &[u8], font: &[u8], scale: f64) -> Vec<u8> {
    let mut body = Vec::new();
    for value in [text, font] {
        body.push(u8::try_from(value.len()).unwrap());
        body.extend(value);
        body.push(0);
    }
    body.extend(12_i16.to_le_bytes());
    body.extend((-6_i16).to_le_bytes());
    body.extend(scale.to_le_bytes());
    body.extend([1, 1]);
    body.extend(0x0012_3456_u32.to_le_bytes());
    body
}

#[test]
fn shape_modes_retain_geometry_paint_fill_and_cosmetic_width() {
    for (mode, expected) in [
        (0, ShapeMode::Rectangle),
        (1, ShapeMode::Ellipse),
        (2, ShapeMode::QuarterArc),
    ] {
        let shape = Shape::decode(&shape_body(mode)).unwrap();
        assert_eq!(shape.mode, expected);
        assert_eq!(shape.from, Place { x: 3, y: -7 });
        assert_eq!(shape.to, Place { x: 23, y: 17 });
        assert_eq!(shape.stroke, [0x56, 0x34, 0x12]);
        assert_eq!(shape.fill, None);
        assert_eq!(shape.width, 2);
    }
    let mut body = shape_body(2);
    body[13..17].copy_from_slice(&0x00ab_cdef_u32.to_le_bytes());
    body[17..19].fill(0);
    let shape = Shape::decode(&body).unwrap();
    assert_eq!(shape.fill, Some([0xef, 0xcd, 0xab]));
    assert_eq!(shape.width, 0);
}

#[test]
fn invalid_shape_modes_lengths_colors_and_widths_are_refused() {
    assert!(Shape::decode(&shape_body(3)).is_none());
    let body = shape_body(1);
    for length in 0..body.len() {
        assert!(Shape::decode(&body[..length]).is_none());
    }
    let mut extended = body.clone();
    extended.push(0);
    assert!(Shape::decode(&extended).is_none());
    for at in [9, 13] {
        let mut invalid = body.clone();
        invalid[at..at + 4].copy_from_slice(&0x8000_0000_u32.to_le_bytes());
        assert!(Shape::decode(&invalid).is_none());
    }
    let mut invalid = body;
    invalid[17..19].copy_from_slice(&(-1_i16).to_le_bytes());
    assert!(Shape::decode(&invalid).is_none());
}

#[test]
fn text_layout_uses_separate_string_terminators_and_the_verified_fixed_tail() {
    let body = text_body(b"ABC", b"Arial", 1.25);
    let text = Text::decode(&body).unwrap();
    assert_eq!(text.bytes, b"ABC");
    assert_eq!(text.font, "Arial");
    assert_eq!(text.at, Place { x: 12, y: -6 });
    assert!(text.bold && text.italic);
    assert_eq!(text.color, [0x56, 0x34, 0x12]);
    let expected = 8.0 * 96.0 / 72.0 * 1.25;
    assert!((text.em_size() - expected).abs() < 1e-12);
}

#[test]
fn malformed_text_strings_flags_scale_and_color_are_refused() {
    let body = text_body(b"ABC", b"Arial", 1.0);
    for length in 0..body.len() {
        assert!(Text::decode(&body[..length]).is_none());
    }
    for index in [4, 11] {
        let mut invalid = body.clone();
        invalid[index] = b'X';
        assert!(Text::decode(&invalid).is_none());
    }
    for scale in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::MAX] {
        assert!(Text::decode(&text_body(b"ABC", b"Arial", scale)).is_none());
    }
    for offset in [12, 13] {
        let mut invalid = body.clone();
        let tail = invalid.len() - 18;
        invalid[tail + offset] = 2;
        assert!(Text::decode(&invalid).is_none());
    }
    let mut extended = body;
    extended.push(0);
    assert!(Text::decode(&extended).is_none());
}

#[test]
fn installed_shape_and_text_layouts_use_the_verified_decoder() {
    let Some(root) = std::env::var_os("TIARA_TINA_HOME").map(std::path::PathBuf::from) else {
        return;
    };
    let mut counts = [0_usize; 4];
    for entry in std::fs::read_dir(root).unwrap().flatten() {
        let path = entry.path();
        if !path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("ddb"))
        {
            continue;
        }
        let mut container = crate::obss::Container::open(std::io::BufReader::new(
            std::fs::File::open(&path).unwrap(),
        ))
        .unwrap();
        for device in crate::ddb_device::read_all(&mut container).unwrap() {
            for primitive in device
                .elements
                .iter()
                .flat_map(|element| element.drawing.iter().flatten())
            {
                match primitive.kind {
                    102 => {
                        let shape = Shape::decode(&primitive.body).unwrap_or_else(|| {
                            panic!("{} / {}: shape was refused", path.display(), device.name)
                        });
                        let index = match shape.mode {
                            ShapeMode::Rectangle => 0,
                            ShapeMode::Ellipse => 1,
                            ShapeMode::QuarterArc => 2,
                        };
                        counts[index] += 1;
                    }
                    103 => {
                        assert!(
                            Text::decode(&primitive.body).is_some(),
                            "{} / {}: text layout was refused",
                            path.display(),
                            device.name
                        );
                        counts[3] += 1;
                    }
                    _ => {}
                }
            }
        }
    }
    assert!(
        counts.iter().all(|count| *count > 0),
        "missing native shape or text coverage: {counts:?}"
    );
}

#[test]
fn text_overbars_use_character_ranges_and_odd_markers_are_only_removed() {
    let text = Text::decode(&text_body(b"~AB~CD~E~", b"Arial", 1.0)).unwrap();
    let formatted = text.formatted().unwrap();
    assert_eq!(formatted.text, "ABCDE");
    assert_eq!(
        formatted.overbars,
        vec![
            TextRange { start: 0, end: 2 },
            TextRange { start: 4, end: 5 }
        ]
    );
    for raw in [b"~ABC".as_slice(), b"ABC~", b"~A~B~C"] {
        let formatted = Text::decode(&text_body(raw, b"Arial", 1.0))
            .unwrap()
            .formatted()
            .unwrap();
        assert_eq!(formatted.text, "ABC");
        assert!(formatted.overbars.is_empty());
    }
}

#[test]
fn windows_symbol_uses_private_cmap_characters_and_unknown_ansi_is_named() {
    let body = text_body(&[b'~', 0xb3, b'~', 0xae], b"Symbol", 1.0);
    let text = Text::decode(&body).unwrap();
    let formatted = text.formatted().unwrap();
    assert_eq!(formatted.text, "\u{f0b3}\u{f0ae}");
    assert_eq!(formatted.overbars, vec![TextRange { start: 0, end: 1 }]);
    assert_eq!(text.bytes, &[b'~', 0xb3, b'~', 0xae]);
    let text = Text::decode(&text_body(&[0xb3], b"Arial", 1.0)).unwrap();
    assert_eq!(
        text.formatted(),
        Err("Native ANSI text code page is not specified.")
    );
    let text = Text::decode(&text_body(b"A\nB", b"Arial", 1.0)).unwrap();
    assert_eq!(
        text.formatted(),
        Err("Native text control character is not supported.")
    );
}

#[test]
fn text_transforms_its_rounded_center_and_keeps_glyphs_upright() {
    use crate::schematic_document::Rotation;
    let text = Text::decode(&text_body(b"ABC", b"Arial", 1.0)).unwrap();
    for (rotation, mirrored, expected) in [
        (Rotation::None, false, (12.0, -6.0)),
        (Rotation::None, true, (-22.0, -6.0)),
        (Rotation::Quarter, false, (-3.0, 13.0)),
        (Rotation::Quarter, true, (-3.0, -21.0)),
        (Rotation::Half, false, (-22.0, -2.0)),
        (Rotation::Half, true, (12.0, -2.0)),
        (Rotation::ThreeQuarters, false, (-7.0, -21.0)),
        (Rotation::ThreeQuarters, true, (-7.0, 13.0)),
    ] {
        assert_eq!(text.anchor(10.0, 8.0, rotation, mirrored), Some(expected));
    }
    assert_eq!(
        text.anchor(10.5, 8.5, Rotation::None, true),
        Some((-22.0, -6.0))
    );
    for width in [f64::NAN, -1.0, f64::INFINITY, f64::from(i32::MAX) + 1.0] {
        assert!(text.anchor(width, 8.0, Rotation::None, false).is_none());
    }
}
