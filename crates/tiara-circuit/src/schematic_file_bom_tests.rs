use super::{
    Point, Sheet, checked, circuit, decode, decode_container, embedded_circuit, macro_component,
    obss_string, record,
};
use crate::schematic_document::{FootprintChange, HISTORY_DEPTH, Id};
use crate::schematic_file::{
    ComponentFault, StorageStartup, decode_clipboard, encode_clipboard, new_document, place_stock,
};
use crate::symbol_library::SymbolLibrary;

const ROWS: [&str; 5] = ["2|Alpha", "7|Retained", "0|Beta", "3|Gamma", "1|Delta"];

fn original() -> [String; 4] {
    ["Beta", "Delta", "Alpha", "Gamma"].map(str::to_owned)
}

fn replacement() -> [String; 4] {
    ["Müller", "", "Bin|22", "€3.50"].map(str::to_owned)
}

// An independently authored revision 0x44 common header. Values are keyed
// inside the strings, not by their order or their companion integers.
fn component(tag: u16, rows: &[&str]) -> Vec<u8> {
    package_record(tag, rows, "SOT23", 1, &[])
}

fn package_record(
    tag: u16,
    rows: &[&str],
    footprint: &str,
    unit: u32,
    swaps: &[(&str, u32)],
) -> Vec<u8> {
    let mut data = vec![0; 9];
    data.extend(2_u32.to_le_bytes());
    data.extend([b'Q', 0, b'1', 0]);
    data.extend([0; 6]);
    data.extend(obss_string("sample"));
    data.extend(obss_string(&format!("{footprint} (Q)")));
    data.extend([0; 8]); // Flags and empty first index list.
    data.extend(u32::try_from(rows.len()).unwrap().to_le_bytes());
    for row in rows {
        data.extend(obss_string(row));
        data.extend([0; 4]);
    }
    data.push(0);
    data.extend(unit.to_le_bytes());
    data.push(0); // Footprint index.
    data.extend(u32::try_from(swaps.len()).unwrap().to_le_bytes());
    for (pairs, trailer) in swaps {
        data.extend(obss_string(pairs));
        data.extend(trailer.to_le_bytes());
    }
    data.extend([0; 21]);
    data.extend(obss_string(""));
    data.extend([0; 6]);
    data.extend(obss_string(""));
    data.push(1);
    data.extend_from_slice(b"opaque model data");
    record(tag, 0x44, &data)
}

fn fixture(mut records: Vec<u8>) -> Vec<u8> {
    records.extend(record(0xff, 0, &[]));
    circuit(&records, true)
}

// Deliberately non-canonical order inside each row. Neither the order nor
// the independent four-byte trailer can be recovered from a logical map.
const SWAPS: [(&str, u32); 2] = [("3:3,2:1,1:2,", 0x7654_3210), ("2:2,3:1,1:3,", 0xaaff_0042)];

fn paired_units(footprint: &str) -> Vec<u8> {
    let mut records = package_record(0x0229, &ROWS, footprint, 1, &SWAPS);
    records.extend(package_record(0x0229, &[], footprint, 2, &SWAPS[..1]));
    fixture(records)
}

#[test]
fn module_name_cannot_bypass_unit_and_owner_checks() {
    let source = fixture(package_record(0x0229, &[], "SOT23", 2, &[]));
    let mut sheet = Sheet::holding(decode(&source).unwrap());
    let part = &sheet.document().parts()[0];
    let id = part.id;
    assert!(sheet.document().has_package_units(part));
    assert!(sheet.set_module_name(id, "SOIC").is_err());
    let change = FootprintChange {
        id,
        previous: "SOT23".into(),
        footprint: "SOIC".into(),
    };
    assert!(sheet.set_footprints(&[change]).is_err());
    assert!(!sheet.can_undo());
    assert_eq!(checked::encode(sheet.document()).unwrap().0, source);
}

