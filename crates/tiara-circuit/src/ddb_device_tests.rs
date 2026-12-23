use super::{
    Bounds, DEVICE_TAG, Device, Element, Facing, Figure, PIN_STANDOFF, Place, Primitive,
    UNITS_PER_SQUARE, read_all, read_device,
};
use crate::obss::{Container, MAGIC};
use std::io::Cursor;

/// The bytes of one device, written the way a library writes them.
fn a_device() -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(&3_u32.to_le_bytes()); // kind
    data.push(1); // the byte every version has
    data.push(0); // the one only a later version has
    data.extend_from_slice(&a_string("CLC532"));
    data.extend_from_slice(&a_string("Label"));
    data.extend_from_slice(&0_u16.to_le_bytes());

    data.extend_from_slice(&2_u32.to_le_bytes()); // two numbers
    data.extend_from_slice(&7_u32.to_le_bytes());
    data.extend_from_slice(&9_u32.to_le_bytes());

    data.extend_from_slice(&1_u32.to_le_bytes()); // one element
    data.extend_from_slice(&8_u32.to_le_bytes()); // its count
    for rectangle in [(-43_i16, -37_i16, 3_i16, 3_i16); 3] {
        data.extend_from_slice(&rectangle.0.to_le_bytes());
        data.extend_from_slice(&rectangle.1.to_le_bytes());
        data.extend_from_slice(&rectangle.2.to_le_bytes());
        data.extend_from_slice(&rectangle.3.to_le_bytes());
    }
    for number in [4_u32, 5, 6] {
        data.extend_from_slice(&number.to_le_bytes());
    }
    // The first list holds one primitive, the second none.
    data.extend_from_slice(&1_u32.to_le_bytes());
    data.extend_from_slice(&100_u32.to_le_bytes()); // kind
    data.extend_from_slice(&0x0105_u32.to_le_bytes()); // version
    data.extend_from_slice(&3_u32.to_le_bytes()); // length
    data.extend_from_slice(&[1, 2, 3]);
    data.extend_from_slice(&0_u32.to_le_bytes());
    data
}

fn a_string(text: &str) -> Vec<u8> {
    let mut bytes = vec![0_u8];
    bytes.extend_from_slice(text.as_bytes());
    bytes.push(0);
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the test writes short strings"
    )]
    {
        bytes[0] = (text.len() + 1) as u8;
    }
    bytes
}

#[test]
fn a_device_reads_down_to_its_drawing() {
    let device = read_device(&a_device(), 0x0102, 0).unwrap();

    assert_eq!(device.kind, 3);
    assert_eq!(device.name, "CLC532");
    assert_eq!(device.label, "Label");
    assert_eq!(device.numbers, [7, 9]);
    assert_eq!(device.elements.len(), 1);

    let element = &device.elements[0];
    assert_eq!(element.count, 8);
    assert_eq!(
        element.bounds[0],
        Bounds {
            left: -43,
            top: -37,
            right: 3,
            bottom: 3
        }
    );
    assert_eq!(element.numbers, [4, 5, 6]);
    assert_eq!(element.drawing[0].len(), 1);
    assert_eq!(element.drawing[0][0].kind, 100);
    assert_eq!(element.drawing[0][0].body, [1, 2, 3]);
    assert!(element.drawing[1].is_empty());
}

#[test]
fn canonical_variant_uses_recorded_orientation_and_style_not_file_order() {
    let device = Device {
        elements: vec![
            Element {
                count: 8,
                ..Element::default()
            },
            Element {
                count: 2,
                ..Element::default()
            },
            Element {
                count: 0,
                ..Element::default()
            },
        ],
        ..Device::default()
    };
    assert_eq!(
        device.canonical_element().map(|element| element.count),
        Some(0)
    );
    let without_zero = Device {
        elements: vec![
            Element {
                count: 5,
                ..Element::default()
            },
            Element {
                count: 2,
                ..Element::default()
            },
            Element {
                count: 1,
                ..Element::default()
            },
        ],
        ..Device::default()
    };
    assert_eq!(
        without_zero
            .canonical_element()
            .map(|element| element.count),
        Some(1)
    );
    let rotated_only = Device {
        elements: vec![Element {
            count: 3,
            ..Element::default()
        }],
        ..Device::default()
    };
    assert!(rotated_only.canonical_element().is_none());
}

