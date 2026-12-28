use std::collections::BTreeMap;

use super::{checked, decode, decode_container, encode_container, example};
use crate::schematic_document::{Document, Id, Part, Point, Sheet};
use crate::schematic_file::{
    ComponentFault, StorageStartup, decode_clipboard, encode_clipboard, new_document, place_stock,
};
use crate::stock_components::{CHARGED_CAPACITOR_TAG, ENERGY_STORING_INDUCTOR_TAG};
use crate::symbol_library::{DEFAULT_LIBRARY, SymbolLibrary, native_fallback};

fn first(document: &Document, tag: u16) -> &Part {
    document
        .parts()
        .iter()
        .find(|p| document.native_component_class(p.id) == Some(tag))
        .unwrap()
}

fn change(sheet: &mut Sheet, part: &Part, fault: ComponentFault) -> Result<bool, String> {
    sheet.set_passive_properties(part.id, part.label.clone(), part.value.clone(), None, fault)
}

#[test]
fn fault_only_edits_change_just_the_mode_and_participate_in_history() {
    for (name, tag) in [
        ("analog/rlc.tsc", 0x020a),
        ("analog/rlc.tsc", 0x020b),
        ("analog/rlc.tsc", 0x020c),
        ("analog/legacy-34-c2.tsc", 0x020b),
        ("analog/energy-c.tsc", CHARGED_CAPACITOR_TAG),
        ("analog/energy-l.tsc", ENERGY_STORING_INDUCTOR_TAG),
    ] {
        let mut original = decode_container(&example(name)).unwrap();
        let record = original.records.iter_mut().find(|r| r.tag == tag).unwrap();
        // Exercise both the older unflagged layout and the optional property
        // state byte. The state is independent of the selected fault enum.
        let last = record.data.len() - 1;
        if record.version >= 0x35 {
            record.data[last - 1] = 1;
        }
        record.data[last] = 0;
        let source = encode_container(&original).unwrap();
        let mut sheet = Sheet::holding(decode(&source).unwrap());
        let part = first(sheet.document(), tag).clone();
        assert_eq!(
            part.editable_fault(),
            Some(ComponentFault::Normal),
            "{name}"
        );
        assert!(change(&mut sheet, &part, ComponentFault::Normal).unwrap());
        assert!(!sheet.can_undo());
        for (byte, fault) in [(1, ComponentFault::Open), (2, ComponentFault::Short)] {
            assert!(change(&mut sheet, &part, fault).unwrap());
            assert!(sheet.is_modified());
            assert_eq!(first(sheet.document(), tag).component_fault(), Some(fault));
            assert!(change(&mut sheet, &part, fault).unwrap());
            let saved = checked::encode(sheet.document()).unwrap().0;
            let mut records = decode_container(&saved).unwrap().records;
            let edited = records.iter_mut().find(|r| r.tag == tag).unwrap();
            assert_eq!(edited.data[last], byte);
            edited.data[last] = 0;
            assert_eq!(records, original.records, "{name}");
            let mut reopened = Sheet::holding(decode(&saved).unwrap());
            assert_eq!(
                first(reopened.document(), tag).editable_fault(),
                Some(fault)
            );
            let edited = first(reopened.document(), tag).clone();
            assert!(change(&mut reopened, &edited, ComponentFault::Normal).unwrap());
            let reset = checked::encode(reopened.document()).unwrap().0;
            assert_eq!(decode_container(&reset).unwrap().records, original.records);
            sheet.undo();
            assert!(!sheet.can_undo());
            assert!(!sheet.is_modified());
            assert_eq!(checked::encode(sheet.document()).unwrap().0, source);
            sheet.redo();
            assert_eq!(first(sheet.document(), tag).editable_fault(), Some(fault));
            sheet.undo();
        }
    }
}

#[test]
fn label_nominal_startup_and_fault_are_one_native_edit() {
    for (name, tag) in [
        ("analog/rlc.tsc", 0x020b),
        ("analog/rlc.tsc", 0x020c),
        ("analog/energy-c.tsc", CHARGED_CAPACITOR_TAG),
        ("analog/energy-l.tsc", ENERGY_STORING_INDUCTOR_TAG),
    ] {
        let source = example(name);
        let mut sheet = Sheet::holding(decode(&source).unwrap());
        let part = first(sheet.document(), tag).clone();
        let apply = |sheet: &mut Sheet, startup: &StorageStartup| {
            sheet.set_passive_properties(
                part.id,
                "X48".into(),
                "0.25".into(),
                Some(startup),
                ComponentFault::Short,
            )
        };
        let mut startup = StorageStartup {
            enabled: true,
            value: "invalid(".into(),
        };
        assert!(apply(&mut sheet, &startup).is_err());
        assert!(!sheet.can_undo());
        assert_eq!(first(sheet.document(), tag), &part);
        startup.value = "0.0025".into();
        assert!(apply(&mut sheet, &startup).unwrap());
        let saved = checked::encode(sheet.document()).unwrap().0;
        let reopened = decode(&saved).unwrap();
        let edited = first(&reopened, tag);
        assert_eq!(edited.label, "X48");
        assert_eq!(edited.value, "0.25");
        assert_eq!(edited.native_storage_startup(), Some(startup));
        assert_eq!(edited.editable_fault(), Some(ComponentFault::Short));
        sheet.undo();
        assert!(!sheet.can_undo());
        assert_eq!(checked::encode(sheet.document()).unwrap().0, source);
    }
}

