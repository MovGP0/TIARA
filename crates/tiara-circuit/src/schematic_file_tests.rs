use std::io::Write;
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::ZlibEncoder;

use super::{
    EXTENSION, Error, NativeRecord, WIRE_RECORD_TAG, checked, decode, decode_container,
    encode_wire_from_template, read, read_i16, with_extension, write,
};
use crate::schematic_document::{Point, Sheet, WireKind};

#[path = "schematic_file_bom_tests.rs"]
mod bom;
#[path = "schematic_file_macro_tests.rs"]
mod native_macro;
#[path = "schematic_caption_tests.rs"]
mod schematic_caption_tests;
#[path = "schematic_file_clipboard_tests.rs"]
mod schematic_file_clipboard_tests;
#[path = "schematic_file_marker_tests.rs"]
mod schematic_file_marker_tests;
#[path = "schematic_file_operating_point_tests.rs"]
mod schematic_file_operating_point_tests;
#[path = "schematic_file_passive_tests.rs"]
mod schematic_file_passive_tests;
#[path = "schematic_file_picture_tests.rs"]
mod schematic_file_picture_tests;
#[path = "schematic_file_precision_tests.rs"]
mod schematic_file_precision_tests;
#[path = "schematic_file_source_tests.rs"]
mod schematic_file_source_tests;
#[path = "schematic_file_text_tests.rs"]
mod schematic_file_text_tests;
#[path = "schematic_file_transient_tests.rs"]
mod schematic_file_transient_tests;

fn record(tag: u16, version: u16, data: &[u8]) -> Vec<u8> {
    let mut record = Vec::new();
    record.extend_from_slice(&tag.to_le_bytes());
    record.extend_from_slice(&version.to_le_bytes());
    record.extend_from_slice(&u32::try_from(data.len()).unwrap().to_le_bytes());
    record.extend_from_slice(data);
    record
}

fn obss_string(value: &str) -> Vec<u8> {
    let mut encoded = value.as_bytes().to_vec();
    encoded.push(0);
    let mut stored = vec![u8::try_from(encoded.len()).unwrap()];
    stored.extend(encoded);
    stored
}

fn owned_ground_body() -> Vec<u8> {
    let mut body = vec![0; 10];
    body[..2].copy_from_slice(&32_i16.to_le_bytes());
    body[2..4].copy_from_slice(&40_i16.to_le_bytes());
    body.extend(obss_string("TIARA_OWNED_GROUND_ID"));
    body.extend(b"owned opaque ground metadata");
    body
}

#[test]
fn ground_common_metadata_is_not_a_caption_or_a_recovered_transform() {
    let mut body = owned_ground_body();
    body[8] = 5;
    body[9] = 1;
    let mut records = record(0x203, 0x46, &body);
    records.extend(record(0xff, 0, &[]));
    let document = decode(&circuit(&records, false)).unwrap();
    let ground = &document.parts()[0];
    assert_eq!(ground.kind, "GND");
    assert!(ground.label.is_empty());
    assert_eq!(ground.rotation, crate::schematic_document::Rotation::None);
    assert!(!ground.mirrored);
}

#[test]
fn tsc_compression_changes_only_the_storage_bit_and_payload_encoding()
-> Result<(), Box<dyn std::error::Error>> {
    use super::TscCompression::{Raw, Zlib};

    let mut records = component();
    records.extend(record(0x7111, 0x55, b"opaque device data"));
    records.extend(record(0xff, 0, &[]));
    let mut original = decode_container(&circuit(&records, false))?;
    let descriptor = original.descriptor.as_mut().ok_or("missing descriptor")?;
    descriptor.flags = 0x4200;
    descriptor.fields.extend(b"extra metadata");
    let raw = super::encode_container(&original)?;
    let document = decode(&raw)?;
    let compressed = checked::encode_as(&document, Zlib)?.0;
    let saved = decode_container(&compressed)?;
    assert_eq!(saved.records, original.records);
    assert_eq!(saved.descriptor.ok_or("missing descriptor")?.flags, 0x4201);
    let reopened = decode(&compressed)?;
    assert_eq!(reopened.parts()[0].label, "R7");
    assert_eq!(checked::encode_as(&reopened, Zlib)?.0, compressed);
    assert_eq!(checked::encode_as(&reopened, Raw)?.0, raw);
    assert_eq!(checked::encode(&document)?.0, raw);
    Ok(())
}

#[test]
fn newly_authored_tsc_starts_with_a_native_circuit_header() -> Result<(), Box<dyn std::error::Error>>
{
    let bytes = checked::encode(Sheet::default().document())?.0;
    let container = decode_container(&bytes)?;
    let [header, end] = &container.records[..] else {
        return Err("Missing the native header or end record".into());
    };
    assert_eq!((header.tag, header.version), (0x0200, 0x18));
    let header_data = b"\x0a$Circuit$\0\0\0\xff\xff\0\0\0\0\0\0\0\0\0\0\0\0\0\0\xf0\xbf\x01\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";
    assert_eq!(header.data, header_data);
    assert!(!super::header::read(header)?.variations);
    assert_eq!(end.tag, super::END_RECORD_TAG);
    assert_eq!(checked::encode(&decode(&bytes)?)?.0, bytes);
    Ok(())
}

#[test]
fn newly_saved_ground_records_use_the_captionless_header_and_unique_ids()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::schematic_document::{Pin, Rotation};

    let mut sheet = Sheet::default();
    for at in [Point::new(-1, 4), Point::new(8, 13)] {
        sheet.place_with_pins(
            "GND",
            at,
            Rotation::None,
            false,
            "",
            vec![Pin::new("0", Point::new(0, 0))],
        );
    }
    let saved = checked::encode(sheet.document())?.0;
    assert_eq!(checked::encode(sheet.document())?.0, saved);
    let container = decode_container(&saved)?;
    let [_, first, second, _] = &container.records[..] else {
        return Err("Missing the two generated Ground records".into());
    };
    let mut original_ids = Vec::new();
    for (ground, (x, y)) in [(first, (-8, 32)), (second, (64, 104))] {
        assert_eq!((ground.tag, ground.version), (0x0203, 0x47));
        assert_eq!(read_i16(&ground.data, 0), Some(x));
        assert_eq!(read_i16(&ground.data, 2), Some(y));
        assert_eq!(&ground.data[4..10], &[0, 0, 1, 0, 0, 0]);
        let mut at = 10;
        original_ids.push(super::read_obss_string(&ground.data, &mut at)?);
        assert_eq!(
            super::read_obss_string(&ground.data, &mut at)?,
            "NOPCB (GND)"
        );
        let metadata = &ground.data[at..];
        assert_eq!(metadata.len(), 59);
        let nonzero: Vec<_> = metadata
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, byte)| *byte != 0)
            .collect();
        assert_eq!(
            nonzero,
            [(2, 255), (3, 255), (13, 1), (17, 255), (43, 1), (51, 1)]
        );
    }
    assert!(
        original_ids
            .iter()
            .all(|id| id.starts_with("T_") && id.len() == 32)
    );
    assert_ne!(original_ids[0], original_ids[1]);

    let mut reopened = Sheet::holding(decode(&saved)?);
    assert_eq!(checked::encode(reopened.document())?.0, saved);
    reopened.select(reopened.document().parts()[0].id, false);
    reopened.capture_selection()?;
    reopened.paste_selection_checked(Point::new(10, 4))?;
    let pasted = decode_container(&checked::encode(reopened.document())?.0)?;
    assert_eq!(pasted.records[..3], container.records[..3]);
    let mut at = 10;
    let copy_id = super::read_obss_string(&pasted.records[3].data, &mut at)?;
    assert!(copy_id.starts_with("T_"));
    assert!(!original_ids.contains(&copy_id));
    Ok(())
}

#[test]
fn ground_rename_rotate_and_mirror_cannot_overwrite_opaque_metadata() {
    let mut records = record(0x203, 0x46, &owned_ground_body());
    records.extend(record(0xff, 0, &[]));
    let source = circuit(&records, false);
    let mut accepted = Vec::new();
    for action in 0..3 {
        let mut sheet = Sheet::holding(decode(&source).unwrap());
        let id = sheet.document().parts()[0].id;
        sheet.select(id, false);
        match action {
            0 => {
                sheet.rename(id, "GND1");
            }
            1 => sheet.rotate_selection(true),
            _ => sheet.mirror_selection(),
        }
        if super::validate_write(&sheet).is_ok() {
            accepted.push(action);
        }
    }
    assert!(
        accepted.is_empty(),
        "unsafe Ground edits accepted: {accepted:?}"
    );
}