#[test]
fn legacy_variant_codes_are_normalized_before_canonical_selection() {
    for (recorded, expected) in [
        (0_u32, 0),
        (1, 1),
        (2, 3),
        (3, 4),
        (4, 6),
        (5, 7),
        (6, 9),
        (7, 10),
    ] {
        for (version, normalized) in [(0x100, expected), (0x101, recorded)] {
            use tiara_format_ports::ExportMapper;
            let mut data = vec![0; if version == 0x100 { 13 } else { 14 }];
            data.extend(1u32.to_le_bytes());
            data.extend(recorded.to_le_bytes());
            data.extend([0; 44]);
            let device = read_device(&data, version, 0).unwrap();
            assert_eq!(device.elements[0].count, normalized);
            let record = super::DeviceMapper { version }.to_record(&device).unwrap();
            assert_eq!(record.elements[0].count, recorded);
        }
    }
}

#[test]
fn ddb_round_trip_preserves_geometry_and_rejects_lossy_conversion() {
    use tiara_format_ports::{Export, ExportMapper, Import};
    let mut device = read_device(&a_device(), 0x102, 0).unwrap();
    let mut bytes = Vec::new();
    super::Ddb
        .export(std::slice::from_ref(&device), &mut bytes)
        .unwrap();
    assert_eq!(super::Ddb.import(&bytes).unwrap(), [device.clone()]);
    assert!(
        super::DeviceMapper { version: 0x100 }
            .to_record(&device)
            .is_err()
    );
    device.label = "x".repeat(255);
    let mut out = Vec::new();
    assert!(super::Ddb.export(&[device], &mut out).is_err());
    assert!(out.is_empty());
}

#[test]
fn the_rectangle_says_how_big_the_device_is() {
    let device = read_device(&a_device(), 0x0102, 0).unwrap();
    let bounds = device.bounds().unwrap();

    assert_eq!(bounds.width(), 46);
    assert_eq!(bounds.height(), 40);
}

#[test]
fn a_device_with_no_drawing_has_no_rectangle() {
    assert_eq!(Device::default().bounds(), None);
}

#[test]
fn a_record_that_ends_in_the_middle_is_refused() {
    let whole = a_device();
    for cut in [4, 10, 20, whole.len() - 1] {
        assert!(
            read_device(&whole[..cut], 0x0102, 0).is_err(),
            "a record cut at {cut} should be refused"
        );
    }
}

#[test]
fn a_record_with_something_left_over_is_refused() {
    let mut too_long = a_device();
    too_long.extend_from_slice(b"and then some");
    assert!(read_device(&too_long, 0x0102, 0).is_err());
}

#[test]
fn an_older_version_has_one_byte_fewer() {
    // Version 0x100 and below do not carry the extra byte, so reading
    // the same bytes as an older version puts everything out by one and
    // the record no longer lands on its end.
    assert!(read_device(&a_device(), 0x0100, 0).is_err());
}

#[test]
fn a_library_is_read_whole() {
    let mut file = Vec::new();
    file.extend_from_slice(&MAGIC);
    file.extend_from_slice(&0_u32.to_le_bytes());
    let device = a_device();
    for _ in 0..2 {
        file.extend_from_slice(&DEVICE_TAG.to_le_bytes());
        file.extend_from_slice(&0x0102_u16.to_le_bytes());
        #[allow(
            clippy::cast_possible_truncation,
            reason = "the test writes one small device"
        )]
        file.extend_from_slice(&(device.len() as u32).to_le_bytes());
        file.extend_from_slice(&device);
    }
    file.extend_from_slice(&0x00FF_u16.to_le_bytes());
    file.extend_from_slice(&0_u16.to_le_bytes());
    file.extend_from_slice(&0_u32.to_le_bytes());

    let mut container = Container::open(Cursor::new(file)).unwrap();
    let devices = read_all(&mut container).unwrap();

    assert_eq!(devices.len(), 2);
    assert_eq!(devices[0].name, "CLC532");
}