#[test]
fn checked_replacement_preserves_units_swap_order_and_trailers() {
    let source = paired_units("SOT23");
    let mut sheet = Sheet::holding(decode(&source).unwrap());
    let id = sheet.document().parts()[0].id;
    let edits = [FootprintChange {
        id,
        previous: "SOT23".into(),
        footprint: "Larger housing".into(),
    }];
    assert!(sheet.set_module_name(id, "Larger housing").is_err());
    assert!(sheet.set_footprints(&edits).is_err());
    assert_eq!(
        sheet.set_footprints_checked(&edits, |checks| {
            assert_eq!(checks.len(), 2);
            assert_eq!(checks[1].previous.id.unit, 2);
            Err("Missing second unit")
        }),
        Err("Missing second unit")
    );
    assert!(!sheet.can_undo());
    assert_eq!(checked::encode(sheet.document()).unwrap().0, source);

    sheet
        .set_footprints_checked(&edits, |checks| -> Result<(), &'static str> {
            for check in checks {
                let mut expected = check.previous.clone();
                "Larger housing".clone_into(&mut expected.id.footprint);
                assert_eq!(check.replacement, expected);
            }
            Ok(())
        })
        .unwrap();
    let saved = checked::encode(sheet.document()).unwrap().0;
    let expected = paired_units("Larger housing");
    assert_eq!(
        decode_container(&saved).unwrap().records,
        decode_container(&expected).unwrap().records
    );
    let opened = decode(&saved).unwrap();
    for (part, (unit, count)) in opened.parts().iter().zip([(1, 2), (2, 1)]) {
        assert_eq!(part.native_module_name(), Some("Larger housing"));
        assert!(!part.module_name_editable());
        let package = part.native_package_selection().unwrap();
        assert_eq!(package.id.unit, unit);
        assert_eq!(package.permutations.len(), count);
    }
    sheet.undo();
    assert!(!sheet.can_undo());
    assert_eq!(checked::encode(sheet.document()).unwrap().0, source);
    sheet.redo();
    assert_eq!(checked::encode(sheet.document()).unwrap().0, saved);
}

#[test]
fn malformed_swap_stays_opaque_while_bom_changes() {
    let malformed = [("1:2,2:2,", 0x9988_7766)];
    let source = fixture(package_record(0x0229, &ROWS, "SOT23", 1, &malformed));
    let mut sheet = Sheet::holding(decode(&source).unwrap());
    let part = &sheet.document().parts()[0];
    let id = part.id;
    assert!(part.native_package_selection().is_none());
    assert!(!part.module_name_editable());
    assert!(sheet.document().footprints().next().is_none());
    assert!(sheet.set_bom_parameters(id, replacement()).unwrap());
    let saved = checked::encode(sheet.document()).unwrap().0;
    let opened = decode(&saved).unwrap();
    assert_eq!(
        opened.parts()[0].native_bom_parameters(),
        Some(&replacement())
    );
    let mut row = obss_string(malformed[0].0);
    row.extend(malformed[0].1.to_le_bytes());
    let data = &decode_container(&saved).unwrap().records[0].data;
    assert!(data.windows(row.len()).any(|bytes| bytes == row));
}

#[test]
fn package_writer_rejects_rebinding_an_existing_swap_table() {
    use crate::schematic_file::properties;

    let source = paired_units("SOT23");
    let mut sheet = Sheet::holding(decode(&source).unwrap());
    let part = &sheet.document().parts()[0];
    let id = part.id;
    let original = part.native_package_selection().unwrap().clone();
    let mut owner = original.clone();
    owner.id.component.push('X');
    let mut unit = original.clone();
    unit.id.unit = 3;
    let mut reversed = original.clone();
    reversed.permutations.reverse();
    let mut dropped = original;
    dropped.permutations.clear();
    let before = decode_container(&source).unwrap().records.remove(0);
    assert_eq!(before.tag, 0x0229);
    for invalid in [owner, unit, reversed, dropped] {
        sheet.load_native_package(id, invalid);
        let mut record = before.clone();
        assert!(properties::write_package(&mut record, &sheet.document().parts()[0]).is_err());
        assert_eq!(record, before);
    }
}

