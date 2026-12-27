use super::*;
use tiara_format_ddb::{Device, Element, Library, Primitive, Record, ShortString};

#[test]
fn first_bitmap_frame_uses_scale_and_omits_transparent_background() -> Result<(), String> {
    // A two-pixel row with one white transparency key and a blue pixel.
    let mut bmp = vec![0; 62];
    bmp[..2].copy_from_slice(b"BM");
    for (offset, number) in [(2, 62_u32), (10, 54), (14, 40), (18, 2), (22, 1), (34, 8)] {
        bmp[offset..offset + 4].copy_from_slice(&number.to_le_bytes());
    }
    bmp[26..30].copy_from_slice(&[1, 0, 24, 0]);
    bmp[54..60].copy_from_slice(&[255, 255, 255, 255, 0, 0]);
    let mut body = vec![0, 0, 0, 0, 1, 1, 0, 0];
    body.extend(62_u32.to_le_bytes());
    body.extend(0_u32.to_le_bytes());
    body.extend(2.0_f32.to_le_bytes());
    body.extend(bmp);
    let bytes = encode(vec![record(
        "Display",
        vec![Primitive {
            kind: 106,
            version: 0x105,
            body,
        }],
    )?])?;
    visit(&bytes, &mut |part| {
        let art = &part.artwork.graphics;
        assert_eq!(art.len(), 1);
        assert_eq!(
            art[0].geometry,
            Geometry::Rectangle {
                start: [NM / 2, 0],
                end: [NM, -NM / 2]
            }
        );
        assert_eq!(
            art[0].fill,
            Fill::Color {
                rgba: [0, 0, 255, 255]
            }
        );
        assert_eq!(art[0].stroke.width_nm, -1);
        Ok(())
    })
}

fn pin(name: &str, x: i16, y: i16, facing: u8) -> Primitive {
    let mut body = vec![0; 46];
    body[0] = u8::try_from(name.len()).unwrap_or_default();
    body[1..=name.len()].copy_from_slice(name.as_bytes());
    body[19] = 32;
    body[20] = facing;
    body[21..23].copy_from_slice(&x.to_le_bytes());
    body[23..25].copy_from_slice(&y.to_le_bytes());
    Primitive {
        kind: 100,
        version: 0x105,
        body,
    }
}

fn record(name: &str, primitives: Vec<Primitive>) -> Result<Record, String> {
    Ok(Record::Device {
        version: 0x105,
        device: Device {
            extra: Some(0),
            name: ShortString::from_text(name).map_err(|e| e.to_string())?,
            label: ShortString::from_text("Q").map_err(|e| e.to_string())?,
            elements: vec![
                Element {
                    count: 3,
                    drawing: [vec![pin("Rotated", 8, 0, 0)], vec![]],
                    ..Element::default()
                },
                Element {
                    count: 0,
                    drawing: [primitives, vec![]],
                    ..Element::default()
                },
            ],
            ..Device::default()
        },
    })
}

fn encode(records: Vec<Record>) -> Result<Vec<u8>, String> {
    Library {
        records,
        trailer: vec![0x11, 0x77],
        ..Library::default()
    }
    .encode()
    .map_err(|e| e.to_string())
}