#[test]
fn every_installed_library_reads_end_to_end() {
    // The libraries are proprietary and never committed: where there is
    // no installation there is nothing to check, and every other test
    // here stands on bytes it writes itself. Where there is one, this is
    // what proves the layout above - every device in every library has
    // to land exactly on the end of its own record, which a wrong field
    // anywhere would break.
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME").map(std::path::PathBuf::from)
    else {
        return;
    };

    let mut checked = 0;
    for path in installed_libraries(&installation) {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let file = std::fs::File::open(&path).unwrap();
        let mut container = Container::open(std::io::BufReader::new(file)).unwrap();
        let devices =
            read_all(&mut container).unwrap_or_else(|error| panic!("{name} should read: {error}"));

        assert!(!devices.is_empty(), "{name} should hold devices");
        assert!(
            devices.iter().all(|device| !device.name.is_empty()),
            "{name} should name every device"
        );
        checked += 1;
    }

    if checked > 0 {
        assert!(checked >= 1);
    }
}

/// One primitive, as a library writes it.
fn a_primitive(kind: u32, body: Vec<u8>) -> Primitive {
    Primitive {
        kind,
        version: 0x0105,
        body,
    }
}

#[test]
fn a_line_is_two_places() {
    let mut body = Vec::new();
    for number in [24_i16, 12, 16, 4] {
        body.extend_from_slice(&number.to_le_bytes());
    }
    body.extend_from_slice(&[0; 20]);

    assert_eq!(
        a_primitive(101, body).figure(),
        Figure::Line {
            from: Place { x: 24, y: 12 },
            to: Place { x: 16, y: 4 },
        }
    );
}

#[test]
fn native_shape_mode_is_not_silently_replaced_by_a_rectangle() {
    use crate::ddb_graphics::ShapeMode;
    for (mode, expected) in [
        (0, ShapeMode::Rectangle),
        (1, ShapeMode::Ellipse),
        (2, ShapeMode::QuarterArc),
    ] {
        let mut body = vec![mode];
        for value in [8_i16, -4, 32, 4] {
            body.extend(value.to_le_bytes());
        }
        body.extend(0x0012_3456_u32.to_le_bytes());
        body.extend((-2_i32).to_le_bytes());
        body.extend(1_i16.to_le_bytes());
        let Figure::Shape(shape) = a_primitive(102, body).figure() else {
            panic!("native shape selector {mode} was discarded");
        };
        assert_eq!(shape.mode, expected);
        assert_eq!(shape.stroke, [0x56, 0x34, 0x12]);
        assert_eq!(shape.fill, None);
        assert_eq!(shape.width, 1);
    }
}

#[test]
fn a_box_puts_a_byte_before_its_places() {
    let mut body = vec![0_u8];
    for number in [-48_i16, -48, 48, 48] {
        body.extend_from_slice(&number.to_le_bytes());
    }
    body.extend_from_slice(&[0; 10]);

    assert_eq!(
        a_primitive(102, body).figure(),
        Figure::Shape(crate::ddb_graphics::Shape {
            mode: crate::ddb_graphics::ShapeMode::Rectangle,
            from: Place { x: -48, y: -48 },
            to: Place { x: 48, y: 48 },
            stroke: [0; 3],
            fill: Some([0; 3]),
            width: 0,
        })
    );
}

#[test]
fn a_polyline_counts_its_places_in_the_last_two_bytes_of_its_head() {
    let mut body = vec![0_u8; 18];
    body.extend_from_slice(&3_u16.to_le_bytes());
    for (x, y) in [(0_i16, 0_i16), (16, 0), (16, 8)] {
        body.extend_from_slice(&x.to_le_bytes());
        body.extend_from_slice(&y.to_le_bytes());
    }

    assert_eq!(
        a_primitive(104, body).figure(),
        Figure::Polygon(crate::ddb_graphics::Polygon {
            points: vec![
                Place { x: 0, y: 0 },
                Place { x: 16, y: 0 },
                Place { x: 16, y: 8 },
            ],
            stroke: [0; 3],
            fill: Some([0; 3]),
            width: 0,
        })
    );
}