#[test]
fn module_name_changes_only_the_counted_prefix_and_preserves_its_owner() {
    let bytes = fixture(component(0x022d, &ROWS));
    let mut sheet = Sheet::holding(decode(&bytes).unwrap());
    let part = &sheet.document().parts()[0];
    assert_eq!(part.native_module_name(), Some("SOT23"));
    assert!(part.module_name_editable());
    let id = part.id;
    assert!(sheet.set_module_name(id, "SOT23").unwrap());
    for bad in ["", "R (X)", " SO8", "a\0b", "Ω", &"X".repeat(251)] {
        assert!(sheet.set_module_name(id, bad).is_err());
    }
    assert!(!sheet.can_undo());
    assert_eq!(checked::encode(sheet.document()).unwrap().0, bytes);
    assert!(sheet.set_module_name(id, "SOT-223").unwrap());
    assert!(sheet.is_modified());
    let saved = checked::encode(sheet.document()).unwrap().0;
    let mut expected = decode_container(&bytes).unwrap().records;
    let data = &mut expected.iter_mut().find(|r| r.tag == 0x022d).unwrap().data;
    let previous = obss_string("SOT23 (Q)");
    let start = data
        .windows(previous.len())
        .position(|s| s == previous)
        .unwrap();
    data.splice(start..start + previous.len(), obss_string("SOT-223 (Q)"));
    assert_eq!(decode_container(&saved).unwrap().records, expected);
    let opened = decode(&saved).unwrap();
    let edited = &opened.parts()[0];
    assert_eq!(edited.native_module_name(), Some("SOT-223"));
    let assignment = edited.native_package().unwrap();
    assert_eq!(assignment.component, "Q");
    assert_eq!(assignment.unit, 1);
    assert_eq!(assignment.footprint, "SOT-223");
    assert_eq!(edited.native_bom_parameters(), Some(&original()));
    sheet.undo();
    assert!(!sheet.can_undo());
    assert_eq!(checked::encode(sheet.document()).unwrap().0, bytes);
    sheet.redo();
    assert_eq!(
        sheet.document().parts()[0].native_module_name(),
        Some("SOT-223")
    );
}

#[test]
fn module_names_without_standard_package_id_preserve_the_exact_suffix() {
    for (saved, prefix, suffix) in [
        ("Non Std", "Non Std", ""),
        ("  SO-8  (Custom Q) ", "SO-8", "  (Custom Q) "),
        ("NOPCB (Q)", "NOPCB", " (Q)"),
    ] {
        let mut data = component(0x0229, &ROWS)[8..].to_vec();
        let initial = obss_string("SOT23 (Q)");
        let start = data
            .windows(initial.len())
            .position(|s| s == initial)
            .unwrap();
        data.splice(start..start + initial.len(), obss_string(saved));
        let source = fixture(record(0x0229, 0x44, &data));
        let mut sheet = Sheet::holding(decode(&source).unwrap());
        let id = sheet.document().parts()[0].id;
        assert_eq!(
            sheet.document().parts()[0].native_module_name(),
            Some(prefix)
        );
        assert!(sheet.set_module_name(id, "Müller").unwrap());
        let encoded = checked::encode(sheet.document()).unwrap().0;
        let reopened = decode(&encoded).unwrap();
        assert_eq!(reopened.parts()[0].native_module_name(), Some("Müller"));
        let mut name = b"M\xfcller".to_vec();
        name.extend(suffix.as_bytes());
        name.push(0);
        let records = decode_container(&encoded).unwrap().records;
        assert!(
            records
                .iter()
                .any(|r| r.data.windows(name.len()).any(|s| s == name))
        );
        sheet.select(id, false);
        sheet.capture_selection().unwrap();
        let mut draft = Sheet::default();
        draft.set_clipboard(sheet.clipboard().clone());
        assert!(draft.paste_selection_checked(Point::new(1, 1)).is_err());
        assert!(!draft.can_undo());
    }
}

