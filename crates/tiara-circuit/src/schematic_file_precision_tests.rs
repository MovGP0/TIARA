use super::{
    Error, Point, Sheet, checked, circuit, component, decode, decode_container, named_wire,
    owned_ground_body, project_save_path, record, write,
};
type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn authored_stock_and_wire_coordinates_use_the_entire_signed_grid_range() -> TestResult {
    use crate::schematic_document::{Pin, Rotation, WireKind};
    let mut sheet = Sheet::default();
    let start = Point::new(-4096, 4095);
    let end = Point::new(4095, 4095);
    for (index, kind) in ["R", "C", "L", "IS", "VS", "IG", "VG"]
        .into_iter()
        .enumerate()
    {
        let id = sheet.place(kind, start.moved(i32::try_from(index)? * 8, 0));
        sheet.set_value(id, "1");
    }
    sheet.place_with_pins(
        "GND",
        end,
        Rotation::None,
        false,
        "",
        vec![Pin::new("0", Point::new(0, 0))],
    );
    sheet.draw_wire(start, end, WireKind::Wire);
    let bytes = checked::encode(sheet.document())?.0;
    let container = decode_container(&bytes)?;
    let all = &container.records;
    assert_eq!(
        all.iter().map(|r| r.tag).collect::<Vec<_>>(),
        [
            0x200, 0x20a, 0x20b, 0x20c, 0x20e, 0x20f, 0x210, 0x211, 0x203, 0x100, 0xff
        ]
    );
    assert_eq!(all[0].version, 0x18);
    assert!(all[1..9].iter().all(|r| r.version == 0x47));
    assert_eq!(all[9].version, 0x17);
    assert_eq!(&all[1].data[..4], &[0, 128, 248, 127]);
    assert_eq!(&all[8].data[..4], &[248, 127, 248, 127]);
    assert_eq!(&all[9].data[..8], &[0, 128, 248, 127, 248, 127, 248, 127]);
    assert_eq!(all[9].data[..8], all[9].data[10..18]);
    assert_eq!(checked::encode(&decode(&bytes)?)?.0, bytes);
    sheet.select_all();
    sheet.move_selection(1, 0);
    assert!(matches!(
        checked::encode(sheet.document()),
        Err(Error::NativeWriteUnsupported)
    ));
    Ok(())
}

#[test]
fn new_and_copied_stock_components_do_not_reuse_persisted_identifiers() -> TestResult {
    let mut sheet = Sheet::default();
    let removed = sheet.place("R", Point::new(0, 0));
    let kept = sheet.place("R", Point::new(2, 2));
    sheet.set_value(kept, "1k");
    sheet.select(removed, false);
    sheet.delete_selection();
    let original = checked::encode(sheet.document())?.0;
    // Reopening compacts the document IDs. The next free document ID now
    // equals the retained resistor's original internal identifier number.
    let mut reopened = Sheet::holding(decode(&original)?);
    let new_id = reopened.place("R", Point::new(10, 10));
    reopened.set_value(new_id, "2k");
    reopened.select(reopened.document().parts()[0].id, false);
    reopened.capture_selection()?;
    reopened.paste_selection_checked(Point::new(12, 12))?;
    let saved = checked::encode(reopened.document())?.0;
    let container = decode_container(&saved)?;
    let resistors = container
        .records
        .iter()
        .filter(|r| r.tag == 0x020a)
        .collect::<Vec<_>>();
    assert_eq!(resistors.len(), 3);
    assert_eq!(resistors[0], &decode_container(&original)?.records[1]);
    let mut identifiers = std::collections::BTreeSet::new();
    for resistor in resistors {
        let (_, body) = super::super::component_label(resistor.version, &resistor.data)
            .ok_or("Missing resistor label")?;
        let mut start = body + 6;
        let id = super::super::read_obss_string(&resistor.data, &mut start)?;
        assert!(id.starts_with("T_TIARA_"));
        assert!(
            identifiers.insert(id),
            "duplicate native component identifier"
        );
    }
    assert_eq!(checked::encode(reopened.document())?.0, saved);
    assert_eq!(checked::encode(&decode(&saved)?)?.0, saved);
    Ok(())
}