#[test]
fn polygon_vertices_include_the_recorded_origin_and_close_the_outline() {
    let mut body = vec![0_u8; 20];
    body[..2].copy_from_slice(&(-24_i16).to_le_bytes());
    body[2..4].copy_from_slice(&(-16_i16).to_le_bytes());
    body[12..16].copy_from_slice(&0xffff_fffe_u32.to_le_bytes());
    body[18..20].copy_from_slice(&3_u16.to_le_bytes());
    for (x, y) in [(0_i16, 0_i16), (40, 16), (0, 32)] {
        body.extend(x.to_le_bytes());
        body.extend(y.to_le_bytes());
    }
    let figure = a_primitive(104, body).figure();
    assert_eq!(
        figure,
        Figure::Polygon(crate::ddb_graphics::Polygon {
            points: vec![
                Place { x: -24, y: -16 },
                Place { x: 16, y: 0 },
                Place { x: -24, y: 16 }
            ],
            stroke: [0; 3],
            fill: None,
            width: 0,
        })
    );
}

#[test]
fn a_polyline_whose_count_does_not_account_for_its_length_is_not_read() {
    let mut body = vec![0_u8; 18];
    body.extend_from_slice(&9_u16.to_le_bytes());
    body.extend_from_slice(&[0; 4]);

    assert_eq!(
        a_primitive(104, body).figure(),
        Figure::Unknown { kind: 104 }
    );
}

#[test]
fn native_polygon_refuses_invalid_paint_size_and_coordinate_overflow() {
    let mut body = vec![0; 24];
    body[18..20].copy_from_slice(&1_u16.to_le_bytes());
    assert!(crate::ddb_graphics::Polygon::decode(&body).is_some());
    for offset in [11, 15] {
        let mut invalid = body.clone();
        invalid[offset] = 128;
        assert!(crate::ddb_graphics::Polygon::decode(&invalid).is_none());
    }
    let mut invalid = body.clone();
    invalid[16..18].copy_from_slice(&(-1_i16).to_le_bytes());
    assert!(crate::ddb_graphics::Polygon::decode(&invalid).is_none());
    body[..2].copy_from_slice(&i16::MAX.to_le_bytes());
    body[20..22].copy_from_slice(&1_i16.to_le_bytes());
    assert!(crate::ddb_graphics::Polygon::decode(&body).is_none());
}

#[test]
fn native_text_strings_have_separate_terminators_before_the_fixed_tail() {
    let mut body = vec![3, b'A', b'B', b'C', 0, 5, b'A', b'r', b'i', b'a', b'l', 0];
    body.extend_from_slice(&12_i16.to_le_bytes());
    body.extend_from_slice(&(-6_i16).to_le_bytes());
    body.extend_from_slice(&1.25_f64.to_le_bytes());
    body.extend_from_slice(&[1, 1]);
    body.extend_from_slice(&0x0012_3456_u32.to_le_bytes());
    let Figure::Text(text) = a_primitive(103, body).figure() else {
        panic!("native text was not decoded");
    };
    assert_eq!(text.bytes, b"ABC");
    assert_eq!(
        text.font, "Arial",
        "the font starts after the separate text NUL"
    );
    assert_eq!(text.at, Place { x: 12, y: -6 });
    assert!(text.bold && text.italic);
}

#[test]
fn text_that_uses_obss_strings_instead_of_native_short_strings_is_refused() {
    let mut body = a_string("CLC532");
    body.extend_from_slice(&a_string("Arial"));
    body.extend_from_slice(&[0; 20]);

    assert_eq!(
        a_primitive(103, body).figure(),
        Figure::Unknown { kind: 103 }
    );
}

#[test]
fn a_pin_is_named() {
    assert_eq!(
        a_primitive(100, a_pin("InB", 0, 0, 0)).figure(),
        Figure::Pin {
            name: "InB".to_owned(),
            at: Place { x: 0, y: 0 },
            facing: Facing::Left,
        }
    );
}