#[test]
fn an_actual_ground_position_edit_keeps_every_other_byte_and_failed_edits_keep_the_file() {
    let input = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc");
    let source = std::fs::read(&input).unwrap();
    let original = decode_container(&source)
        .unwrap()
        .records
        .into_iter()
        .find(|record| record.tag == 0x203)
        .unwrap();
    assert_eq!(original.version, 0x44);
    assert_eq!(original.data.len(), 91);
    let mut sheet = Sheet::holding(decode(&source).unwrap());
    let ground = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.kind == "GND")
        .unwrap();
    let id = ground.id;
    assert!(ground.label.is_empty());
    sheet.select(id, false);
    sheet.move_selection(1, 2);
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.temp/native-ground-contract");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(format!("{}.tsc", std::process::id()));
    write(&path, &mut sheet).unwrap();
    let saved = std::fs::read(&path).unwrap();
    let changed = decode_container(&saved)
        .unwrap()
        .records
        .into_iter()
        .find(|record| record.tag == 0x203)
        .unwrap();
    assert_eq!(changed.version, original.version);
    assert_eq!(changed.data.len(), original.data.len());
    assert_eq!(&changed.data[..4], &[160, 0, 208, 0]);
    assert_eq!(&changed.data[4..], &original.data[4..]);
    for action in 0..4 {
        let mut candidate = sheet.clone();
        match action {
            0 => {
                candidate.rename(id, "GND1");
            }
            1 => candidate.rotate_selection(true),
            2 => candidate.mirror_selection(),
            _ => candidate.set_value(id, "2k"),
        }
        assert_eq!(
            write(&path, &mut candidate),
            Err(Error::NativeGroundEditUnsupported)
        );
        assert!(candidate.is_modified());
        assert_eq!(std::fs::read(&path).unwrap(), saved);
    }
    assert_eq!(std::fs::read(input).unwrap(), source);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn legacy_ground_identity_bytes_do_not_become_caption_counts() {
    for relative in ["analog/settings-19.tsc", "analog/legacy-34-c2.tsc"] {
        let input = Path::new(env!("TIARA_TEST_FIXTURES"))
            .to_path_buf()
            .join(relative);
        let source = std::fs::read(input).unwrap();
        let container = decode_container(&source).unwrap();
        let expected = container
            .records
            .iter()
            .filter(|record| record.tag == 0x203)
            .count();
        assert!(expected > 0);
        assert!(
            container
                .records
                .iter()
                .any(|record| record.tag == 0x203 && record.version == 0x34 && record.data[9] != 0)
        );
        let document = decode(&source).unwrap();
        let ground = document
            .parts()
            .iter()
            .filter(|part| document.native_component_class(part.id) == Some(0x203))
            .collect::<Vec<_>>();
        assert_eq!(ground.len(), expected);
        assert!(ground.iter().all(|part| part.label.is_empty()
            && part.rotation == crate::schematic_document::Rotation::None
            && !part.mirrored));
        assert_eq!(super::encode(&document).unwrap(), source);
        super::validate_write(&Sheet::holding(document)).unwrap();
    }
}

#[test]
fn native_macro_pin_pose_is_independent_of_caption_and_survives_edit()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::schematic_document::Rotation;
    let mut data = vec![0; 13];
    data[8] = 2;
    super::replace_component_label(0x46, &mut data, "VCC")?;
    let pose = data.len();
    data.extend([1, 1, 1, 0, 0, 0, 0xa5, 0x7f]);
    let mut records = record(0x23b, 0x46, &data);
    records.extend(record(0x204, 0x46, &data));
    records.extend(record(0x7111, 0x55, b"opaque"));
    records.extend(record(0xff, 0, &[]));
    let source = circuit(&records, true);
    let mut sheet = Sheet::holding(decode(&source)?);
    let pin = &sheet.document().parts()[0];
    assert_eq!(pin.rotation, Rotation::ThreeQuarters);
    assert!(pin.mirrored);
    assert_eq!(pin.pin_places()[0].1, pin.at);
    assert_eq!(sheet.document().macro_ports(), [(pin.id, "VCC".into())]);
    assert_eq!(checked::encode(sheet.document())?.0, source);
    sheet.select(pin.id, false);
    sheet.rotate_selection(true);
    sheet.mirror_selection();
    let saved = decode_container(&checked::encode(sheet.document())?.0)?;
    data[pose..pose + 2].copy_from_slice(&[0, 0]);
    assert_eq!(saved.records[0].data, data);
    assert_eq!(saved.records[1..], decode_container(&source)?.records[1..]);
    Ok(())
}

#[test]
fn native_macro_pin_rejects_unverified_ports_instead_of_omitting_them()
-> Result<(), Box<dyn std::error::Error>> {
    for (tag, x, pose) in [
        (0x297, 0, [0, 0]),
        (0x23b, 1, [1, 0]),
        (0x23b, 0, [4, 0]),
        (0x23b, 0, [0, 2]),
    ] {
        let mut data = vec![0; 13];
        data[0] = x;
        super::replace_component_label(0x46, &mut data, "Port")?;
        data.extend(pose);
        let mut records = record(tag, 0x46, &data);
        records.extend(record(0xff, 0, &[]));
        assert!(super::read_macro_source(&circuit(&records, false)).is_err());
    }
    Ok(())
}

#[test]
fn native_basic_record_kinds_match_the_registered_component_classes() {
    for (tag, kind) in [
        (0x203, "GND"),
        (0x205, "Output"),
        (0x206, "Voltmeter"),
        (0x207, "Ammeter"),
        (0x208, "PowerMeter"),
        (0x209, "ImpedanceMeter"),
        (0x20a, "R"),
        (0x20b, "C"),
        (0x20c, "L"),
        (0x20d, "CoupledInductors"),
        (0x20e, "IS"),
        (0x20f, "VS"),
        (0x210, "IG"),
        (0x211, "VG"),
    ] {
        assert_eq!(super::component_kind(tag, ""), kind, "tag {tag:#x}");
    }
}

#[test]
fn a_changed_native_wire_keeps_the_template_tail() {
    let mut template_data = vec![0; 18];
    template_data[8..10].copy_from_slice(&2_u16.to_le_bytes());
    template_data.extend_from_slice(&[0xAA, 0xBB]);
    let template = NativeRecord {
        tag: WIRE_RECORD_TAG,
        version: 0x17,
        data: template_data,
    };
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(2, 3), Point::new(7, 3), WireKind::Wire);
    let wire = &sheet.document().wires()[0];

    let encoded = encode_wire_from_template(&template, wire).unwrap();

    assert_eq!(encoded.tag, WIRE_RECORD_TAG);
    assert_eq!(encoded.version, template.version);
    assert_eq!(&encoded.data[18..], &[0xAA, 0xBB]);
    assert_eq!(&encoded.data[8..10], &2_u16.to_le_bytes());
}

#[test]
fn a_fine_native_wire_is_retained_until_an_unrepresentable_movement_is_requested() {
    let mut data = vec![0; 18];
    data[..2].copy_from_slice(&1_i16.to_le_bytes());
    data[4..6].copy_from_slice(&33_i16.to_le_bytes());
    data[8..10].copy_from_slice(&2_u16.to_le_bytes());
    data[10..12].copy_from_slice(&1_i16.to_le_bytes());
    data[14..16].copy_from_slice(&33_i16.to_le_bytes());
    let mut records = record(0x100, 0x17, &data);
    records.extend(record(0xff, 0, &[]));
    let source = circuit(&records, false);
    let mut sheet = Sheet::holding(decode(&source).unwrap());
    assert_eq!(super::encode(sheet.document()).unwrap(), source);
    assert_eq!(
        super::off_grid_wires(sheet.document()).unwrap(),
        std::collections::BTreeSet::from([sheet.document().wires()[0].id.number()])
    );
    sheet.select(sheet.document().wires()[0].id, false);
    // Raw 1 shifted one cell left becomes -7, which projects to 0 rather than -1.
    sheet.move_selection(-1, 0);
    assert!(matches!(
        super::validate_write(&sheet),
        Err(Error::NativeWriteUnsupported)
    ));
}

#[test]
fn clipboard_transfer_preserves_fine_wire_coordinates_across_zero()
-> Result<(), Box<dyn std::error::Error>> {
    let mut data = vec![0; 18];
    for (offset, x) in [(0, 1_i16), (4, 33_i16), (10, 1_i16), (14, 33_i16)] {
        data[offset..offset + 2].copy_from_slice(&x.to_le_bytes());
    }
    data[8..10].copy_from_slice(&2_u16.to_le_bytes());
    data.extend_from_slice(&[0xAA, 0xBB]);
    let mut records = record(0x100, 0x17, &data);
    records.extend(record(0xff, 0, &[]));
    let source = circuit(&records, false);
    let mut sheet = Sheet::holding(decode(&source)?);
    sheet.select(sheet.document().wires()[0].id, false);
    sheet.capture_selection()?;
    sheet.paste_selection_checked(Point::new(-1, 3))?;
    let saved = checked::encode(sheet.document())?.0;
    let container = decode_container(&saved)?;
    let transferred = container
        .records
        .iter()
        .filter(|record| record.tag == WIRE_RECORD_TAG)
        .nth(1)
        .ok_or("Missing pasted wire")?;
    assert_eq!(read_i16(&transferred.data, 10), Some(-7));
    assert_eq!(read_i16(&transferred.data, 14), Some(25));
    assert_eq!(read_i16(&transferred.data, 12), Some(24));
    assert_eq!(&transferred.data[18..], &[0xAA, 0xBB]);
    let reopened = decode(&saved)?;
    assert_eq!(reopened.wires()[1].from, Point::new(0, 3));
    assert_eq!(reopened.wires()[1].to, Point::new(3, 3));
    Ok(())
}

#[test]
fn native_wire_ids_read_the_versioned_fields_and_keep_the_original_bytes()
-> Result<(), Box<dyn std::error::Error>> {
    for version in 0x13..=0x18 {
        let mut records = named_wire(version, &[(8, 8), (24, 8), (24, 32)], b"V\x80", true);
        records.extend(record(0xff, 0, &[]));
        let bytes = circuit(&records, false);
        let document = decode(&bytes)?;
        let [first, second] = document.wires() else {
            return Err("Expected two segments".into());
        };
        let id = first.identifier.as_ref().ok_or("Missing wire ID")?;
        assert_eq!(id.name, "V€");
        assert!(id.visible);
        assert_eq!(id.group, first.id);
        assert_eq!(second.identifier.as_ref(), Some(id));
        assert_eq!(checked::encode(&document)?.0, bytes);
    }
    Ok(())
}