#[test]
fn module_name_refuses_opaque_records_and_preserves_swaps_through_other_edits() {
    let mut data = component(0x0229, &[])[8..].to_vec();
    let swaps = 9
        + 4
        + 4
        + 6
        + obss_string("sample").len()
        + obss_string("SOT23 (Q)").len()
        + 8
        + 4
        + 1
        + 4
        + 1;
    let mut rows = 1_u32.to_le_bytes().to_vec();
    rows.extend(obss_string("1:2,2:1,"));
    rows.extend([7, 6, 5, 4]);
    data.splice(swaps..swaps + 4, rows.clone());
    let mut sheet = Sheet::holding(decode(&fixture(record(0x0229, 0x44, &data))).unwrap());
    let part = &sheet.document().parts()[0];
    assert_eq!(part.native_module_name(), Some("SOT23"));
    assert!(!part.module_name_editable());
    let id = part.id;
    assert!(sheet.set_module_name(id, "SOT-223").is_err());
    assert!(!sheet.can_undo());
    assert!(sheet.set_bom_parameters(id, replacement()).unwrap());
    let encoded = checked::encode(sheet.document()).unwrap().0;
    assert!(
        decode_container(&encoded)
            .unwrap()
            .records
            .iter()
            .any(|r| r.data.windows(rows.len()).any(|s| s == rows))
    );
    let invalid = fixture(record(0x0229, 0x44, &data[..swaps + 2]));
    let mut sheet = Sheet::holding(decode(&invalid).unwrap());
    let part = &sheet.document().parts()[0];
    assert!(part.native_module_name().is_none());
    let id = part.id;
    assert!(sheet.set_module_name(id, "SOIC").is_err());
    assert_eq!(checked::encode(sheet.document()).unwrap().0, invalid);
}

#[test]
fn stock_module_name_and_footprint_list_update_the_same_physical_assignment() {
    let mut sheet = Sheet::holding(new_document().unwrap());
    let id = place_stock(
        &mut sheet,
        &mut SymbolLibrary::at(None),
        "R",
        Point::new(4, 5),
        "",
    )
    .unwrap();
    assert_eq!(sheet.document().parts()[0].native_module_name(), Some(""));
    assert!(sheet.set_module_name(id, "R0805").unwrap());
    assert_eq!(
        sheet.document().footprints().next().unwrap().footprint,
        "R0805"
    );
    sheet
        .set_footprints(&[FootprintChange {
            id,
            previous: "R0805".into(),
            footprint: "R1206".into(),
        }])
        .unwrap();
    let encoded = checked::encode(sheet.document()).unwrap().0;
    let mut sheet = Sheet::holding(decode(&encoded).unwrap());
    let part = &sheet.document().parts()[0];
    assert_eq!(part.native_module_name(), Some("R1206"));
    let id = part.id;
    assert!(sheet.set_module_name(id, "NOPCB").unwrap());
    let encoded = checked::encode(sheet.document()).unwrap().0;
    let opened = decode(&encoded).unwrap();
    let part = &opened.parts()[0];
    assert_eq!(part.native_module_name(), Some("NOPCB"));
    assert!(part.native_package().is_none());
    assert!(part.value.is_empty());
}