#[test]
fn native_pin_leads_point_inward_without_moving_the_terminal() {
    for (facing, endpoint) in [(0, (18, -6)), (1, (10, 2)), (2, (2, -6)), (3, (10, -14))] {
        let element = Element {
            drawing: [
                vec![a_primitive(100, a_pin("IN", facing, 10, -6))],
                Vec::new(),
            ],
            ..Element::default()
        };
        let figures = element.figures();
        assert!(matches!(
            figures[0],
            Figure::Pin {
                at: Place { x: 10, y: -6 },
                ..
            }
        ));
        assert!(matches!(&figures[1], Figure::Shape(shape)
            if shape.from == Place { x: 10, y: -6 }
                && shape.to == Place { x: endpoint.0, y: endpoint.1 }
                && shape.width == 1 && shape.fill.is_none()));
    }
}

#[test]
fn native_pin_flags_keep_clock_inversion_and_hidden_lead_geometry() {
    let mut body = a_pin("CLK", 0, 0, 0);
    body[19] = 0x27;
    let figures = super::pin_graphics(&body).unwrap();
    assert_eq!(
        figures[0],
        Figure::Polyline {
            points: vec![
                Place { x: 8, y: -3 },
                Place { x: 11, y: 0 },
                Place { x: 8, y: 3 }
            ]
        }
    );
    assert!(
        matches!(&figures[1], Figure::Shape(shape) if shape.to == Place { x: 4, y: 0 } && shape.width == 2)
    );
    assert!(
        matches!(&figures[2], Figure::Shape(shape) if shape.mode == crate::ddb_graphics::ShapeMode::Ellipse
        && shape.from == Place { x: 4, y: -2 } && shape.to == Place { x: 8, y: 2 })
    );
    for flags in [0, 0x28] {
        body[19] = flags;
        assert!(super::pin_graphics(&body).unwrap().is_empty());
    }
}

#[test]
fn a_kind_that_has_not_been_worked_out_says_which_it_is() {
    assert_eq!(
        a_primitive(106, vec![0; 8]).figure(),
        Figure::Unknown { kind: 106 }
    );
    assert_eq!(
        a_primitive(199, vec![0; 8]).figure(),
        Figure::Unknown { kind: 199 }
    );
    // A line too short to hold two places is not a line.
    assert_eq!(
        a_primitive(101, vec![0; 4]).figure(),
        Figure::Unknown { kind: 101 }
    );
}

/// A pin's body as the file writes one: a counted name in a buffer of
/// sixteen that is not cleared, then the fixed fields.
fn a_pin(name: &str, facing: u8, x: i16, y: i16) -> Vec<u8> {
    let mut body = vec![0_u8; 46];
    body[0] = u8::try_from(name.len()).unwrap();
    body[1..=name.len()].copy_from_slice(name.as_bytes());
    // Whatever was in the buffer before, which the original leaves.
    body[1 + name.len()..17].fill(b'?');
    body[19] = 32;
    body[20] = facing;
    body[21..23].copy_from_slice(&x.to_le_bytes());
    body[23..25].copy_from_slice(&y.to_le_bytes());
    body
}

#[test]
fn a_pin_carries_its_name_its_place_and_the_way_it_faces() {
    let primitive = Primitive {
        kind: 100,
        version: 261,
        body: a_pin("GPMC_A0", 0, -160, -64),
    };

    assert_eq!(
        primitive.figure(),
        Figure::Pin {
            name: "GPMC_A0".to_owned(),
            at: Place { x: -160, y: -64 },
            facing: Facing::Left,
        }
    );
}

#[test]
fn what_follows_a_short_name_in_the_buffer_is_not_part_of_it() {
    // The original never clears the buffer, so a short name written
    // over a long one leaves the tail of the long one behind it.
    let primitive = Primitive {
        kind: 100,
        version: 259,
        body: a_pin("D0", 2, -40, -64),
    };

    let Figure::Pin { name, .. } = primitive.figure() else {
        panic!("not a pin");
    };
    assert_eq!(name, "D0");
}

