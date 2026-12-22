use super::*;

/// An owned fixture with two pins and two independent pen strokes.
fn fixture() -> Vec<u8> {
    let mut bytes = HEADER.to_vec();
    bytes.extend([0; 14]);
    for (index, width) in [95, 12, 4, 5, 5, 31, 21, 114, 184].into_iter().enumerate() {
        let mut table = Vec::new();
        match index {
            3 => {
                for x in [0_i16, 40] {
                    table.extend(x.to_le_bytes());
                    table.extend(0_i16.to_le_bytes());
                    table.push(1);
                }
            }
            4 => {
                for (x, y, flag) in [(8_i16, 0_i16, 0), (0, 8, 1), (32, -8, 0)] {
                    table.extend(x.to_le_bytes());
                    table.extend(y.to_le_bytes());
                    table.push(flag);
                }
            }
            6 => {
                table.resize(21, 0);
                table[0] = 1;
                table[1..3].copy_from_slice(&32_i16.to_le_bytes());
                table[3..5].copy_from_slice(&16_i16.to_le_bytes());
                table[5] = 3;
                table[6..9].copy_from_slice(b"~Q~");
            }
            8 => {
                table.resize(184, 0);
                table[..2].copy_from_slice(&10000_u16.to_le_bytes());
                let name = b"B0/OWNED$A test gate";
                table[2] = u8::try_from(name.len()).unwrap();
                table[3..3 + name.len()].copy_from_slice(name);
                for offset in [0x92, 0x96, 0xab] {
                    table[offset..offset + 4].copy_from_slice(&1_u32.to_le_bytes());
                }
                table[0xaf] = 1;
                table[0xb0] = 2;
                table[0xb1] = 3;
            }
            _ => {}
        }
        bytes.extend(u32::try_from(table.len() / width).unwrap().to_le_bytes());
        bytes.extend(table);
    }
    bytes
}

#[test]
fn disk_offsets_preserve_pen_moves_pin_ordinals_and_label_alignment() {
    let definitions = decode(&fixture()).unwrap();
    assert_eq!(definitions[&10000].name, "OWNED");
    let drawing = definitions[&10000].drawing.as_ref().unwrap();
    assert_eq!(
        drawing.pins,
        [
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(5, 0))
        ]
    );
    assert_eq!(
        drawing.figures[..2],
        [
            Figure::Line {
                from: Place { x: 0, y: 0 },
                to: Place { x: 8, y: 0 }
            },
            Figure::Line {
                from: Place { x: 8, y: 8 },
                to: Place { x: 40, y: 0 }
            },
        ]
    );
    let Figure::Text(text) = &drawing.figures[2] else {
        panic!("text");
    };
    assert_eq!(text.formatted().unwrap().text, "Q");
    assert_eq!(
        text.formatted().unwrap().overbars[0],
        crate::ddb_graphics::TextRange { start: 0, end: 1 }
    );
    assert_eq!(text.at, Place { x: 30, y: 16 });
    assert_eq!(
        text.anchor(10.0, 6.0, crate::schematic_document::Rotation::None, false),
        Some((20.0, 13.0))
    );
    assert_eq!(
        text.anchor(10.0, 6.0, crate::schematic_document::Rotation::None, true),
        Some((-30.0, 13.0))
    );
}

#[test]
fn truncated_headers_and_tables_and_oversized_counts_are_refused() {
    let bytes = fixture();
    for end in 0..bytes.len() {
        assert!(decode(&bytes[..end]).is_err(), "truncated at {end}");
    }
    let mut corrupt = bytes;
    corrupt[HEADER.len() + 14..HEADER.len() + 18].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(decode(&corrupt).is_err());
}

#[test]
fn invalid_indices_and_non_grid_terminals_do_not_invent_geometry() {
    let original = fixture();
    let record_at = original.len() - 184;
    for offset in [0x92, 0x96, 0xab] {
        for index in [0_u32, u32::MAX] {
            let mut bytes = original.clone();
            bytes[record_at + offset..record_at + offset + 4].copy_from_slice(&index.to_le_bytes());
            assert!(decode(&bytes).unwrap()[&10000].drawing.is_none());
        }
    }
    let mut bytes = original;
    let terminals_at = HEADER.len() + 14 + 4 * 4;
    bytes[terminals_at] = 1;
    assert!(decode(&bytes).unwrap()[&10000].drawing.is_none());
}

#[test]
fn installed_catalogue_has_exact_gate_and_converter_geometry() {
    let Some(root) = std::env::var_os("TIARA_TINA_HOME") else {
        return;
    };
    let definitions = read(&std::path::PathBuf::from(root).join("clcf.cat")).unwrap();
    for (code, count) in [
        (10000, 3),
        (10500, 11),
        (1400, 10),
        (1401, 12),
        (1405, 13),
        (15000, 5),
    ] {
        let drawing = definitions[&code].drawing.as_ref().unwrap();
        assert_eq!(drawing.pins.len(), count, "{code}");
        assert!(
            drawing
                .figures
                .iter()
                .any(|figure| matches!(figure, Figure::Line { .. }))
        );
    }
    assert_eq!(definitions[&10000].name, "7400");
    assert_eq!(definitions[&10500].name, "7470");
    let resistor = definitions[&9].drawing.as_ref().unwrap();
    assert_eq!(resistor.pins[0].offset, Point::new(0, 0));
    assert_eq!(resistor.pins[1].offset, Point::new(5, 0));
    assert_eq!(
        resistor.figures[0],
        Figure::Line {
            from: Place { x: 0, y: 0 },
            to: Place { x: 8, y: 0 }
        }
    );
}