#[test]
fn native_bus_flags_are_independent_of_show_id_and_preserved_on_edit()
-> Result<(), Box<dyn std::error::Error>> {
    for version in [0x16, 0x17] {
        let mut records = named_wire(version, &[(8, 8), (24, 8)], b"Q[0-3]", false);
        let flag = records.len() - if version == 0x16 { 2 } else { 4 };
        records[flag] = 1;
        records.extend(named_wire(version, &[(24, 8), (24, 32)], b"Q0", true));
        records.extend(record(0xff, 0, &[]));
        let source = circuit(&records, false);
        let mut sheet = Sheet::holding(decode(&source)?);
        let [bus, tap] = sheet.document().wires() else {
            return Err("Missing wires".into());
        };
        assert_eq!(bus.kind, WireKind::Bus);
        assert_eq!(tap.kind, WireKind::Wire);
        assert!(!bus.identifier.as_ref().unwrap().visible);
        assert!(tap.identifier.as_ref().unwrap().visible);
        assert_eq!(checked::encode(sheet.document())?.0, source);
        sheet.select(bus.id, false);
        sheet.move_selection(1, 0);
        let doc = decode(&checked::encode(sheet.document())?.0)?;
        assert_eq!(doc.wires()[0].kind, WireKind::Bus);
        assert_eq!(doc.wires()[0].from, Point::new(2, 1));
    }
    Ok(())
}

#[test]
fn a_new_bus_touching_an_unnamed_bend_does_not_create_a_tap_on_reopen()
-> Result<(), Box<dyn std::error::Error>> {
    let mut records = named_wire(0x17, &[(8, 8), (24, 8), (24, 32)], b"", false);
    records.extend(record(0xff, 0, &[]));
    let mut sheet = Sheet::holding(decode(&circuit(&records, false))?);
    sheet.draw_wire(Point::new(3, 1), Point::new(7, 1), WireKind::Bus);
    let reopened = decode(&checked::encode(sheet.document())?.0)?;
    for doc in [sheet.document(), &reopened] {
        assert_eq!(doc.wires()[2].kind, WireKind::Bus);
        assert!(doc.wires().iter().all(|w| w.named_identifier().is_none()));
        let ends: Vec<_> = crate::netlist::scalar_wire_endpoints(doc.wires())
            .map(|(_, at)| at)
            .collect();
        assert_eq!(ends, [Point::new(1, 1), Point::new(3, 4)]);
    }
    Ok(())
}

#[test]
fn newly_saved_native_wires_get_unique_internal_ids_without_changing_labels()
-> Result<(), Box<dyn std::error::Error>> {
    let existing_id = "T_000000000000000120000101000000";
    let ground_id = "T_000000000000000220000101000000";
    let mut records = named_wire_with_internal_id(
        0x17,
        &[(8, 8), (24, 8), (24, 32)],
        existing_id,
        b"OUT",
        true,
    );
    let mut ground = vec![0; 10];
    ground.extend(obss_string(ground_id));
    records.extend(record(0x0203, 0x47, &ground));
    records.extend(record(0xff, 0, &[]));
    let source = circuit(&records, false);
    let before = decode_container(&source)?;
    let mut sheet = Sheet::holding(decode(&source)?);
    sheet.draw_wire(Point::new(1, 6), Point::new(3, 6), WireKind::Wire);
    sheet.draw_wire(Point::new(1, 7), Point::new(3, 7), WireKind::Wire);

    let saved = checked::encode(sheet.document())?.0;
    assert_eq!(checked::encode(sheet.document())?.0, saved);
    let reopened = decode(&saved)?;
    assert_eq!(checked::encode(&reopened)?.0, saved);
    let after = decode_container(&saved)?;
    assert_eq!(&after.records[..2], &before.records[..2]);
    let [first, second] = &after.records[2..4] else {
        return Err("Expected two new wire records".into());
    };
    assert_eq!(
        native_wire_internal_id(first),
        b"T_000000000000000320000101000000"
    );
    assert_eq!(
        native_wire_internal_id(second),
        b"T_000000000000000420000101000000"
    );
    let wires = reopened.wires();
    assert_eq!(
        wires[0]
            .identifier
            .as_ref()
            .map(|id| (id.name.as_str(), id.visible)),
        Some(("OUT", true))
    );
    assert_eq!(wires[0].identifier, wires[1].identifier);
    assert!(wires[2..].iter().all(|wire| wire.identifier.is_none()));
    Ok(())
}

#[test]
fn splitting_an_existing_wire_record_does_not_duplicate_its_internal_id()
-> Result<(), Box<dyn std::error::Error>> {
    let mut records = named_wire(0x17, &[(8, 8), (24, 8), (24, 32), (40, 32)], b"OUT", true);
    records.extend(record(0xff, 0, &[]));
    let mut sheet = Sheet::holding(decode(&circuit(&records, false))?);
    sheet.select(sheet.document().wires()[1].id, false);
    sheet.delete_selection();
    let saved = checked::encode(sheet.document())?.0;
    let container = decode_container(&saved)?;
    assert_eq!(native_wire_internal_id(&container.records[0]), b"text");
    assert_eq!(
        native_wire_internal_id(&container.records[1]),
        b"T_000000000000000120000101000000"
    );
    let reopened = decode(&saved)?;
    assert_eq!(reopened.wires().len(), 2);
    assert!(reopened.wires().iter().all(|wire| {
        wire.identifier
            .as_ref()
            .is_some_and(|id| id.name == "OUT" && id.visible)
    }));
    Ok(())
}

#[test]
fn native_save_splits_new_junctions_at_corner_and_straight_vertices()
-> Result<(), Box<dyn std::error::Error>> {
    let points = [(8, 8), (24, 8), (24, 16), (24, 16), (24, 32)];
    let mut records = named_wire(0x17, &points, b"OUT", true);
    records.extend(record(0xff, 0, &[]));
    let mut sheet = Sheet::holding(decode(&circuit(&records, false))?);
    for (from, to) in [
        (Point::new(3, 1), Point::new(5, 1)),
        (Point::new(3, 2), Point::new(5, 2)),
        (Point::new(1, 3), Point::new(5, 3)),
    ] {
        sheet.draw_wire(from, to, WireKind::Wire);
    }

    let saved = checked::encode(sheet.document())?.0;
    let stored = decode_container(&saved)?;
    let junction_path = &stored.records[..3];
    let expected_points: [&[(i16, i16)]; 3] = [&points[..2], &points[1..3], &points[2..]];
    for (wire, expected) in junction_path.iter().zip(expected_points) {
        let count = usize::from(super::read_u16(&wire.data, 8).ok_or("Missing point count")?);
        assert_eq!(count, expected.len());
        for (index, &(x, y)) in expected.iter().enumerate() {
            assert_eq!(read_i16(&wire.data, 10 + index * 4), Some(x));
            assert_eq!(read_i16(&wire.data, 12 + index * 4), Some(y));
        }
        assert_eq!(super::wire_ids::read(wire), Some(("OUT".into(), true)));
    }
    let wire_ids: std::collections::BTreeSet<_> = stored
        .records
        .iter()
        .filter(|wire| wire.tag == WIRE_RECORD_TAG)
        .map(native_wire_internal_id)
        .collect();
    assert_eq!(wire_ids.len(), 6);
    assert!(wire_ids.contains(b"text".as_slice()));
    assert!(wire_ids.iter().all(|id| !id.is_empty()));
    let reopened = decode(&saved)?;
    let nets = crate::netlist::wire_nets(reopened.wires());
    assert_eq!(nets.len(), 2);
    assert!(nets.iter().any(|net| net.holds(Point::new(5, 1))
        && net.holds(Point::new(5, 2))
        && net.holds(Point::new(3, 4))));
    assert!(
        nets.iter()
            .any(|net| net.holds(Point::new(1, 3)) && net.holds(Point::new(5, 3)))
    );
    assert_eq!(checked::encode(&reopened)?.0, saved);
    Ok(())
}

#[test]
fn unrelated_native_edits_preserve_existing_polylines_and_exact_contacts()
-> Result<(), Box<dyn std::error::Error>> {
    let mut records = named_wire(0x17, &[(9, 8), (25, 8), (25, 32)], b"OUT", true);
    records.extend(named_wire(0x17, &[(25, 8), (40, 8)], b"", false));
    records.extend(record(0xff, 0, &[]));
    let source = circuit(&records, false);
    let before = decode_container(&source)?;
    let mut sheet = Sheet::holding(decode(&source)?);
    // The branch snaps to the same editor cell but misses the native vertex.
    sheet.draw_wire(Point::new(3, 1), Point::new(3, -1), WireKind::Wire);
    let saved = checked::encode(sheet.document())?.0;
    let after = decode_container(&saved)?;
    assert_eq!(&after.records[..2], &before.records[..2]);
    assert_eq!(after.records.len(), 4);
    Ok(())
}

#[test]
fn native_crossing_toggle_round_trips_labels_and_topology_with_undo_and_redo()
-> Result<(), Box<dyn std::error::Error>> {
    let mut records =
        named_wire_with_internal_id(0x17, &[(8, 24), (40, 24)], "horizontal", b"H", true);
    records.extend(named_wire_with_internal_id(
        0x17,
        &[(24, 40), (24, 8)],
        "vertical",
        b"V",
        false,
    ));
    records.extend(record(0xff, 0, &[]));
    let mut sheet = Sheet::holding(decode(&circuit(&records, false))?);
    let at = Point::new(3, 3);
    let count_nets = |sheet: &Sheet| crate::netlist::wire_nets(sheet.document().wires()).len();
    assert_eq!(count_nets(&sheet), 2);
    assert!(sheet.toggle_wire_crossing(at)?);
    assert_eq!(count_nets(&sheet), 1);
    sheet.undo();
    assert_eq!(count_nets(&sheet), 2);
    sheet.redo();
    assert_eq!(count_nets(&sheet), 1);

    let joined = checked::encode(sheet.document())?.0;
    let mut reopened = Sheet::holding(decode(&joined)?);
    assert_eq!(count_nets(&reopened), 1);
    assert_eq!(reopened.document().wires().len(), 4);
    assert!(reopened.toggle_wire_crossing(at)?);
    let separate = checked::encode(reopened.document())?.0;
    reopened = Sheet::holding(decode(&separate)?);
    assert_eq!(count_nets(&reopened), 2);
    let labels: Vec<_> = reopened
        .document()
        .wires()
        .iter()
        .filter_map(|wire| wire.identifier.as_ref())
        .map(|id| (id.name.as_str(), id.visible))
        .collect();
    assert_eq!(labels, [("H", true), ("V", false)]);
    Ok(())
}