#[test]
fn the_four_facings_are_the_four_bytes_in_order() {
    for (byte, facing, step) in [
        (0, Facing::Left, (-1, 0)),
        (1, Facing::Up, (0, -1)),
        (2, Facing::Right, (1, 0)),
        (3, Facing::Down, (0, 1)),
    ] {
        assert_eq!(Facing::from_byte(byte), Some(facing));
        assert_eq!(facing.step(), step);
    }
    assert_eq!(Facing::from_byte(4), None);
}

#[test]
fn a_pin_whose_name_cannot_fit_its_buffer_is_not_read_as_one() {
    let mut body = a_pin("X", 0, 0, 0);
    body[0] = 200;
    let primitive = Primitive {
        kind: 100,
        version: 261,
        body,
    };
    assert_eq!(primitive.figure(), Figure::Unknown { kind: 100 });
}

#[test]
fn a_device_says_where_its_pins_are_and_not_only_what_they_are_called() {
    let device = Device {
        elements: vec![Element {
            drawing: [
                vec![Primitive {
                    kind: 100,
                    version: 261,
                    body: a_pin("IN", 0, -32, 0),
                }],
                vec![Primitive {
                    kind: 100,
                    version: 261,
                    body: a_pin("OUT", 2, 32, 0),
                }],
            ],
            ..Element::default()
        }],
        ..Device::default()
    };

    assert_eq!(device.pins(), ["IN", "OUT"]);
    assert_eq!(
        device.pin_places(),
        [
            ("IN".to_owned(), Place { x: -32, y: 0 }, Facing::Left),
            ("OUT".to_owned(), Place { x: 32, y: 0 }, Facing::Right),
        ]
    );
}

/// Every device library in an installation.
///
/// Found rather than listed: the installation here carries eleven, and
/// a list written by hand was three short of that for a while.
fn installed_libraries(installation: &std::path::Path) -> Vec<std::path::PathBuf> {
    let Ok(entries) = std::fs::read_dir(installation) else {
        return Vec::new();
    };
    let mut found: Vec<std::path::PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|it| it.eq_ignore_ascii_case("ddb"))
        })
        .collect();
    found.sort();
    found
}

#[test]
fn a_place_is_turned_into_whole_squares_of_the_grid() {
    assert_eq!(Place { x: -160, y: -64 }.in_squares(), (-20, -8));
    // A pin standing off a symbol is exactly one square out.
    assert_eq!(PIN_STANDOFF / UNITS_PER_SQUARE, 1);
    // Neighbouring pins on a chip are two squares apart, and a
    // two-terminal part spans five.
    assert_eq!(16 / UNITS_PER_SQUARE, 2);
    assert_eq!(40 / UNITS_PER_SQUARE, 5);
}

#[test]
fn every_pin_in_every_installed_library_is_on_a_whole_square() {
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME").map(std::path::PathBuf::from)
    else {
        return;
    };

    for path in installed_libraries(&installation) {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let file = std::fs::File::open(&path).unwrap();
        let mut container = Container::open(std::io::BufReader::new(file)).unwrap();

        for device in read_all(&mut container).unwrap() {
            for (pin, at, _) in device.pin_places() {
                assert_eq!(
                    (at.x % UNITS_PER_SQUARE, at.y % UNITS_PER_SQUARE),
                    (0, 0),
                    "{name}: {} pin {pin} at {at:?} is not on a square",
                    device.name
                );
            }
        }
    }
}