#[test]
fn canonical_drawing_retains_original_terminal_order_grid_and_shape() -> Result<(), String> {
    let mut shape = vec![0];
    for n in [-8_i16, -8, 8, 8] {
        shape.extend(n.to_le_bytes());
    }
    shape.extend(0x0033_2211_u32.to_le_bytes());
    shape.extend(0xffff_fffe_u32.to_le_bytes());
    shape.extend(1_i16.to_le_bytes());
    let bytes = encode(vec![
        Record::Other {
            tag: 0x19,
            sub: 0,
            data: vec![1, 2],
        },
        record(
            "12",
            vec![
                pin("A", -16, 8, 0),
                pin("A", 0, -16, 1),
                pin("Out", 16, 0, 2),
                pin("G", 0, 16, 3),
                Primitive {
                    kind: 102,
                    version: 0x105,
                    body: shape,
                },
            ],
        )?,
    ])?;
    let mut parts = Vec::new();
    visit(&bytes, &mut |part| {
        parts.push(part);
        Ok(())
    })?;
    assert_eq!(parts.len(), 1);
    let part = &parts[0];
    assert_eq!(part.name, "12");
    assert_eq!(part.field("Reference"), "Q");
    assert_eq!(part.field("Value"), "12");
    assert_eq!(part.pins.len(), 4);
    assert_eq!(
        part.pins
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>(),
        ["A", "A", "Out", "G"]
    );
    assert_eq!(
        part.pins
            .iter()
            .map(|p| p.number.as_str())
            .collect::<Vec<_>>(),
        ["1", "2", "3", "4"]
    );
    assert_eq!(
        part.pins.iter().map(|p| p.angle).collect::<Vec<_>>(),
        [0, 270, 180, 90]
    );
    assert_eq!(part.pins[0].position_nm, [-2_540_000, -1_270_000]);
    assert_eq!(tiara_parts::drawing::grid_nm(&part.pins), Some(GRID));
    assert_eq!(part.artwork.graphics.len(), 5);
    assert_eq!(
        part.artwork.graphics[0].geometry,
        Geometry::Polyline {
            points: vec![[-2 * GRID, -GRID], [-GRID, -GRID]]
        }
    );
    assert_eq!(
        part.artwork.graphics[4].geometry,
        Geometry::Rectangle {
            start: [-GRID, GRID],
            end: [GRID, -GRID]
        }
    );
    assert_eq!(
        part.artwork.graphics[4].stroke.color,
        Some([17, 34, 51, 255])
    );
    Ok(())
}

#[test]
fn malformed_and_ambiguous_electrical_data_is_rejected() -> Result<(), String> {
    let invalid = record("X", vec![pin("A", 0, 0, 5)])?;
    let off_grid = record("Y", vec![pin("B", 1, 0, 0)])?;
    let duplicate = record("Z", vec![])?;
    let mut truncated = encode(vec![duplicate.clone()])?;
    truncated.truncate(truncated.len() - 10);
    for bytes in [
        vec![0, 1, 2],
        encode(vec![])?,
        encode(vec![invalid])?,
        encode(vec![off_grid])?,
        encode(vec![duplicate.clone(), duplicate])?,
        truncated,
    ] {
        assert!(visit(&bytes, &mut |_| Ok(())).is_err());
    }
    Ok(())
}

#[test]
fn stops_before_decoding_later_device_and_notes_unknown_artwork() -> Result<(), String> {
    let first = record(
        "Test",
        vec![Primitive {
            kind: 999,
            version: 0,
            body: vec![],
        }],
    )?;
    let second = record("Bad", vec![pin("A", 0, 0, 9)])?;
    let bytes = encode(vec![first, second])?;
    let result = visit(&bytes, &mut |part| {
        assert_eq!(part.name, "Test");
        assert!(!part.field("TINA Preview").is_empty());
        Err("cancel".to_owned())
    });
    assert!(result.is_err_and(|e| e == "cancel"));
    Ok(())
}

#[test]
fn native_labels_and_circular_shapes_keep_their_anchors() -> Result<(), String> {
    let text = Text::owned("µF".into(), Place { x: 4, y: 8 });
    let display = label(&text)?.ok_or("missing label")?;
    assert_eq!(display.value, "µF");
    assert_eq!(display.at, [GRID / 2, -GRID]);
    assert_eq!(display.justify, ["left", "top"]);
    let mut shape = Shape {
        mode: ShapeMode::Ellipse,
        from: Place { x: -8, y: -8 },
        to: Place { x: 8, y: 8 },
        stroke: [0; 3],
        fill: None,
        width: 1,
    };
    assert_eq!(
        geometry(&shape)?,
        Geometry::Circle {
            center: [0, 0],
            radius_nm: GRID
        }
    );
    shape.mode = ShapeMode::QuarterArc;
    let Geometry::Polyline { points } = geometry(&shape)? else {
        return Err("Expected quarter arc".into());
    };
    assert_eq!(points.first(), Some(&[-GRID, GRID]));
    assert_eq!(points.last(), Some(&[GRID, -GRID]));
    Ok(())
}