#[test]
fn native_crossing_toggle_leaves_tees_and_fractional_wires_intact()
-> Result<(), Box<dyn std::error::Error>> {
    let mut records = named_wire(0x17, &[(8, 25), (40, 25)], b"", false);
    records.extend(named_wire(0x17, &[(24, 8), (24, 40)], b"", false));
    records.extend(record(0xff, 0, &[]));
    let source = circuit(&records, false);
    let mut sheet = Sheet::holding(decode(&source)?);
    assert!(matches!(
        sheet.toggle_wire_crossing(Point::new(3, 3)),
        Err(Error::NativeWriteUnsupported)
    ));
    assert_eq!(checked::encode(sheet.document())?.0, source);

    let mut tee = Sheet::default();
    let at = Point::new(3, 3);
    tee.draw_wire(Point::new(1, 3), at, WireKind::Wire);
    tee.draw_wire(at, Point::new(6, 3), WireKind::Wire);
    tee.draw_wire(at, Point::new(3, 6), WireKind::Wire);
    assert!(!tee.toggle_wire_crossing(at)?);
    assert_eq!(tee.document().wires().len(), 3);
    Ok(())
}

#[test]
fn native_wire_id_paste_keeps_or_renames_whole_polylines_and_can_be_undone()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::schematic_document::PasteLabels;

    let mut records = named_wire(0x17, &[(8, 8), (24, 8), (24, 32)], b"OUT", true);
    records.extend(named_wire(0x17, &[(32, 8), (48, 8)], b"Wire_1", false));
    records.extend(record(0xff, 0, &[]));
    let mut source = Sheet::holding(decode(&circuit(&records, false))?);
    source.select_all();
    source.capture_selection()?;

    let mut lower_case = named_wire(0x17, &[(8, 8), (32, 8)], b"out", false);
    lower_case.extend(record(0xff, 0, &[]));
    let lower_case = decode(&circuit(&lower_case, false))?;
    assert!(
        source
            .clipboard()
            .duplicate_wire_ids(&lower_case)
            .is_empty()
    );

    let mut records = named_wire(0x17, &[(8, 8), (32, 8)], b"OUT", false);
    records.extend(record(0xff, 0, &[]));
    let mut target = Sheet::holding(decode(&circuit(&records, false))?);
    target.set_clipboard(source.clipboard().clone());
    for (rename, expected) in [(false, "OUT"), (true, "Wire_2")] {
        assert_eq!(
            target.clipboard().duplicate_wire_ids(target.document()),
            ["OUT"]
        );
        target.paste_selection_with_options(Point::new(0, 7), PasteLabels::Preserve, rename)?;
        let saved = checked::encode(target.document())?.0;
        let container = decode_container(&saved)?;
        assert_eq!(native_wire_internal_id(&container.records[0]), b"text");
        assert_eq!(
            native_wire_internal_id(&container.records[1]),
            b"T_000000000000000120000101000000"
        );
        assert_eq!(
            native_wire_internal_id(&container.records[2]),
            b"T_000000000000000220000101000000"
        );
        let reopened = decode(&saved)?;
        let [existing, first, second, noncolliding] = reopened.wires() else {
            return Err("Expected destination and three pasted segments".into());
        };
        assert_eq!(
            existing.identifier.as_ref().map(|id| id.name.as_str()),
            Some("OUT")
        );
        let id = first
            .identifier
            .as_ref()
            .ok_or("Missing pasted identifier")?;
        assert_eq!(id.name, expected);
        assert!(id.visible);
        assert_eq!(id.group, first.id);
        assert_eq!(second.identifier.as_ref(), Some(id));
        assert_eq!(
            noncolliding.identifier.as_ref().map(|id| id.name.as_str()),
            Some("Wire_1")
        );
        assert_eq!(first.from, Point::new(1, 8));
        assert_eq!(second.to, Point::new(3, 11));
        target.undo();
        assert_eq!(target.document().wires().len(), 1);
    }
    Ok(())
}

fn named_wire(version: u16, points: &[(i16, i16)], name: &[u8], visible: bool) -> Vec<u8> {
    named_wire_with_internal_id(version, points, "text", name, visible)
}

fn named_wire_with_internal_id(
    version: u16,
    points: &[(i16, i16)],
    internal_id: &str,
    name: &[u8],
    visible: bool,
) -> Vec<u8> {
    let mut data = Vec::new();
    for (x, y) in [points[0], points[points.len() - 1]] {
        data.extend(x.to_le_bytes());
        data.extend(y.to_le_bytes());
    }
    data.extend(u16::try_from(points.len()).unwrap().to_le_bytes());
    for (x, y) in points {
        data.extend(x.to_le_bytes());
        data.extend(y.to_le_bytes());
    }
    data.extend([0; 4]);
    if version == 0x13 {
        data.extend([0xff; 22]);
    } else {
        data.extend([1, 0, 43, 0]);
    }
    data.extend([0xff; 2]);
    if version >= 0x16 {
        data.extend(obss_string(internal_id));
    }
    data.push(u8::try_from(name.len() + 1).unwrap());
    data.extend(name);
    data.extend([0, u8::from(visible), 0, 0, 0]);
    if version >= 0x15 {
        data.push(0);
    }
    if version >= 0x17 {
        data.extend([0, 0]);
    }
    if version == 0x18 {
        data.extend([0, 0, 0, 0]);
    }
    record(WIRE_RECORD_TAG, version, &data)
}

fn native_wire_internal_id(record: &NativeRecord) -> &[u8] {
    let data = &record.data;
    let points_end = 10 + usize::from(super::read_u16(data, 8).unwrap()) * 4;
    let connections = usize::from(super::read_u16(data, points_end + 4).unwrap());
    let at = points_end + 8 + connections * 2;
    &data[at + 1..at + usize::from(data[at])]
}

#[test]
fn a_damaged_wire_template_or_bus_is_not_written() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    let wire = &sheet.document().wires()[0];
    let short = NativeRecord {
        tag: WIRE_RECORD_TAG,
        version: 0x17,
        data: vec![0; 9],
    };
    assert!(matches!(
        encode_wire_from_template(&short, wire),
        Err(Error::NativeWriteUnsupported)
    ));

    let mut beyond = vec![0; 10];
    beyond[8..10].copy_from_slice(&3_u16.to_le_bytes());
    let beyond = NativeRecord {
        tag: WIRE_RECORD_TAG,
        version: 0x17,
        data: beyond,
    };
    assert!(matches!(
        encode_wire_from_template(&beyond, wire),
        Err(Error::NativeWriteUnsupported)
    ));

    let mut bus_sheet = Sheet::default();
    bus_sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Bus);
    assert!(matches!(
        encode_wire_from_template(&beyond, &bus_sheet.document().wires()[0]),
        Err(Error::NativeWriteUnsupported)
    ));
}

fn circuit(payload: &[u8], compressed: bool) -> Vec<u8> {
    let mut descriptor = Vec::new();
    for value in ["Circuit Description", "V1.10", "", "", "TINA", ""] {
        descriptor.extend(obss_string(value));
    }
    descriptor.extend_from_slice(&u32::from(compressed).to_le_bytes());

    let mut source = b"OBSS\x1a\x01\0".to_vec();
    source.extend_from_slice(&0_u32.to_le_bytes());
    source.extend_from_slice(&2_u16.to_le_bytes());
    source.extend_from_slice(&0_u16.to_le_bytes());
    source.extend_from_slice(&u32::try_from(descriptor.len()).unwrap().to_le_bytes());
    source.extend(descriptor);
    if compressed {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(payload).unwrap();
        source.extend(encoder.finish().unwrap());
    } else {
        source.extend_from_slice(payload);
    }
    source
}

fn component() -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(&32_i16.to_le_bytes());
    data.extend_from_slice(&40_i16.to_le_bytes());
    data.extend_from_slice(&0_i16.to_le_bytes());
    data.extend_from_slice(&0_i16.to_le_bytes());
    data.push(1);
    data.push(2);
    data.extend_from_slice(&[0, 0, 0]);
    for unit in ['R' as u16, '7' as u16, 0] {
        data.extend_from_slice(&unit.to_le_bytes());
    }
    data.extend_from_slice(&[0, 0, 0, 0, 0]);
    data.extend_from_slice(b"4k7\0");
    record(0x020a, 0x46, &data)
}

fn colliding_class_records() -> Vec<u8> {
    let mut data = component()[8..].to_vec();
    super::replace_component_label(0x46, &mut data, "R").unwrap();
    let mut records = wire();
    records.extend(record(0x204, 0x46, &data));
    records.extend(record(0x20a, 0x46, &data));
    records.extend(record(0x220, 0x46, &data));
    records.extend(record(0xff, 0, &[]));
    records
}