fn native_location(x: i16, y: i16) -> [u8; 4] {
    let [x_lo, x_hi] = x.to_le_bytes();
    let [y_lo, y_hi] = y.to_le_bytes();
    [x_lo, x_hi, y_lo, y_hi]
}

#[test]
fn rigid_translation_preserves_fractional_contacts_vertices_and_unknown_records() -> TestResult {
    let mut resistance = component()[8..].to_vec();
    resistance[..4].copy_from_slice(&native_location(33, -17));
    let mut ground = owned_ground_body();
    ground[..4].copy_from_slice(&native_location(65, -41));
    // The first short edge has two different native endpoints within the same grid square.
    let mut records = record(0x20a, 0x46, &resistance);
    records.extend(named_wire(
        0x17,
        &[(33, -17), (35, -17), (65, -17), (65, -41)],
        b"OUT",
        true,
    ));
    records.extend(record(0x203, 0x47, &ground));
    records.extend(record(0xf990, 1, &[0x09, 0x81, 0xcd]));
    records.extend(record(0xff, 0, &[]));
    for compressed in [false, true] {
        let source = circuit(&records, compressed);
        let mut sheet = Sheet::holding(decode(&source)?);
        assert_eq!(sheet.document().wires().len(), 2);
        sheet.select_all();
        sheet.move_selection(3, -1);
        let mut expected = decode_container(&source)?;
        let entries = &mut expected.records;
        entries[0].data[..4].copy_from_slice(&native_location(57, -25));
        entries[2].data[..4].copy_from_slice(&native_location(89, -49));
        for (offset, x, y) in [
            (0, 57, -25),
            (4, 89, -49),
            (10, 57, -25),
            (14, 59, -25),
            (18, 89, -25),
            (22, 89, -49),
        ] {
            entries[1].data[offset..offset + 4].copy_from_slice(&native_location(x, y));
        }
        let path = project_save_path("fractional");
        write(&path, &mut sheet)?;
        let persisted = std::fs::read(&path)?;
        assert_eq!(decode_container(&persisted)?.records, expected.records);
        assert_eq!(checked::encode(&decode(&persisted)?)?.0, persisted);
        assert!(!sheet.is_modified());
        sheet.move_selection(-3, 1);
        write(&path, &mut sheet)?;
        assert_eq!(
            decode_container(&std::fs::read(&path)?)?.records,
            decode_container(&source)?.records
        );
        std::fs::remove_file(path)?;
    }
    Ok(())
}

#[test]
fn partial_edits_cannot_discard_hidden_native_edges() -> TestResult {
    let mut records = named_wire(0x17, &[(8, 8), (9, 8), (24, 8), (24, 32)], b"", false);
    records.extend(record(0xff, 0, &[]));
    let source = circuit(&records, false);
    let mut sheet = Sheet::holding(decode(&source)?);
    let id = sheet.document().wires()[1].id;
    sheet.select(id, false);
    assert!(sheet.capture_selection().is_err());
    sheet.move_selection(2, 0);
    assert!(matches!(
        checked::encode(sheet.document()),
        Err(Error::NativeWriteUnsupported)
    ));
    sheet.undo();
    assert_eq!(checked::encode(sheet.document())?.0, source);
    Ok(())
}

#[test]
fn crossing_zero_or_exceeding_native_limits_keeps_the_file_and_checkpoint() -> TestResult {
    for (x, dx) in [(1, -1), (-1, 1), (i16::MAX, 1), (i16::MIN, -1)] {
        let mut ground = owned_ground_body();
        ground[..4].copy_from_slice(&native_location(x, 0));
        let mut records = record(0x203, 0x47, &ground);
        records.extend(record(0xff, 0, &[]));
        let source = circuit(&records, false);
        let path = project_save_path("fractional-refusal");
        let mut sheet = Sheet::holding(decode(&source)?);
        write(&path, &mut sheet)?;
        sheet.select_all();
        sheet.move_selection(dx, 0);
        assert_eq!(write(&path, &mut sheet), Err(Error::NativeWriteUnsupported));
        assert!(sheet.is_modified());
        assert_eq!(std::fs::read(&path)?, source);
        std::fs::remove_file(path)?;
    }
    Ok(())
}