#[test]
fn keyed_fields_are_separate_from_package_model_and_unrelated_keys() {
    for tag in [0x0229, 0x022d] {
        let bytes = fixture(component(tag, &ROWS));
        let mut sheet = Sheet::holding(decode(&bytes).unwrap());
        let part = &sheet.document().parts()[0];
        let id = part.id;
        let package = part.native_package_selection().unwrap().clone();
        assert_eq!(part.native_bom_parameters(), Some(&original()));
        assert!(sheet.set_bom_parameters(id, original()).unwrap());
        assert!(!sheet.can_undo());
        assert_eq!(checked::encode(sheet.document()).unwrap().0, bytes);

        assert!(sheet.set_bom_parameters(id, replacement()).unwrap());
        assert!(sheet.is_modified());
        let saved = checked::encode(sheet.document()).unwrap().0;
        let saved_records = decode_container(&saved).unwrap();
        let data = &saved_records
            .records
            .iter()
            .find(|r| r.tag == tag)
            .unwrap()
            .data;
        assert!(data.ends_with(b"opaque model data"));
        assert!(data.windows(10).any(|s| s == b"7|Retained"));
        let mut reopened = Sheet::holding(decode(&saved).unwrap());
        let part = &reopened.document().parts()[0];
        assert_eq!(part.native_bom_parameters(), Some(&replacement()));
        assert_eq!(part.native_package_selection(), Some(&package));
        let empty = <[String; 4]>::default();
        assert!(reopened.set_bom_parameters(id, empty.clone()).unwrap());
        let cleared = decode(&checked::encode(reopened.document()).unwrap().0).unwrap();
        assert_eq!(cleared.parts()[0].native_bom_parameters(), Some(&empty));

        sheet.undo();
        assert!(!sheet.can_undo());
        assert!(!sheet.is_modified());
        assert_eq!(checked::encode(sheet.document()).unwrap().0, bytes);
        assert!(
            sheet
                .apply_bom_parameters(&sheet.clone(), id, original())
                .unwrap()
        );
        assert!(sheet.can_redo());
        sheet.redo();
        assert_eq!(
            sheet.document().parts()[0].native_bom_parameters(),
            Some(&replacement())
        );
    }
}

#[test]
fn only_the_edited_macro_instance_changes_even_when_saving_from_inside_it() {
    let leaf = embedded_circuit(&component(0x022d, &ROWS));
    let branch = embedded_circuit(&macro_component("U3", &leaf));
    let mut roots = macro_component("U1", &branch);
    roots.extend(macro_component("U2", &branch));
    let bytes = fixture(roots);
    let mut sheet = Sheet::holding(decode(&bytes).unwrap());
    let first = sheet.part_called("U1").unwrap();
    let second = sheet.part_called("U2").unwrap();
    sheet.select(first, false);
    assert!(sheet.enter_macro());
    let child = sheet.part_called("U3").unwrap();
    sheet.select(child, false);
    let wrong_scope = sheet.clone();
    assert!(sheet.enter_macro());
    let id = sheet.part_called("Q1").unwrap();
    assert!(
        sheet
            .apply_bom_parameters(&wrong_scope, id, replacement())
            .is_err()
    );
    assert!(
        sheet
            .apply_material_properties(&sheet.clone(), id, Some(replacement()), Some("LED_1206"))
            .unwrap()
    );
    let saved = checked::encode(&sheet.project_document()).unwrap().0;
    let reopened = decode(&saved).unwrap();
    let inner = reopened
        .macro_body(first)
        .unwrap()
        .macro_body(child)
        .unwrap();
    assert_eq!(inner.parts()[0].native_module_name(), Some("LED_1206"));
    assert_eq!(
        inner.parts()[0].native_bom_parameters(),
        Some(&replacement())
    );
    assert_eq!(
        reopened.macro_body(second).unwrap().native_source(),
        Some(branch.as_slice())
    );
    assert!(sheet.leave_macro());
    assert!(sheet.leave_macro());
    sheet.undo();
    assert!(!sheet.is_modified());
    assert_eq!(checked::encode(sheet.document()).unwrap().0, bytes);
}

#[test]
fn combined_passive_properties_share_one_checkpoint_even_at_the_history_limit() {
    let mut sheet = Sheet::holding(new_document().unwrap());
    let id = place_stock(
        &mut sheet,
        &mut SymbolLibrary::at(None),
        "C",
        Point::new(4, 5),
        "1u",
    )
    .unwrap();
    for n in 1..=HISTORY_DEPTH {
        sheet.set_value(id, n.to_string());
    }
    let before = sheet.clone();
    let preset = StorageStartup {
        enabled: true,
        value: "0.375".into(),
    };
    assert!(
        sheet
            .set_passive_properties(
                id,
                "C105".into(),
                "22n".into(),
                Some(&preset),
                ComponentFault::Open
            )
            .unwrap()
    );
    assert!(
        sheet
            .apply_material_properties(&before, id, Some(replacement()), Some("C_0603"))
            .unwrap()
    );
    let saved = checked::encode(sheet.document()).unwrap().0;
    let reopened = decode(&saved).unwrap();
    let capacitor = &reopened.parts()[0];
    assert_eq!(capacitor.label, "C105");
    assert_eq!(capacitor.value, "22n");
    assert_eq!(capacitor.native_storage_startup(), Some(preset));
    assert_eq!(capacitor.editable_fault(), Some(ComponentFault::Open));
    assert_eq!(capacitor.native_bom_parameters(), Some(&replacement()));
    assert_eq!(capacitor.native_module_name(), Some("C_0603"));
    assert_eq!(capacitor.native_package().unwrap().component, "C");
    sheet.undo();
    assert!(sheet.document().same_contents(before.document()));
    for _ in 1..HISTORY_DEPTH {
        assert!(sheet.can_undo());
        sheet.undo();
    }
    assert!(!sheet.can_undo());
}