#[test]
fn native_class_identity_is_independent_of_labels_and_wire_ids() {
    let source = circuit(&colliding_class_records(), true);
    let document = decode(&source).unwrap();
    for (part, expected) in document.parts().iter().zip([0x204, 0x20a, 0x220]) {
        assert_eq!(part.kind, "R");
        assert_eq!(document.native_component_class(part.id), Some(expected));
        assert!(part.pins.is_empty(), "ordinary reads do not opt in to pins");
    }
    assert_eq!(document.parts()[0].id.number(), 2);
    assert_eq!(super::encode(&document).unwrap(), source);
    assert!(!document.is_modified());
}

#[test]
fn native_fallback_uses_class_identity_even_when_all_labels_say_resistor() {
    let source = circuit(&colliding_class_records(), false);
    let mut symbols = crate::symbol_library::SymbolLibrary::at(None);
    let document = super::decode_with_symbols(&source, Some(&mut symbols)).unwrap();
    let terminal = &document.parts()[0];
    assert_eq!(terminal.pin_places(), [("1", terminal.at)]);
    let pins = &document.parts()[1].pins;
    assert_eq!(pins.len(), 2);
    assert_eq!(pins[0].offset, Point::new(0, 0));
    assert_eq!(pins[1].offset, Point::new(5, 0));
    assert!(document.parts()[2].pins.is_empty());
    assert_eq!(
        document.native_component_class(document.parts()[0].id),
        Some(0x204)
    );
    assert_eq!(super::encode(&document).unwrap(), source);
    assert!(!document.is_modified());
}

#[test]
fn installed_pin_initialization_uses_record_classes_instead_of_colliding_labels() {
    let Some(root) = std::env::var_os("TIARA_TINA_HOME") else {
        return;
    };
    let mut symbols = crate::symbol_library::SymbolLibrary::at(Some(PathBuf::from(root)));
    let terminal_pins = symbols.pins_of(&crate::symbol_library::stock_symbol("Terminal").unwrap());
    let resistor_pins = symbols.pins_of(&crate::symbol_library::stock_symbol("R").unwrap());
    assert!(!terminal_pins.is_empty());
    assert_ne!(terminal_pins, resistor_pins);
    let source = circuit(&colliding_class_records(), false);
    let document = super::decode_with_symbols(&source, Some(&mut symbols)).unwrap();
    assert_eq!(document.parts()[0].pins, terminal_pins);
    assert_eq!(document.parts()[1].pins, resistor_pins);
    assert!(document.parts()[2].pins.is_empty());
    assert!(!document.is_modified());
    assert_eq!(super::encode(&document).unwrap(), source);
}

#[test]
fn native_rlc_import_initializes_pins_at_original_wire_endpoints() {
    let root = std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from);
    let mut symbols = crate::symbol_library::SymbolLibrary::at(root);
    let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc");
    let document = super::read_with_symbols(&path, &mut symbols).unwrap();
    for (kind, from, to) in [
        ("R", (19, 19), (24, 19)),
        ("L", (26, 19), (31, 19)),
        ("C", (33, 19), (33, 24)),
        ("VG", (19, 19), (19, 24)),
    ] {
        let part = document
            .parts()
            .iter()
            .find(|part| part.kind == kind)
            .unwrap();
        let endpoints = part
            .pin_places()
            .into_iter()
            .map(|(_, at)| at)
            .collect::<Vec<_>>();
        assert_eq!(
            endpoints,
            vec![Point::new(from.0, from.1), Point::new(to.0, to.1)],
            "{kind}"
        );
        assert!(
            document
                .wires()
                .iter()
                .any(|wire| wire.from == endpoints[1] || wire.to == endpoints[1])
        );
    }
    assert!(!document.is_modified());
    assert_eq!(
        super::encode(&document).unwrap(),
        std::fs::read(path).unwrap()
    );
}

#[test]
fn native_class_identity_follows_scope_copy_delete_and_undo() {
    let mut sheet = Sheet::holding(decode(&circuit(&payload(), false)).unwrap());
    let original = sheet.document().parts()[0].id;
    sheet.select(original, false);
    assert!(sheet.enter_macro());
    assert_eq!(
        sheet.document().native_component_class(original),
        Some(0x20a)
    );
    sheet.select(original, false);
    sheet.copy_selection();
    sheet.paste(Point::new(2, 3));
    let copied = sheet.document().parts()[1].id;
    assert_ne!(original, copied);
    assert_eq!(sheet.document().native_component_class(copied), Some(0x20a));
    sheet.delete_selection();
    assert_eq!(sheet.document().native_component_class(copied), None);
    sheet.undo();
    assert_eq!(sheet.document().native_component_class(copied), Some(0x20a));
    assert!(sheet.leave_macro());
    assert_eq!(sheet.document().native_component_class(copied), Some(0x20a));
    sheet.undo();
    assert_eq!(sheet.document().native_component_class(copied), None);
    assert_eq!(
        sheet.document().native_component_class(original),
        Some(0x20a)
    );
}

#[test]
fn copied_native_classes_cannot_be_exported_as_a_different_label_guessed_class() {
    let source = circuit(&colliding_class_records(), false);
    for index in [0, 1, 2] {
        let mut sheet = Sheet::holding(decode(&source).unwrap());
        let original = sheet.document().parts()[index].id;
        let class = sheet.document().native_component_class(original);
        let at = sheet.document().parts()[index].at;
        sheet.select(original, false);
        sheet.copy_selection();
        sheet.paste(Point::new(2, 3));
        let reopened = decode(&super::encode(sheet.document()).unwrap()).unwrap();
        assert_eq!(reopened.parts().len(), 4);
        let pasted = &reopened.parts()[3];
        assert_eq!(reopened.native_component_class(pasted.id), class);
        assert_eq!(pasted.at, at.moved(2, 3));
        sheet.undo();
        assert_eq!(super::encode(sheet.document()).unwrap(), source);
        assert!(!sheet.is_modified());
    }
}

#[test]
fn a_native_macro_opens_its_embedded_circuit_instead_of_its_outer_symbol() {
    let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/macro.tsc");
    let document = read(&path).unwrap();
    let mut sheet = Sheet::holding(document);
    // The fixture's first component record is 0x023a, the counter macro.
    let instance = sheet.document().parts()[0].id;
    sheet.select(instance, false);
    assert!(sheet.enter_macro());
    assert!(
        sheet.document().parts().len() > 10,
        "enter must show the owned circuit, not a copy of the outer symbol"
    );
}

fn embedded_circuit(records: &[u8]) -> Vec<u8> {
    let mut source = b"OBSS\x1a\x01\0".to_vec();
    source.extend_from_slice(&0_u32.to_le_bytes());
    source.extend(record(0x0200, 0x15, &obss_string("$Circuit$")));
    source.extend_from_slice(records);
    source.extend(record(0xff, 0, &[]));
    source
}

fn project_save_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.temp/project-save-tests")
        .join(format!("{}-{name}.tsc", std::process::id()))
}

#[test]
fn native_transient_setup_is_saved_only_in_the_edited_macro_instance() {
    use super::{
        SavedTransientInitialState, TransientSetup, prepare_transient_setup, transient_setup,
    };

    let body = embedded_circuit(&component());
    let mut records = macro_component("U1", &body);
    records.extend(macro_component("U2", &body));
    records.extend(record(0xff, 0, &[]));
    let source = circuit(&records, true);
    let mut sheet = Sheet::holding(decode(&source).unwrap());
    let first = sheet.part_called("U1").unwrap();
    let second = sheet.part_called("U2").unwrap();
    sheet.select(first, false);
    assert!(sheet.enter_macro());
    let setup = TransientSetup {
        start: 0.0,
        stop: 0.01,
        initial_state: SavedTransientInitialState::OperatingPoint,
        draw_excitation: true,
        integration: None,
    };
    prepare_transient_setup(sheet.document(), setup)
        .unwrap()
        .unwrap()
        .apply(&mut sheet);
    let saved = super::checked::encode(&sheet.project_document()).unwrap().0;
    let reopened = decode(&saved).unwrap();
    assert_eq!(transient_setup(&reopened), Ok(None));
    assert_eq!(
        transient_setup(reopened.macro_body(first).unwrap()),
        Ok(Some(setup))
    );
    assert_eq!(
        reopened.macro_body(second).unwrap().native_source(),
        Some(body.as_slice())
    );
    assert_eq!(
        transient_setup(reopened.macro_body(second).unwrap()),
        Ok(None)
    );
}

