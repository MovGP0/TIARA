use super::*;

fn picture(color: [u8; 3]) -> Figure {
    let mut bitmap = vec![255_u8; 78];
    bitmap[..54].fill(0);
    bitmap[..2].copy_from_slice(b"BM");
    for (at, value) in [(2, 78_u32), (10, 54), (14, 40), (18, 4), (22, 2), (34, 24)] {
        bitmap[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    bitmap[26..30].copy_from_slice(&[1, 0, 24, 0]);
    bitmap[69..72].copy_from_slice(&[color[2], color[1], color[0]]);
    bitmap[60..63].fill(0);
    let mut body = Vec::new();
    body.extend_from_slice(&8_i16.to_le_bytes());
    body.extend_from_slice(&(-4_i16).to_le_bytes());
    body.extend_from_slice(&[1, 1, 0, 0]);
    body.extend_from_slice(&78_u32.to_le_bytes());
    body.extend_from_slice(&0_u32.to_le_bytes());
    body.extend_from_slice(&1.0_f32.to_le_bytes());
    body.extend(bitmap);
    Figure::Picture(tiara_circuit::ddb_picture::Picture::decode(&body, 0x105).unwrap())
}

fn place(x: i16, y: i16) -> Place {
    Place { x, y }
}

#[test]
fn native_macro_requires_exact_saved_pins_and_its_own_drawing() {
    use tiara_circuit::schematic_document::Point;

    let pins = [
        Pin::new("In", Point::new(-2, 0)),
        Pin::new("Out", Point::new(2, 0)),
    ];
    let drawing = SymbolDrawing {
        designator: "X".into(),
        pins: pins.to_vec(),
        figures: vec![Figure::Line {
            from: place(-16, 0),
            to: place(16, 0),
        }],
    };
    let projected = project_native_macro(7, &pins, Some(&drawing), true);
    assert_eq!(projected.name, "SPICE macro");
    assert!(projected.available && !projected.automatic);
    assert_eq!(projected.primitives.len(), 1);
    assert!(projected.notices.is_empty());

    let mut moved = pins.clone();
    moved[0].offset = Point::new(-1, 0);
    for rejected in [
        project_native_macro(7, &moved, Some(&drawing), true),
        project_native_macro(7, &pins, None, false),
    ] {
        assert!(!rejected.available);
        assert!(rejected.primitives.is_empty());
        assert!(!rejected.notices.is_empty());
    }
}

fn owned_text() -> Figure {
    let mut body = vec![
        5, b'~', b'A', b'B', b'~', b'C', 0, 5, b'A', b'r', b'i', b'a', b'l', 0,
    ];
    body.extend(0_i16.to_le_bytes());
    body.extend((-24_i16).to_le_bytes());
    body.extend(0.75_f64.to_le_bytes());
    body.extend([1, 1]);
    body.extend(0x0000_00ff_u32.to_le_bytes());
    Figure::Text(tiara_circuit::ddb_graphics::Text::decode(&body).unwrap())
}

#[test]
fn projection_matches_the_owned_browser_serialization_fixture_in_local_grid_units() {
    let drawing = SymbolDrawing {
        designator: "X".into(),
        pins: Vec::new(),
        figures: vec![
            Figure::Line {
                from: place(0, 0),
                to: place(40, 0),
            },
            Figure::Shape(tiara_circuit::ddb_graphics::Shape {
                mode: tiara_circuit::ddb_graphics::ShapeMode::Rectangle,
                from: place(8, -4),
                to: place(32, 4),
                stroke: [0; 3],
                fill: None,
                width: 1,
            }),
            Figure::Polyline {
                points: vec![place(-8, -8), place(0, -16), place(8, -8)],
            },
            picture([0, 255, 0]),
            owned_text(),
        ],
    };
    let projected = project_part(1, Some(0x20a), Some(&drawing), &[]);
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/native-symbol.json")).unwrap();
    assert_eq!(serde_json::to_value(projected).unwrap(), expected);
}

#[test]
fn picture_projection_keeps_frame_extent_color_key_and_grayscale_coverage() {
    for (color, monochrome) in [([0, 255, 0], false), ([128, 128, 128], true)] {
        let drawing = SymbolDrawing {
            designator: "X".into(),
            figures: vec![picture(color)],
            pins: Vec::new(),
        };
        let projected = project_part(1, Some(0x20a), Some(&drawing), &[]);
        assert_eq!(
            projected.bounds,
            Bounds {
                left: 1.0,
                top: -0.5,
                right: 1.5,
                bottom: -0.25
            }
        );
        let Primitive::Picture {
            at,
            pixel_size,
            width,
            height,
            monochrome: actual,
            runs,
        } = &projected.primitives[0]
        else {
            panic!("picture projection missing");
        };
        assert_eq!(*at, LocalPoint { x: 1.0, y: -0.5 });
        assert!((pixel_size - 1.0 / 8.0).abs() < f64::EPSILON);
        assert_eq!((*width, *height, *actual), (4, 2, monochrome));
        assert_eq!(runs.len(), 2, "transparent source key must not be drawn");
        assert_eq!((runs[0].x, runs[0].y, runs[0].rgb), (1, 0, color));
        assert_eq!((runs[1].x, runs[1].y, runs[1].rgb), (2, 1, [0; 3]));
    }
}

#[test]
fn unsupported_figure_positions_and_encodings_are_named_without_invented_geometry() {
    let drawing = SymbolDrawing {
        designator: "X".into(),
        figures: vec![
            Figure::Unknown { kind: 103 },
            Figure::Unknown { kind: 106 },
            Figure::Unknown { kind: 999 },
        ],
        pins: Vec::new(),
    };
    let projected = project_part(1, Some(0x20a), Some(&drawing), &[]);
    assert!(!projected.available);
    assert!(projected.primitives.is_empty());
    assert_eq!(projected.notices.len(), 3);
    assert!(
        projected
            .notices
            .iter()
            .any(|notice| notice.contains("text layout"))
    );
    assert!(
        projected
            .notices
            .iter()
            .any(|notice| notice.contains("picture encoding"))
    );
    assert!(
        projected
            .notices
            .iter()
            .any(|notice| notice.contains("999"))
    );
}

#[test]
fn saved_pin_bounds_remain_visible_without_a_symbol_body() {
    let projected = project_part(
        1,
        Some(0x220),
        None,
        &[Pin::new(
            "test",
            tiara_circuit::schematic_document::Point::new(-20, 30),
        )],
    );
    assert!(!projected.available);
    assert_eq!(
        projected.bounds,
        Bounds {
            left: -20.0,
            top: -3.5,
            right: 3.5,
            bottom: 30.0
        }
    );
    assert!(projected.notices[0].contains("0x0220"));
}

#[test]
fn polygon_projection_preserves_closed_shape_paint_and_pen_bounds() {
    let drawing = SymbolDrawing {
        designator: "X".into(),
        pins: Vec::new(),
        figures: vec![Figure::Polygon(tiara_circuit::ddb_graphics::Polygon {
            points: vec![place(-24, -16), place(16, 0), place(-24, 16)],
            stroke: [12, 34, 56],
            fill: Some([65, 43, 21]),
            width: 2,
        })],
    };
    let projected = project_part(1, None, Some(&drawing), &[]);
    assert_eq!(
        projected.primitives,
        vec![Primitive::Polygon {
            points: vec![
                LocalPoint { x: -3.0, y: -2.0 },
                LocalPoint { x: 2.0, y: 0.0 },
                LocalPoint { x: -3.0, y: 2.0 }
            ],
            stroke: [12, 34, 56],
            fill: Some([65, 43, 21]),
            width: 0.25,
        }]
    );
    assert_eq!(
        projected.bounds,
        Bounds {
            left: -3.125,
            top: -2.125,
            right: 2.125,
            bottom: 2.125
        }
    );
}
