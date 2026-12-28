use super::{
    Point, Sheet, checked, circuit, decode, decode_container, embedded_circuit, macro_component,
    obss_string, record,
};
use crate::schematic_document::{HISTORY_DEPTH, Id};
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
    let mut data = vec![0; 9];
    data.extend(2_u32.to_le_bytes());
    data.extend([b'Q', 0, b'1', 0]);
    data.extend([0; 6]);
    data.extend(obss_string("sample"));
    data.extend(obss_string("SOT23 (Q)"));
    data.extend([0; 8]); // Flags and empty first index list.
    data.extend(u32::try_from(rows.len()).unwrap().to_le_bytes());
    for row in rows {
        data.extend(obss_string(row));
        data.extend([0; 4]);
    }
    data.push(0);
    data.extend(1_u32.to_le_bytes());
    data.extend([0; 5]); // Footprint index and empty pin swaps.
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
    assert!(sheet.set_bom_parameters(id, replacement()).unwrap());
    let saved = checked::encode(&sheet.project_document()).unwrap().0;
    let reopened = decode(&saved).unwrap();
    let inner = reopened
        .macro_body(first)
        .unwrap()
        .macro_body(child)
        .unwrap();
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
            .apply_bom_parameters(&before, id, replacement())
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