#[test]
fn project_save_from_selection_scope_keeps_the_outer_circuit() {
    let mut sheet = Sheet::default();
    let resistor = sheet.place("R", Point::new(1, 1));
    sheet.set_value(resistor, "1k");
    sheet.place("C", Point::new(10, 10));
    sheet.select(resistor, false);
    sheet.enter_macro();
    sheet.set_value(resistor, "2k");
    let path = project_save_path("selection");
    write(&path, &mut sheet).unwrap();
    let loaded = read(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(
        loaded.parts().len(),
        2,
        "Save must include the outer capacitor"
    );
    assert_eq!(loaded.parts()[0].value, "2k");
    assert!(sheet.inside_macro());
    assert!(sheet.can_undo());
    sheet.leave_macro();
    assert_eq!(sheet.document().parts().len(), 2);
}

#[test]
fn project_save_repeated_scope_saves_keep_native_ids_after_a_deletion() {
    let mut sheet = Sheet::default();
    let resistor = sheet.place("R", Point::new(1, 1));
    sheet.place("C", Point::new(10, 10));
    let path = project_save_path("repeated-delete");
    write(&path, &mut sheet).unwrap();
    sheet.select(resistor, false);
    sheet.enter_macro();
    sheet.select(resistor, false);
    sheet.delete_selection();
    let inductor = sheet.place("L", Point::new(2, 2));
    sheet.set_value(inductor, "1m");
    write(&path, &mut sheet).unwrap();
    sheet.set_value(inductor, "2m");
    write(&path, &mut sheet).unwrap();
    let loaded = read(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(loaded.parts().len(), 2);
    assert!(loaded.parts().iter().any(|part| part.kind == "C"));
    assert!(
        loaded
            .parts()
            .iter()
            .any(|part| part.kind == "L" && part.value == "2m")
    );
    assert!(!sheet.is_modified());
    sheet.leave_macro();
    assert!(!sheet.is_modified());
    sheet.undo();
    assert!(sheet.is_modified());
    sheet.redo();
    assert!(!sheet.is_modified());
}

#[test]
fn project_save_from_nested_owned_macro_keeps_all_instance_boundaries() {
    let leaf = embedded_circuit(&component());
    let branch = embedded_circuit(&macro_component("U10", &leaf));
    let mut records = macro_component("U1", &branch);
    records.extend(macro_component("U2", &branch));
    records.extend(wire());
    records.extend(record(0xff, 0, &[]));
    let mut sheet = Sheet::holding(decode(&circuit(&records, true)).unwrap());
    let first = sheet.part_called("U1").unwrap();
    sheet.select(first, false);
    sheet.enter_macro();
    let nested = sheet.part_called("U10").unwrap();
    sheet.select(nested, false);
    sheet.enter_macro();
    let resistor = sheet.part_called("R7").unwrap();
    sheet.set_value(resistor, "33k");
    let path = project_save_path("nested");
    write(&path, &mut sheet).unwrap();
    let loaded = read(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(loaded.parts().len(), 2);
    assert_eq!(loaded.wires().len(), 1);
    assert_eq!(
        loaded
            .macro_body(first)
            .unwrap()
            .macro_body(nested)
            .unwrap()
            .parts()[0]
            .value,
        "33k"
    );
    assert_eq!(sheet.macro_depth(), 2);
    assert!(sheet.can_undo());
    assert!(!sheet.is_modified());
    sheet.undo();
    assert!(sheet.is_modified());
    sheet.redo();
    assert!(!sheet.is_modified());
    sheet.leave_macro();
    sheet.leave_macro();
    assert!(!sheet.is_modified());
    // A later outer edit must not reuse stale bytes from the saved leaf body.
    let sibling = sheet.part_called("U2").unwrap();
    sheet.rename(sibling, "U200");
    write(&project_save_path("nested-later-edit"), &mut sheet).unwrap();
    let later = read(&project_save_path("nested-later-edit")).unwrap();
    std::fs::remove_file(project_save_path("nested-later-edit")).unwrap();
    assert_eq!(
        later
            .macro_body(first)
            .unwrap()
            .macro_body(nested)
            .unwrap()
            .parts()[0]
            .value,
        "33k"
    );
}

#[test]
fn project_save_failure_keeps_the_checkpoint_path_and_previous_file() {
    let path = project_save_path("failed-checkpoint");
    let mut workspace = crate::schematic_workspace::Workspace::default();
    let id = workspace
        .active_mut()
        .sheet_mut()
        .place("R", Point::new(1, 1));
    workspace.save_as(&path).unwrap();
    let before = std::fs::read(&path).unwrap();
    workspace.active_mut().sheet_mut().set_value(id, "2k");
    let bad_destination = path.join("child.tsc");
    assert!(matches!(
        workspace.save_as(&bad_destination),
        Err(Error::Io(_))
    ));
    assert!(workspace.active().is_modified());
    assert_eq!(workspace.active().path(), Some(path.as_path()));
    assert_eq!(std::fs::read(&path).unwrap(), before);
    workspace
        .active_mut()
        .sheet_mut()
        .place("UNSUPPORTED", Point::new(10, 10));
    assert!(matches!(
        workspace.save(),
        Err(Error::NativeWriteUnsupported)
    ));
    assert!(workspace.active().is_modified());
    assert_eq!(std::fs::read(&path).unwrap(), before);
    std::fs::remove_file(path).unwrap();
}

#[cfg(windows)]
#[test]
fn project_save_locked_destination_keeps_previous_bytes_and_dirty_state() {
    use std::os::windows::fs::OpenOptionsExt;
    let path = project_save_path("locked");
    let mut sheet = Sheet::default();
    let id = sheet.place("R", Point::new(0, 0));
    sheet.set_value(id, "1k");
    write(&path, &mut sheet).unwrap();
    let before = std::fs::read(&path).unwrap();
    let locked = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&path)
        .unwrap();
    sheet.set_value(id, "2k");
    assert!(matches!(write(&path, &mut sheet), Err(Error::Io(_))));
    assert!(sheet.is_modified());
    drop(locked);
    assert_eq!(std::fs::read(&path).unwrap(), before);
    std::fs::remove_file(path).unwrap();
}

fn macro_component(label: &str, body: &[u8]) -> Vec<u8> {
    let mut data = component()[8..].to_vec();
    super::replace_component_label(0x46, &mut data, label).unwrap();
    data.extend_from_slice(b"opaque symbol and pin bytes");
    data.extend_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
    data.extend_from_slice(body);
    data.extend_from_slice(b"opaque component tail");
    record(0x023a, 0x46, &data)
}

#[test]
fn installed_native_pins_stay_in_each_owned_nested_macro_body() {
    let Some(root) = std::env::var_os("TIARA_TINA_HOME") else {
        return;
    };
    let mut symbols = crate::symbol_library::SymbolLibrary::at(Some(PathBuf::from(root)));
    let leaf = embedded_circuit(&component());
    let branch = embedded_circuit(&macro_component("U10", &leaf));
    let mut records = macro_component("U1", &branch);
    records.extend(macro_component("U2", &branch));
    records.extend(record(0xff, 0, &[]));
    let source = circuit(&records, true);
    let document = super::decode_with_symbols(&source, Some(&mut symbols)).unwrap();
    assert_eq!(document.parts().len(), 2);
    for instance in document.parts() {
        assert_eq!(document.native_component_class(instance.id), Some(0x23a));
        assert!(
            instance.pins.is_empty(),
            "macro external pins remain undecoded"
        );
        let branch = document.macro_body(instance.id).unwrap();
        assert_eq!(branch.parts().len(), 1);
        let nested = &branch.parts()[0];
        assert_eq!(branch.native_component_class(nested.id), Some(0x23a));
        let leaf = branch.macro_body(nested.id).unwrap();
        assert_eq!(leaf.parts().len(), 1);
        let resistor = &leaf.parts()[0];
        assert_eq!(leaf.native_component_class(resistor.id), Some(0x20a));
        assert_eq!(resistor.pins.len(), 2);
        assert_eq!(resistor.pins[1].offset, Point::new(5, 0));
        assert_eq!(resistor.value, "4k7");
        assert!(!leaf.is_modified());
        assert!(!branch.is_modified());
    }
    assert!(!document.is_modified());
    assert_eq!(super::encode(&document).unwrap(), source);
    let mut sheet = Sheet::holding(document);
    let first = sheet.document().parts()[0].id;
    let second = sheet.document().parts()[1].id;
    let unchanged = sheet.document().macro_body(second).unwrap().clone();
    sheet.select(first, false);
    assert!(sheet.enter_macro());
    sheet.select(sheet.document().parts()[0].id, false);
    assert!(sheet.enter_macro());
    let resistor = sheet.document().parts()[0].id;
    sheet.set_value(resistor, "22k");
    assert!(sheet.leave_macro());
    assert!(sheet.leave_macro());
    assert_eq!(sheet.document().macro_body(second), Some(&unchanged));
    let saved = super::encode(sheet.document()).unwrap();
    let reopened = super::decode_with_symbols(&saved, Some(&mut symbols)).unwrap();
    let branch = reopened.macro_body(reopened.parts()[0].id).unwrap();
    let leaf = branch.macro_body(branch.parts()[0].id).unwrap();
    assert_eq!(leaf.parts()[0].value, "22k");
    assert_eq!(leaf.parts()[0].pins[1].offset, Point::new(5, 0));
}

#[test]
fn independent_nested_native_macro_edits_persist_without_replacing_outer_symbols() {
    let leaf = embedded_circuit(&component());
    let branch = embedded_circuit(&macro_component("U10", &leaf));
    let mut records = macro_component("U1", &branch);
    records.extend(macro_component("U2", &branch));
    records.extend(wire());
    records.extend(record(0xff, 0, &[]));

    for compressed in [false, true] {
        let source = circuit(&records, compressed);
        let mut sheet = Sheet::holding(decode(&source).unwrap());
        let before = sheet.document().clone();
        let first = sheet.part_called("U1").unwrap();
        let second = sheet.part_called("U2").unwrap();
        sheet.select(first, false);
        assert!(sheet.enter_macro());
        let nested = sheet.part_called("U10").unwrap();
        sheet.select(nested, false);
        assert!(sheet.enter_macro());
        let resistor = sheet.part_called("R7").unwrap();
        sheet.set_value(resistor, "22k");
        sheet.rename(resistor, "R123");
        assert!(sheet.leave_macro());
        assert!(sheet.leave_macro());
        assert_eq!(sheet.document().parts(), before.parts());
        assert_eq!(sheet.document().wires(), before.wires());
        assert_eq!(
            sheet.document().macro_body(second),
            before.macro_body(second)
        );
        sheet.undo();
        assert_eq!(
            sheet
                .document()
                .macro_body(first)
                .unwrap()
                .macro_body(nested)
                .unwrap()
                .parts()[0]
                .value,
            "4k7"
        );
        sheet.redo();

        let encoded = super::encode(sheet.document()).unwrap();
        let original_records = decode_container(&source).unwrap().records;
        let changed_records = decode_container(&encoded).unwrap().records;
        // The unedited instance and outer wire remain byte-for-byte unchanged.
        assert_eq!(changed_records[1].data, original_records[1].data);
        assert_eq!(changed_records[2].data, original_records[2].data);
        let original_range = super::embedded_range(&original_records[0].data)
            .unwrap()
            .unwrap();
        let changed_range = super::embedded_range(&changed_records[0].data)
            .unwrap()
            .unwrap();
        assert_eq!(
            &changed_records[0].data[..changed_range.start - 4],
            &original_records[0].data[..original_range.start - 4]
        );
        assert_eq!(
            &changed_records[0].data[changed_range.end..],
            &original_records[0].data[original_range.end..]
        );
        let folder =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.temp/native-macro-round-trip");
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(format!("nested-{}-{compressed}.tsc", std::process::id()));
        write(&path, &mut sheet).unwrap();
        let loaded = read(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        let _ = std::fs::remove_dir(folder);
        let edited = loaded
            .macro_body(first)
            .unwrap()
            .macro_body(nested)
            .unwrap();
        assert_eq!(edited.parts()[0].label, "R123");
        assert_eq!(edited.parts()[0].value, "22k");
        assert_eq!(
            loaded
                .macro_body(second)
                .unwrap()
                .macro_body(nested)
                .unwrap()
                .parts()[0]
                .value,
            "4k7"
        );
    }
}

#[test]
fn real_native_macro_body_edits_preserve_the_symbol_and_other_instances() {
    let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/macro.tsc");
    let source = std::fs::read(path).unwrap();
    let mut sheet = Sheet::holding(decode(&source).unwrap());
    let instance = sheet.document().parts()[0].id;
    let before = sheet.document().clone();
    sheet.select(instance, false);
    assert!(sheet.enter_macro());
    let child = sheet.document().parts()[0].id;
    sheet.rename(child, "EDITED_PORT");
    assert!(sheet.leave_macro());
    let encoded = super::encode(sheet.document()).unwrap();
    let loaded = decode(&encoded).unwrap();
    assert_eq!(loaded.parts(), before.parts());
    assert_eq!(loaded.wires(), before.wires());
    assert_eq!(
        loaded.macro_body(instance).unwrap().parts()[0].label,
        "EDITED_PORT"
    );
    let original = decode_container(&source).unwrap();
    let changed = decode_container(&encoded).unwrap();
    for (old, new) in original.records.iter().zip(&changed.records) {
        if old.tag != 0x023a || super::embedded_range(&old.data).unwrap().is_none() {
            assert_eq!(old.data, new.data);
        }
    }
}

#[test]
fn damaged_native_macro_length_and_excessive_nesting_are_refused() {
    let body = embedded_circuit(&component());
    let mut damaged = macro_component("U1", &body);
    let range = super::embedded_range(&damaged[8..]).unwrap().unwrap();
    damaged[8 + range.start - 4..8 + range.start].copy_from_slice(&u32::MAX.to_le_bytes());
    damaged.extend(record(0xff, 0, &[]));
    assert!(matches!(
        decode(&circuit(&damaged, false)),
        Err(Error::Corrupt(_))
    ));
    let mut nested = body;
    for _ in 0..=super::MAX_MACRO_DEPTH {
        nested = embedded_circuit(&macro_component("U1", &nested));
    }
    let mut records = macro_component("U1", &nested);
    records.extend(record(0xff, 0, &[]));
    assert!(matches!(
        decode(&circuit(&records, false)),
        Err(Error::Corrupt(_))
    ));
}

fn wire() -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(&32_i16.to_le_bytes());
    data.extend_from_slice(&40_i16.to_le_bytes());
    data.extend_from_slice(&64_i16.to_le_bytes());
    data.extend_from_slice(&40_i16.to_le_bytes());
    data.extend_from_slice(&2_u16.to_le_bytes());
    data.extend_from_slice(&32_i16.to_le_bytes());
    data.extend_from_slice(&40_i16.to_le_bytes());
    data.extend_from_slice(&64_i16.to_le_bytes());
    data.extend_from_slice(&40_i16.to_le_bytes());
    record(0x0100, 0x17, &data)
}

fn payload() -> Vec<u8> {
    let mut payload = component();
    payload.extend(wire());
    payload.extend(record(0x00ff, 0, &[]));
    payload
}

#[test]
fn an_uncompressed_native_circuit_is_read() {
    let document = decode(&circuit(&payload(), false)).unwrap();
    assert_eq!(document.parts().len(), 1);
    assert_eq!(document.parts()[0].kind, "R");
    assert_eq!(document.parts()[0].label, "R7");
    assert_eq!(document.parts()[0].value, "4k7");
    assert_eq!(document.parts()[0].at, Point::new(4, 5));
    assert_eq!(document.parts()[0].rotation.degrees(), 90);
    assert_eq!(document.wires().len(), 1);
    assert!(!document.is_modified());
    assert!(!document.has_selection());
}

#[test]
fn a_compressed_native_circuit_is_read() {
    let document = decode(&circuit(&payload(), true)).unwrap();
    assert_eq!(document.parts().len(), 1);
    assert_eq!(document.wires().len(), 1);
}

#[test]
fn a_non_native_file_is_refused() {
    assert_eq!(
        decode(br#"{"format":"TIARA circuit"}"#),
        Err(Error::NotACircuit)
    );
}

#[test]
fn an_unsupported_change_does_not_change_the_target() {
    let path = std::env::temp_dir().join(format!(
        "tiara-native-write-{}-unchanged.tsc",
        std::process::id()
    ));
    std::fs::write(&path, b"original native bytes").unwrap();
    let mut sheet = Sheet::default();
    sheet.place("UnsupportedPart", Point::new(1, 2));
    assert_eq!(write(&path, &mut sheet), Err(Error::NativeWriteUnsupported));
    assert_eq!(std::fs::read(&path).unwrap(), b"original native bytes");
    let _ = std::fs::remove_file(path);
}

#[test]
fn a_value_lost_by_native_decode_is_refused_before_the_target_or_checkpoint_changes() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.temp/native-checked-write");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(format!("{}.tsc", std::process::id()));
    let mut sheet = Sheet::default();
    let id = sheet.place("R", Point::new(1, 2));
    sheet.set_value(id, "1k");
    write(&path, &mut sheet).unwrap();
    let original = std::fs::read(&path).unwrap();
    sheet.set_value(id, "not-a-value");
    assert_eq!(
        super::validate_write(&sheet),
        Err(Error::NativeWriteUnsupported)
    );
    assert_eq!(write(&path, &mut sheet), Err(Error::NativeWriteUnsupported));
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert!(sheet.is_modified());
    assert_eq!(sheet.document().parts()[0].value, "not-a-value");
    std::fs::remove_file(path).unwrap();
}

#[test]
fn a_native_value_edit_keeps_subgrid_positions_reserved_fields_and_unknown_orientation_bits() {
    let mut body = component()[8..].to_vec();
    body[..2].copy_from_slice(&33_i16.to_le_bytes());
    body[2..4].copy_from_slice(&41_i16.to_le_bytes());
    body[8] |= 0xa0;
    body[4..8].copy_from_slice(&[0xaa, 0xbb, 0xcc, 0xdd]);
    let mut records = record(0x20a, 0x46, &body);
    records.extend(record(0xff, 0, &[]));
    let mut sheet = Sheet::holding(decode(&circuit(&records, false)).unwrap());
    let id = sheet.document().parts()[0].id;
    sheet.set_value(id, "12k");
    let encoded = super::encode(sheet.document()).unwrap();
    let container = decode_container(&encoded).unwrap();
    let changed = container
        .records
        .iter()
        .find(|record| record.tag == 0x20a)
        .unwrap();
    assert_eq!(&changed.data[..13], &body[..13]);
    assert_eq!(decode(&encoded).unwrap().parts()[0].value, "12k");
    sheet.select(id, false);
    sheet.move_selection(-5, 0); // 33 - 40 projects to 0, not -1.
    assert!(matches!(
        super::validate_write(&sheet),
        Err(Error::NativeWriteUnsupported)
    ));
}

#[test]
fn native_examples_round_trip_byte_for_byte() {
    let examples = Path::new(env!("TIARA_TEST_FIXTURES")).to_path_buf();
    let folder =
        std::env::temp_dir().join(format!("tiara-native-round-trip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let output = folder.join("nested").join("round-trip.tsc");

    for relative in ["analog/zero.tsc", "meters/ac-power.tsc"] {
        let source = examples.join(relative);
        let mut sheet = Sheet::holding(read(&source).unwrap());
        write(&output, &mut sheet).unwrap();
        assert_eq!(
            std::fs::read(&output).unwrap(),
            std::fs::read(&source).unwrap(),
            "{} did not round trip exactly",
            source.display()
        );
    }

    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn edited_uncompressed_native_records_round_trip_semantically() {
    edited_native_records_round_trip(false);
}

#[test]
fn edited_compressed_native_records_round_trip_semantically() {
    edited_native_records_round_trip(true);
}

fn edited_native_records_round_trip(compressed: bool) {
    let mut original_payload = component();
    original_payload.extend(record(0x0042, 7, b"unsupported native record"));
    original_payload.extend(wire());
    original_payload.extend(record(0x00ff, 0, &[]));
    let original = circuit(&original_payload, compressed);
    let mut sheet = Sheet::holding(decode(&original).unwrap());
    let part_id = sheet.document().parts()[0].id;
    sheet.select(part_id, false);
    sheet.move_selection(3, -2);
    sheet.set_value(part_id, "12k");
    sheet.place("C", Point::new(11, 12));
    sheet.draw_wire(Point::new(9, 9), Point::new(12, 9), WireKind::Wire);

    let path = std::env::temp_dir().join(format!(
        "tiara-native-write-{}-{compressed}.tsc",
        std::process::id()
    ));
    write(&path, &mut sheet).unwrap();
    let saved = std::fs::read(&path).unwrap();
    let second_path = path.with_extension("second.tsc");
    write(&second_path, &mut sheet).unwrap();
    assert_eq!(std::fs::read(&second_path).unwrap(), saved);
    let container = decode_container(&saved).unwrap();
    assert_eq!(container.compressed(), compressed);
    assert!(container.records.iter().any(|record| {
        record.tag == 0x0042 && record.version == 7 && record.data == b"unsupported native record"
    }));

    let reopened = read(&path).unwrap();
    assert!(
        reopened
            .parts()
            .iter()
            .any(|part| { part.kind == "R" && part.at == Point::new(7, 3) && part.value == "12k" })
    );
    assert!(
        reopened
            .parts()
            .iter()
            .any(|part| part.kind == "C" && part.at == Point::new(11, 12))
    );
    assert!(
        reopened
            .wires()
            .iter()
            .any(|wire| { wire.from == Point::new(9, 9) && wire.to == Point::new(12, 9) })
    );

    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(second_path);
}

#[test]
fn macro_scope_edits_round_trip_through_native_files_without_losing_outer_records() {
    for compressed in [false, true] {
        let mut payload = component();
        payload.extend(record(0x0042, 7, b"preserved outside native data"));
        payload.extend(wire());
        payload.extend(record(0x00ff, 0, &[]));
        let original = circuit(&payload, compressed);
        let mut sheet = Sheet::holding(decode(&original).unwrap());
        let selected = sheet.document().parts()[0].id;
        let outside = sheet.place("C", Point::new(11, 12));
        sheet.set_value(outside, "3u");
        let outside_label = sheet.document().parts()[1].label.clone();
        let outside_wires = sheet.document().wires().to_vec();
        sheet.select(selected, false);
        assert!(sheet.enter_macro());
        sheet.set_value(selected, "12k");
        assert!(sheet.leave_macro());
        assert_eq!(sheet.document().native_source(), Some(original.as_slice()));
        assert_eq!(sheet.document().wires(), outside_wires);
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.temp");
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(format!(
            "macro-native-{}-{compressed}.tsc",
            std::process::id()
        ));
        write(&path, &mut sheet).unwrap();
        let reopened = read(&path).unwrap();
        assert!(
            reopened
                .parts()
                .iter()
                .any(|part| part.kind == "R" && part.value == "12k")
        );
        assert!(
            reopened
                .parts()
                .iter()
                .any(|part| part.label == outside_label
                    && part.at == Point::new(11, 12)
                    && part.value == "3u")
        );
        let saved = std::fs::read(&path).unwrap();
        let container = decode_container(&saved).unwrap();
        assert!(
            container
                .records
                .iter()
                .any(|record| record.tag == 0x0042
                    && record.data == b"preserved outside native data")
        );
        std::fs::remove_file(path).unwrap();
    }
}

#[test]
fn macro_scope_unsupported_native_addition_preserves_the_existing_file() {
    let mut payload = component();
    payload.extend(record(0x00ff, 0, &[]));
    let original = circuit(&payload, false);
    let mut sheet = Sheet::holding(decode(&original).unwrap());
    sheet.select_all();
    sheet.enter_macro();
    sheet.place("UnsupportedMacroDevice", Point::new(20, 20));
    sheet.leave_macro();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.temp");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(format!("macro-native-refused-{}.tsc", std::process::id()));
    std::fs::write(&path, &original).unwrap();
    assert!(matches!(
        write(&path, &mut sheet),
        Err(Error::NativeWriteUnsupported)
    ));
    assert_eq!(std::fs::read(&path).unwrap(), original);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn a_new_document_is_written_as_a_native_circuit() {
    let mut sheet = Sheet::default();
    let resistor = sheet.place("R", Point::new(4, 5));
    sheet.set_value(resistor, "4k7");
    sheet.draw_wire(Point::new(4, 5), Point::new(8, 5), WireKind::Wire);
    let path =
        std::env::temp_dir().join(format!("tiara-native-write-{}-new.tsc", std::process::id()));

    write(&path, &mut sheet).unwrap();
    let saved = std::fs::read(&path).unwrap();
    assert!(saved.starts_with(b"OBSS\x1a\x01\0"));
    let reopened = read(&path).unwrap();
    assert_eq!(reopened.parts().len(), 1);
    assert_eq!(reopened.parts()[0].kind, "R");
    assert_eq!(reopened.parts()[0].at, Point::new(4, 5));
    assert_eq!(reopened.parts()[0].value, "4k7");
    assert_eq!(reopened.wires().len(), 1);

    let _ = std::fs::remove_file(path);
}

#[test]
fn every_public_tsc_fixture_round_trips() {
    let examples = Path::new(env!("TIARA_TEST_FIXTURES")).to_path_buf();
    let mut sources = Vec::new();
    collect_tsc_files(&examples, &mut sources);
    sources.sort();
    assert!(
        !sources.is_empty(),
        "{} has no TSC examples",
        examples.display()
    );

    let mut with_components = 0;
    for source in &sources {
        let bytes = std::fs::read(source).unwrap();
        let document =
            decode(&bytes).unwrap_or_else(|error| panic!("{}: {error}", source.display()));
        with_components += usize::from(!document.parts().is_empty());
        assert!(!document.is_modified(), "{}", source.display());
        assert!(!document.has_selection(), "{}", source.display());
        assert_eq!(
            super::encode(&document).unwrap(),
            bytes,
            "{}",
            source.display()
        );
    }
    assert!(with_components > 0);
}

fn collect_tsc_files(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            collect_tsc_files(&path, files);
        } else if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("tsc"))
        {
            files.push(path);
        }
    }
}

#[test]
fn a_file_that_is_not_there_says_so_in_the_systems_own_words() {
    let path =
        std::env::temp_dir().join(format!("tiara-circuit-{}-missing.tsc", std::process::id()));
    let _ = std::fs::remove_file(&path);
    assert!(matches!(read(&path), Err(Error::Io(_))));
}

#[test]
fn a_name_without_an_extension_gets_the_circuit_one() {
    assert_eq!(
        with_extension(Path::new("circuit")),
        PathBuf::from(format!("circuit.{EXTENSION}"))
    );
    assert_eq!(
        with_extension(Path::new("circuit.old")),
        PathBuf::from("circuit.old")
    );
}

#[test]
fn tsc_ports_preserve_the_source_and_reject_lossy_edits_before_writing() -> Result<(), Error> {
    use super::Tsc;
    use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
    for compressed in [false, true] {
        let bytes = circuit(&payload(), compressed);
        let mut sheet = Sheet::holding(Tsc.import(&bytes)?);
        let external = Tsc.to_record(sheet.document())?;
        let reopened = Tsc.to_model(&external)?;
        assert_eq!(reopened.native_source(), Some(bytes.as_slice()));
        let mut output = Vec::new();
        Tsc.export(&reopened, &mut output)?;
        assert_eq!(output, bytes);
        sheet.place("UnsupportedPart", Point::new(1, 2));
        assert!(Tsc.export(&sheet.project_document(), &mut output).is_err());
        assert_eq!(output, bytes);
    }
    Ok(())
}

#[test]
fn stock_voltmeter_matches_native_display_and_reopens_with_both_pins()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::symbol_library::SymbolLibrary;
    fn body(data: &[u8]) -> Result<Vec<u8>, Error> {
        let container = decode_container(data)?;
        let meter = container
            .records
            .iter()
            .find(|r| r.tag == 0x206)
            .ok_or(Error::NativeWriteUnsupported)?;
        assert_eq!(meter.version, 0x47);
        let (_, start) = super::component_label(meter.version, &meter.data)
            .ok_or(Error::NativeWriteUnsupported)?;
        let mut at = start + 6;
        let identity = super::read_obss_string(&meter.data, &mut at)?;
        assert!(identity.starts_with("T_"));
        Ok([&meter.data[start..start + 6], &meter.data[at..]].concat())
    }
    let mut symbols = SymbolLibrary::at(None);
    let mut sheet = Sheet::holding(super::new_document()?);
    let at = Point::new(4, 4);
    assert!(super::place_stock(&mut sheet, &mut symbols, "Voltmeter", at, "2V").is_err());
    assert!(sheet.document().parts().is_empty());
    let id = super::place_stock(&mut sheet, &mut symbols, "Voltmeter", at, "")?;
    sheet.rename(id, "VM1");
    let bytes = checked::encode(sheet.document())?.0;
    assert_eq!(body(&bytes)?, body(&checked::encode(&decode(&bytes)?)?.0)?);
    assert!(body(&bytes)?.ends_with(&[1, 1, 0, 0, 0, 0]));
    let reopened = super::decode_with_symbols(&bytes, Some(&mut symbols))?;
    let probe = &reopened.parts()[0];
    assert_eq!(probe.label, "VM1");
    assert_eq!(probe.pin_places(), [("+", at), ("-", at.moved(0, 5))]);
    assert!(probe.value.is_empty());
    sheet.select(id, false);
    sheet.rotate_selection(true);
    let rotated = checked::encode(sheet.document())?.0;
    let again = super::decode_with_symbols(&rotated, Some(&mut symbols))?;
    assert_eq!(
        again.parts()[0].pin_places(),
        sheet.document().parts()[0].pin_places()
    );
    assert_ne!(again.parts()[0].pin_places(), probe.pin_places());
    Ok(())
}
