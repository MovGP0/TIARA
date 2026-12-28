use super::*;
use crate::schematic_file::{component_label, replace_component_label};

fn modern(label: &str, suffix: &[u8]) -> Vec<u8> {
    let units = label.encode_utf16().collect::<Vec<_>>();
    let mut data = vec![0; 9];
    data.extend(u32::try_from(units.len()).unwrap().to_le_bytes());
    data.extend(units.into_iter().flat_map(u16::to_le_bytes));
    data.extend_from_slice(suffix);
    data
}

#[test]
fn modern_caption_reads_the_full_count_and_all_declared_utf16_units() {
    for label in [
        "R".repeat(300),
        "R\0End".to_owned(),
        "R🔬Ω".to_owned(),
        String::new(),
    ] {
        let data = modern(&label, &[3, 0, 0xaa, 0xbb]);
        let (actual, end) = component_label(0x46, &data).unwrap();
        assert_eq!(actual, label);
        assert_eq!(end, 13 + label.encode_utf16().count() * 2);
    }
}

#[test]
fn modern_caption_end_does_not_consume_zero_metadata_fields() {
    let data = modern("R", &[0, 0, 0x12, 0x34, 0x56, 0x78]);
    let (_, end) = component_label(0x44, &data).unwrap();
    assert_eq!(end, 15);
    assert_eq!(&data[end..], &[0, 0, 0x12, 0x34, 0x56, 0x78]);
}

#[test]
fn modern_caption_replacement_keeps_exact_units_and_the_complete_metadata_suffix() {
    for suffix in [[0, 0, 0xaa, 0xbb, 3, 4], [3, 0, 0xaa, 0xbb, 3, 4]] {
        for old in ["R".to_owned(), "X".repeat(300), String::new()] {
            for new in ["R123".to_owned(), "Ω🔬".repeat(100), String::new()] {
                let mut data = modern(&old, &suffix);
                let end = replace_component_label(0x46, &mut data, &new).unwrap();
                let units = new.encode_utf16().collect::<Vec<_>>();
                assert_eq!(end, 13 + units.len() * 2);
                assert_eq!(
                    u32::from_le_bytes(data[9..13].try_into().unwrap()),
                    u32::try_from(units.len()).unwrap()
                );
                assert_eq!(
                    &data[13..end],
                    units
                        .into_iter()
                        .flat_map(u16::to_le_bytes)
                        .collect::<Vec<_>>()
                );
                assert_eq!(&data[end..], suffix);
                assert_eq!(component_label(0x46, &data).unwrap(), (new, end));
            }
        }
    }
}

#[test]
fn malformed_caption_counts_are_bounded_and_replacement_is_atomic() {
    for count in [256_u32, 0x8000_0000, u32::MAX] {
        let mut data = modern("R", &[3, 0, 0xaa, 0xbb]);
        data[9..13].copy_from_slice(&count.to_le_bytes());
        assert!(component_label(0x46, &data).is_none());
        let before = data.clone();
        assert!(replace_component_label(0x46, &mut data, "R1").is_err());
        assert_eq!(data, before);
    }
}

#[test]
fn a_known_modern_component_with_an_incomplete_caption_is_refused_by_name() {
    let mut data = modern("R", &[0, 0, 2, 0, 0, 0]);
    data[9..13].copy_from_slice(&256_u32.to_le_bytes());
    let mut records = record(0x20a, 0x46, &data);
    records.extend(record(0xff, 0, &[]));
    let result = decode(&circuit(&records, false));
    assert!(
        result.is_err(),
        "an incomplete known caption was silently accepted"
    );
    assert!(result.unwrap_err().to_string().contains("0x020A"));
}

#[test]
fn legacy_caption_replacement_retains_its_short_string_contract_and_suffix() {
    let suffix = [0, 0, 0xaa, 0xbb, 3, 4];
    let mut data = vec![0; 9];
    data.extend([3, b'R', b'7', 0]);
    data.extend(suffix);
    let end = replace_component_label(0x43, &mut data, "R123").unwrap();
    assert_eq!(end, 15);
    assert_eq!(&data[9..end], &[5, b'R', b'1', b'2', b'3', 0]);
    assert_eq!(&data[end..], suffix);
    assert_eq!(
        component_label(0x43, &data).unwrap(),
        ("R123".to_owned(), end)
    );
    for label in ["R".repeat(256), "R🔬".to_owned()] {
        let before = data.clone();
        assert!(replace_component_label(0x43, &mut data, &label).is_err());
        assert_eq!(data, before);
    }
}