#[test]
fn new_stock_and_clipboard_round_trips_keep_independent_values() {
    for kind in ["R", "C", "L", "VG"] {
        let mut sheet = Sheet::holding(new_document().unwrap());
        let mut symbols = SymbolLibrary::at(None);
        let id = place_stock(&mut sheet, &mut symbols, kind, Point::new(4, 5), "1m").unwrap();
        assert!(
            sheet
                .apply_bom_parameters(&sheet.clone(), id, original())
                .unwrap()
        );
        let signal = sheet.document().parts()[0].native_generator_signal();
        sheet.select(id, false);
        sheet.capture_selection().unwrap();
        let bytes = encode_clipboard(sheet.clipboard()).unwrap();
        let mut draft = Sheet::default();
        draft.set_clipboard(sheet.clipboard().clone());
        assert!(draft.paste_selection_checked(Point::new(0, 5)).is_err());
        assert!(!draft.can_undo());
        sheet.paste_selection_checked(Point::new(0, 10)).unwrap();
        sheet.set_clipboard(decode_clipboard(&bytes, Some(&mut symbols)).unwrap());
        sheet.paste_selection_checked(Point::new(0, 20)).unwrap();
        let pasted = sheet.document().parts()[2].id;
        assert!(sheet.set_bom_parameters(pasted, replacement()).unwrap());
        let saved = checked::encode(sheet.document()).unwrap().0;
        let reopened = decode(&saved).unwrap();
        assert_eq!(reopened.parts().len(), 3);
        for (copy, values) in reopened
            .parts()
            .iter()
            .zip([original(), original(), replacement()])
        {
            assert_eq!(copy.native_bom_parameters(), Some(&values), "{kind}");
            assert_eq!(copy.native_generator_signal(), signal);
        }
    }
}

#[test]
fn unsupported_tables_and_invalid_edits_leave_history_and_source_untouched() {
    for data in [
        component(0x022d, &["0|first", "0|second"]),
        component(0x02fe, &ROWS),
    ] {
        let bytes = fixture(data);
        let mut sheet = Sheet::holding(decode(&bytes).unwrap());
        let part = &sheet.document().parts()[0];
        assert!(part.native_bom_parameters().is_none());
        let id = part.id;
        assert!(sheet.set_bom_parameters(id, original()).is_err());
        assert!(!sheet.can_undo());
        assert_eq!(checked::encode(sheet.document()).unwrap().0, bytes);
    }
    let mut sheet = Sheet::holding(decode(&fixture(component(0x0229, &ROWS))).unwrap());
    let id = sheet.document().parts()[0].id;
    for invalid in ["a".repeat(253), "line\nbreak".into(), "α".into()] {
        let mut values = original();
        values[2] = invalid;
        assert!(sheet.set_bom_parameters(id, values).is_err());
    }
    assert!(!sheet.set_bom_parameters(Id::none(), replacement()).unwrap());
    assert!(!sheet.can_undo());
    sheet.select(id, false);
    sheet.set_selection_locked(true);
    assert!(!sheet.set_bom_parameters(id, replacement()).unwrap());
    sheet.undo();
    assert!(!sheet.can_undo());
    assert_eq!(
        sheet.document().parts()[0].native_bom_parameters(),
        Some(&original())
    );
}