#[test]
fn unknown_mode_state_or_trailing_bytes_are_never_reinterpreted_as_faults() {
    for (state, tail) in [(0, &[3][..]), (0, &[255]), (2, &[1]), (0, &[0, 1])] {
        let mut records = decode_container(&example("analog/rlc.tsc")).unwrap();
        let record = records
            .records
            .iter_mut()
            .find(|r| r.tag == 0x020a)
            .unwrap();
        assert!(record.version >= 0x35);
        record.data.truncate(record.data.len() - 2);
        record.data.push(state);
        record.data.extend(tail);
        let source = encode_container(&records).unwrap();
        let mut sheet = Sheet::holding(decode(&source).unwrap());
        let part = first(sheet.document(), 0x020a).clone();
        assert_eq!(part.editable_fault(), None);
        assert!(change(&mut sheet, &part, ComponentFault::Normal).is_err());
        assert!(!sheet.can_undo());
        assert_eq!(checked::encode(sheet.document()).unwrap().0, source);
    }
}

#[test]
fn sources_drafts_missing_and_locked_parts_cannot_acquire_passive_faults() {
    let mut draft = Sheet::default();
    draft.place("R", Point::new(0, 0));
    let resistor = draft.document().parts()[0].clone();
    assert_eq!(resistor.editable_fault(), None);
    assert!(change(&mut draft, &resistor, ComponentFault::Open).is_err());

    let mut sheet = Sheet::holding(decode(&example("analog/rlc.tsc")).unwrap());
    let source = first(sheet.document(), 0x0211).clone();
    assert_eq!(source.editable_fault(), None);
    assert!(change(&mut sheet, &source, ComponentFault::Open).is_err());
    let mut part = first(sheet.document(), 0x020a).clone();
    sheet.select(part.id, false);
    sheet.set_selection_locked(true);
    assert!(!change(&mut sheet, &part, ComponentFault::Open).unwrap());
    part.id = Id::none();
    assert!(!change(&mut sheet, &part, ComponentFault::Open).unwrap());
    sheet.undo();
    assert!(!sheet.can_undo());
}

#[test]
fn unsaved_stock_passives_keep_faults_on_local_and_native_clipboard_paste() {
    let mut symbols = SymbolLibrary::holding(
        DEFAULT_LIBRARY,
        BTreeMap::from([
            ("37".into(), native_fallback(0x020b).unwrap().clone()),
            ("38".into(), native_fallback(0x020c).unwrap().clone()),
        ]),
    );
    for kind in ["R", "C", "L", "ChargedCapacitor", "EnergyStoringInductor"] {
        let mut sheet = Sheet::holding(new_document().unwrap());
        let id = place_stock(&mut sheet, &mut symbols, kind, Point::new(10, 10), "1m").unwrap();
        let part = sheet.document().parts()[0].clone();
        let startup = part.native_storage_startup().map(|_| StorageStartup {
            enabled: true,
            value: "0.5".into(),
        });
        assert!(
            sheet
                .set_passive_properties(
                    id,
                    part.label,
                    part.value,
                    startup.as_ref(),
                    ComponentFault::Open
                )
                .unwrap()
        );
        sheet.select(id, false);
        sheet.capture_selection().unwrap();
        let bytes = encode_clipboard(sheet.clipboard()).unwrap();
        let offset = Point::new(0, 10);
        let mut draft = Sheet::default();
        draft.set_clipboard(sheet.clipboard().clone());
        assert!(draft.paste_selection_checked(offset).is_err());
        assert!(!draft.can_undo());

        sheet.paste_selection_checked(offset).unwrap();
        sheet.set_clipboard(decode_clipboard(&bytes, Some(&mut symbols)).unwrap());
        sheet.paste_selection_checked(Point::new(0, 20)).unwrap();
        assert_eq!(sheet.document().parts().len(), 3);
        for copy in sheet.document().parts() {
            assert_eq!(copy.editable_fault(), Some(ComponentFault::Open), "{kind}");
            assert_eq!(copy.native_storage_startup(), startup);
        }
        let pasted = sheet.document().parts()[2].clone();
        assert!(change(&mut sheet, &pasted, ComponentFault::Short).unwrap());
        let saved = checked::encode(sheet.document()).unwrap().0;
        let reopened = decode(&saved).unwrap();
        for copy in reopened.parts() {
            let expected = if copy.label == pasted.label {
                ComponentFault::Short
            } else {
                ComponentFault::Open
            };
            assert_eq!(copy.editable_fault(), Some(expected));
            assert_eq!(copy.native_storage_startup(), startup);
        }
    }
}