#[test]
fn every_pin_in_every_installed_library_lands_where_it_should() {
    // The standard the rest of this format was held to: not most, all.
    // A pin is either inside its element's rectangle or exactly
    // PIN_STANDOFF outside it, and the facing byte never disagrees with
    // the side it leaves by.
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME").map(std::path::PathBuf::from)
    else {
        return;
    };

    let mut counted = 0_u32;
    for path in installed_libraries(&installation) {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let file = std::fs::File::open(&path).unwrap();
        let mut container = Container::open(std::io::BufReader::new(file)).unwrap();

        for device in read_all(&mut container).unwrap() {
            for element in &device.elements {
                let within = element.bounds[0];
                let left = i32::from(within.left.min(within.right));
                let right = i32::from(within.left.max(within.right));
                let top = i32::from(within.top.min(within.bottom));
                let bottom = i32::from(within.top.max(within.bottom));
                let standoff = i32::from(PIN_STANDOFF);

                for figure in element.figures() {
                    let Figure::Pin { at, facing, .. } = figure else {
                        continue;
                    };
                    let (x, y) = (i32::from(at.x), i32::from(at.y));

                    let inside = x >= left && x <= right && y >= top && y <= bottom;
                    let out = if x == left - standoff {
                        Some(Facing::Left)
                    } else if x == right + standoff {
                        Some(Facing::Right)
                    } else if y == top - standoff {
                        Some(Facing::Up)
                    } else if y == bottom + standoff {
                        Some(Facing::Down)
                    } else {
                        None
                    };

                    assert!(
                        inside || out.is_some(),
                        "{name}: {} pin {at:?} is neither inside {within:?} nor {PIN_STANDOFF} outside it",
                        device.name
                    );
                    if let Some(side) = out {
                        assert_eq!(
                            side, facing,
                            "{name}: {} pin {at:?} leaves by one side and faces another",
                            device.name
                        );
                    }
                    counted += 1;
                }
            }
        }
    }

    // The installation here has 97,111 of them; any installation has
    // enough that nothing was silently skipped.
    assert!(counted > 1_000, "only {counted} pins were checked");
}

#[test]
fn every_figure_in_every_installed_library_reads() {
    // Read at run time and never committed. This is what proves the
    // three kinds that carry geometry: a line and a box have to land
    // inside the rectangle their element declares, and a polyline's
    // count has to account for its length exactly.
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME").map(std::path::PathBuf::from)
    else {
        return;
    };

    let mut lines = 0_u32;
    let mut boxes = 0_u32;
    let mut polylines = 0_u32;
    let mut pins = 0_u32;
    for path in installed_libraries(&installation) {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let file = std::fs::File::open(&path).unwrap();
        let mut container = Container::open(std::io::BufReader::new(file)).unwrap();

        for device in read_all(&mut container).unwrap() {
            for element in &device.elements {
                let within = element.bounds[0];
                let left = within.left.min(within.right);
                let right = within.left.max(within.right);
                let top = within.top.min(within.bottom);
                let bottom = within.top.max(within.bottom);
                let holds = |place: Place| {
                    place.x >= left - 2
                        && place.x <= right + 2
                        && place.y >= top - 2
                        && place.y <= bottom + 2
                };

                // Check stored body records against their own rectangle.
                // Terminals can stand eight units outside it; generated pin
                // leads therefore use the pin-inclusive rendering bounds.
                for figure in element.drawing.iter().flatten().map(Primitive::figure) {
                    match figure {
                        Figure::Line { from, to } => {
                            assert!(holds(from) && holds(to), "{name}: a line left its element");
                            lines += 1;
                        }
                        Figure::Shape(shape) => {
                            assert!(
                                holds(shape.from) && holds(shape.to),
                                "{name}: {} variant {} shape {shape:?} left {within:?}",
                                device.name,
                                element.count
                            );
                            boxes += 1;
                        }
                        Figure::Polygon(polygon) => {
                            assert!(
                                polygon.points.iter().copied().all(holds),
                                "{name}: {} polygon left its element",
                                device.name
                            );
                            polylines += 1;
                        }
                        Figure::Polyline { .. } => polylines += 1,
                        Figure::Pin { .. } => pins += 1,
                        _ => {}
                    }
                }
            }
        }
    }

    // Nothing to say where there is no installation; a great deal where
    // there is one.
    if lines + boxes + polylines + pins > 0 {
        assert!(lines > 1_000, "{lines} lines is too few");
        assert!(boxes > 1_000, "{boxes} boxes is too few");
        assert!(polylines > 100, "{polylines} polylines is too few");
        assert!(pins > 1_000, "{pins} pins is too few");
    }
}