#[test]
fn native_creation_places_explicit_common_fields_after_the_counted_caption() {
    for kind in ["R", "C", "L", "IS", "VS", "IG", "VG"] {
        let mut sheet = Sheet::default();
        let id = sheet.place(kind, Point::new(4, 5));
        sheet.set_value(id, "1");
        let part = &sheet.document().parts()[0];
        let record = crate::schematic_file::encode_new_component(part, sheet.document()).unwrap();
        let count =
            usize::try_from(u32::from_le_bytes(record.data[9..13].try_into().unwrap())).unwrap();
        assert_eq!(count, part.label.encode_utf16().count());
        let end = 13 + count * 2;
        assert_eq!(&record.data[end..end + 6], &[0, 0, 2, 0, 0, 0]);
        let mut at = end + 6;
        let identity = crate::schematic_file::read_obss_string(&record.data, &mut at).unwrap();
        assert!(identity.starts_with("T_TIARA_"));
        assert!(
            !crate::schematic_file::read_obss_string(&record.data, &mut at)
                .unwrap()
                .is_empty()
        );
        let reopened =
            crate::schematic_file::decode_component(record.tag, record.version, &record.data)
                .unwrap();
        assert_eq!(reopened.label, part.label);
        assert_eq!(reopened.value, "1");
        assert!(
            crate::schematic_file::read_native_properties(
                record.tag,
                record.version,
                &record.data[end..],
            )
            .0
            .is_ok(),
            "{kind}"
        );
    }
}

#[test]
fn newly_written_stock_can_be_cleared_and_reopened_with_no_value() {
    let mut sheet = Sheet::default();
    let id = sheet.place("R", Point::new(4, 5));
    sheet.set_value(id, "1k");
    let (encoded, _) = checked::encode(sheet.document()).unwrap();

    let mut reopened = Sheet::holding(decode(&encoded).unwrap());
    let id = reopened.document().parts()[0].id;
    reopened.set_value(id, "");
    let (cleared, _) = checked::encode(reopened.document()).unwrap();
    assert!(decode(&cleared).unwrap().parts()[0].value.is_empty());
}

#[test]
fn placed_and_legacy_stock_generators_have_editable_signal_properties() {
    use std::collections::BTreeMap;

    use crate::schematic_document::{Pin, Rotation};
    use crate::schematic_file::{GeneratorSignal, GeneratorSignalKind, place_stock};
    use crate::symbol_library::{SymbolDrawing, SymbolLibrary};

    let mut body = vec![0, 0, 2, 0, 0, 0];
    body.extend(super::obss_string("T_TIARA_0000000000000001"));
    body.extend(super::obss_string("TIARA (VG)"));
    body.resize(109, 0);
    body.extend_from_slice(b"2m\0");
    body.resize(128, 0);
    let mut data = modern("EarlierVG", &body);
    data[8] = 5; // Legacy TIARA stored rotation and reflection in the outer flags.
    let mut records = super::record(0x0211, 0x46, &data);
    records.extend(super::record(0x00ff, 0, &[]));
    let legacy = super::circuit(&records, false);

    let mut symbols = SymbolLibrary::holding(
        "DEVICES",
        BTreeMap::from([(
            "16".into(),
            SymbolDrawing {
                designator: "VG".into(),
                figures: Vec::new(),
                pins: vec![
                    Pin::new("+", Point::new(0, 0)),
                    Pin::new("-", Point::new(5, 0)),
                ],
            },
        )]),
    );
    let mut placed = Sheet::default();
    place_stock(&mut placed, &mut symbols, "VG", Point::new(4, 5), "").unwrap();
    let earlier = Sheet::holding(decode(&legacy).unwrap());
    assert_eq!(checked::encode(earlier.document()).unwrap().0, legacy);

    for (mut sheet, bias, rotation, mirrored) in [
        (placed, "0", Rotation::None, false),
        (earlier, "2m", Rotation::Quarter, true),
    ] {
        let part = &sheet.document().parts()[0];
        assert_eq!(part.value, bias);
        assert_eq!((part.rotation, part.mirrored), (rotation, mirrored));
        assert_eq!(
            part.native_generator_signal().unwrap(),
            GeneratorSignal {
                kind: GeneratorSignalKind::UnitStep,
                values: vec!["1".into(), "0".into()],
            }
        );
        let edited = GeneratorSignal {
            kind: GeneratorSignalKind::Sine,
            values: vec!["2".into(), "1k".into(), "0".into()],
        };
        assert!(
            sheet
                .set_properties_with_signal(part.id, part.label.clone(), bias.into(), Some(&edited))
                .unwrap()
        );
        let (encoded, _) = checked::encode(sheet.document()).unwrap();
        let reopened = decode(&encoded).unwrap();
        let part = &reopened.parts()[0];
        assert_eq!(part.value, bias);
        assert_eq!((part.rotation, part.mirrored), (rotation, mirrored));
        assert_eq!(part.native_generator_signal(), Some(edited));
    }
}

#[test]
fn legacy_owned_capacitor_rewrites_its_record_when_only_startup_changes() {
    use crate::schematic_file::{ComponentFault, StorageStartup};

    let mut body = vec![0, 0, 2, 0, 0, 0];
    let identity = super::obss_string("T_TIARA_00000000000002A7");
    body.extend_from_slice(&identity);
    body.extend(super::obss_string("TIARA_CAPACITOR_DEFAULTC"));
    body.resize(109, 0);
    body.extend_from_slice(b"1u\0");
    body.resize(128, 0);
    let mut capacitor = modern("C1", &body);
    capacitor[..9].copy_from_slice(&[17, 0, 0xfe, 0xff, 13, 27, 8, 201, 0xa0]);
    let mut records = super::record(0x020b, 0x46, &capacitor);
    records.extend(super::record(0x00ff, 0, &[]));
    let source = super::circuit(&records, false);

    let mut sheet = Sheet::holding(decode(&source).unwrap());
    let part = &sheet.document().parts()[0];
    assert_eq!(part.value, "1u");
    assert_eq!(part.native_storage_startup().unwrap().value, "0");
    assert_eq!(checked::encode(sheet.document()).unwrap().0, source);
    // The old padded stock template has no property array. A fault edit
    // alone must trigger the same safe upgrade as a startup change.
    let mut faulted = sheet.clone();
    assert!(
        faulted
            .set_passive_properties(
                part.id,
                part.label.clone(),
                part.value.clone(),
                None,
                ComponentFault::Open
            )
            .unwrap()
    );
    let upgraded = decode(&checked::encode(faulted.document()).unwrap().0).unwrap();
    let upgraded = &upgraded.parts()[0];
    assert_eq!(upgraded.editable_fault(), Some(ComponentFault::Open));
    assert_eq!(
        upgraded.native_storage_startup(),
        part.native_storage_startup()
    );
    assert_eq!(upgraded.value, part.value);
    let preset = StorageStartup {
        enabled: true,
        value: "250m".into(),
    };
    assert!(
        sheet
            .set_properties_with_parameters_in(
                part.id,
                part.label.clone(),
                part.value.clone(),
                None,
                Some(&preset),
                None,
            )
            .unwrap()
    );

    let (encoded, _) = checked::encode(sheet.document()).unwrap();
    let container = decode_container(&encoded).unwrap();
    assert!(container.records.iter().any(|record| {
        record.tag == 0x020b
            && record.version == 0x47
            && record.data[..9] == capacitor[..9]
            && record
                .data
                .windows(identity.len())
                .any(|field| field == identity)
    }));
    let reopened = decode(&encoded).unwrap();
    assert_eq!(reopened.parts()[0].native_storage_startup(), Some(preset));
    assert_eq!(reopened.parts()[0].value, "1u");
}

#[test]
fn actual_native_caption_renames_preserve_the_entire_suffix_and_component_state() {
    let input = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc");
    let source = std::fs::read(input).unwrap();
    let original = decode_container(&source).unwrap();
    let installation = std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from);
    let installed = installation.is_some();
    let mut symbols = crate::symbol_library::SymbolLibrary::at(installation);
    let document = crate::schematic_file::decode_with_symbols(&source, Some(&mut symbols)).unwrap();
    for (tag, label) in [
        (0x20a, "R".repeat(300)),
        (0x20b, "Ω🔬C".to_owned()),
        (0x20c, "L123".to_owned()),
    ] {
        let mut sheet = Sheet::holding(document.clone());
        let part = sheet
            .document()
            .parts()
            .iter()
            .find(|part| sheet.document().native_component_class(part.id) == Some(tag))
            .unwrap()
            .clone();
        if installed {
            assert!(!part.pins.is_empty());
        }
        sheet.rename(part.id, &label);
        let folder =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.temp/native-caption-contract");
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(format!("{}-{tag}.tsc", std::process::id()));
        write(&path, &mut sheet).unwrap();
        let saved = std::fs::read(&path).unwrap();
        let encoded = decode_container(&saved).unwrap();
        let old = original
            .records
            .iter()
            .find(|record| record.tag == tag)
            .unwrap();
        let new = encoded
            .records
            .iter()
            .find(|record| record.tag == tag)
            .unwrap();
        let old_end = 13
            + usize::try_from(u32::from_le_bytes(old.data[9..13].try_into().unwrap())).unwrap() * 2;
        let new_end = 13 + label.encode_utf16().count() * 2;
        assert_eq!(&new.data[..9], &old.data[..9]);
        assert_eq!(&new.data[new_end..], &old.data[old_end..]);
        assert_eq!(new.data.len(), old.data.len() - old_end + new_end);
        assert_eq!(new.version, old.version);
        let reopened = crate::schematic_file::read_with_symbols(&path, &mut symbols).unwrap();
        let actual = reopened
            .parts()
            .iter()
            .find(|part| part.label == label)
            .unwrap();
        assert_eq!(actual.kind, part.kind);
        assert_eq!(actual.at, part.at);
        assert_eq!(actual.rotation, part.rotation);
        assert_eq!(actual.mirrored, part.mirrored);
        assert_eq!(actual.value, part.value);
        assert_eq!(actual.pins, part.pins);
        assert_eq!(actual.pin_places(), part.pin_places());
        assert_eq!(reopened.native_component_class(actual.id), Some(tag));
        assert!(!sheet.is_modified());
        std::fs::remove_file(path).unwrap();
    }
}
