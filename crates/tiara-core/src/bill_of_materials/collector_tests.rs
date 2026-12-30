use super::*;
use crate::schematic_document::{Pin, Point, Rotation, Sheet};

#[test]
fn stock_report_uses_document_types_and_values_and_excludes_non_materials() -> Result<(), String> {
    let mut sheet = Sheet::default();
    for kind in [
        "R",
        "C",
        "L",
        "GND",
        "VS",
        "IS",
        "VG",
        "IG",
        "Terminal",
        "Voltmeter",
        "Ammeter",
    ] {
        let id = sheet.place(kind, Point::new(0, 0));
        sheet.set_value(id, "1k");
    }
    sheet.clear_selection();
    let before = sheet.project_document();
    let records = from_document(sheet.document())?;
    assert_eq!(records.len(), 3);
    assert_eq!(
        records
            .iter()
            .map(|record| record.fields[0].as_str())
            .collect::<Vec<_>>(),
        ["R1", "C1", "L1"]
    );
    assert!(
        records
            .iter()
            .all(|record| record.fields[1] == "1k"
                && record.fields[2..].iter().all(String::is_empty))
    );
    assert!(before.same_contents(sheet.document()));
    Ok(())
}

#[test]
fn renamed_labels_do_not_turn_a_resistor_into_a_ground_or_source() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let id = sheet.place("R", Point::new(0, 0));
    sheet.set_properties(id, "GND".into(), "2k".into());
    let rows = from_document(sheet.document())?;
    assert_eq!(rows.len(), 1);
    assert_eq!(&rows[0].fields[..2], ["GND", "2k"]);
    Ok(())
}

#[test]
fn macro_instances_contribute_each_owned_body_and_respect_the_active_scope() -> Result<(), String> {
    let mut body = Sheet::default();
    body.place("R", Point::new(0, 0));
    body.place("GND", Point::new(1, 0));
    let mut sheet = Sheet::default();
    for x in 0..2 {
        let id = sheet.place("Macro", Point::new(x, 0));
        sheet.set_macro_body(id, body.project_document());
    }
    assert_eq!(from_document(sheet.document())?.len(), 2);
    let first = sheet.document().parts()[0].id;
    sheet.select(first, false);
    assert!(sheet.enter_macro());
    assert_eq!(from_document(sheet.document())?.len(), 1);
    Ok(())
}

#[test]
fn unknown_or_native_metadata_cannot_produce_a_partial_successful_report() {
    let mut sheet = Sheet::default();
    sheet.place("R", Point::new(0, 0));
    let unsupported = sheet.place("UnverifiedPart", Point::new(1, 0));
    assert!(
        from_document(sheet.document())
            .unwrap_err()
            .contains("UnverifiedPart1")
    );
    // Construct imported metadata through the public document format.
    let mut stored = serde_json::to_value(sheet.document()).unwrap();
    stored["native_classes"] = serde_json::json!([[unsupported.number(), 0x020b]]);
    let document = serde_json::from_value(stored.clone()).unwrap();
    assert!(
        from_document(&document)
            .unwrap_err()
            .contains("native Bill of Materials metadata")
    );
    // The exact native ground class is excluded without requiring BOM fields.
    stored["native_classes"] = serde_json::json!([[unsupported.number(), 0x0203]]);
    let document = serde_json::from_value(stored).unwrap();
    assert_eq!(from_document(&document).unwrap().len(), 1);
}

#[test]
fn recovered_exclusion_sets_leave_passive_and_macro_classes_available() {
    for class in [
        2, 3, 4, 5, 6, 7, 8, 0x0d, 0x0e, 0x0f, 0x10, 0x21, 0x22, 0x3a, 0x43, 0x62, 0x77, 0x95,
        0x96, 0xa0, 0xa4, 0xd9, 0xda, 0x3ec, 0x3fe, 0x45f, 0x4b0, 0x4b1, 0x28fd, 0x28fe, 0x28ff,
        0x2901, 0x2902,
    ] {
        assert!(excluded(class), "Class {class:#x}");
    }
    for class in [9, 10, 11, 12, 0x39, 0x40, 0x45] {
        assert!(!excluded(class));
    }
}

#[test]
fn malformed_text_is_refused_before_tabular_output() {
    let mut sheet = Sheet::default();
    let id = sheet.place("C", Point::new(0, 0));
    sheet.set_value(id, "1u\twrong column");
    assert!(
        from_document(sheet.document())
            .unwrap_err()
            .contains("without tabs")
    );
}

fn registry(code: i32) -> crate::component_registry::Identity {
    crate::component_registry::Identity {
        id: "registered".into(),
        name: "Stored device".into(),
        code,
        handler: "TDevice".into(),
        library: "Symbol.DLL".into(),
        symbol: crate::device_catalogue::Symbol::Default(code.to_string()),
        designator: "U".into(),
    }
}

#[test]
fn power_markers_are_virtual_even_in_a_macro_with_no_materials() -> Result<(), String> {
    let mut body = Sheet::default();
    for (kind, _) in crate::draft_symbols::power_symbols() {
        let pin = if kind == "GND" { "0" } else { "1" };
        let id = body.place_with_pins(
            kind,
            Point::default(),
            Rotation::None,
            false,
            kind,
            vec![Pin::new(pin, Point::default())],
        );
        body.set_value(
            id,
            crate::draft_symbols::power_default(kind).ok_or("Missing default rail")?,
        );
    }
    assert!(!body.document().parts().is_empty());
    assert!(from_document(body.document())?.is_empty());
    let mut sheet = Sheet::default();
    let id = sheet.place("Macro", Point::default());
    sheet.set_macro_body(id, body.project_document());
    assert_eq!(from_document(sheet.document())?[0].fields[0], "Macro1");
    Ok(())
}

#[test]
fn registered_classes_control_inclusion_and_models_cannot_borrow_their_drawing_class()
-> Result<(), String> {
    let mut sheet = Sheet::default();
    let mut physical = registry(0x45);
    physical.name = "PowerRail".into();
    let pins = vec![Pin::new("1", Point::default())];
    sheet.place_registry(physical, Point::new(0, 0), pins.clone());
    sheet.place_registry(registry(0x3a), Point::new(2, 0), Vec::new());
    assert_eq!(from_document(sheet.document())?.len(), 1);
    sheet.place_catalogue(
        crate::device_catalogue::Identity {
            catalogue: "test.tld".into(),
            name: "PowerRail".into(),
            maker: String::new(),
            category: String::new(),
            kind: crate::device_catalogue::Kind::Subcircuit,
            symbol: crate::device_catalogue::Symbol::Default("9".into()),
            model_pins: Vec::new(),
        },
        Point::new(4, 0),
        pins,
    );
    assert!(from_document(sheet.document()).is_err());
    Ok(())
}

#[test]
fn an_empty_or_port_only_macro_stays_one_item_as_in_the_recovered_collector() -> Result<(), String>
{
    let mut body = Sheet::default();
    body.place_registry(registry(0x3a), Point::new(0, 0), Vec::new());
    body.place("GND", Point::new(1, 0));
    let mut sheet = Sheet::default();
    let id = sheet.place("Macro", Point::new(0, 0));
    sheet.set_macro_body(id, body.project_document());
    assert_eq!(from_document(sheet.document())?[0].fields[0], "Macro1");
    sheet.set_macro_body(id, Document::default());
    assert_eq!(from_document(sheet.document())?.len(), 1);
    Ok(())
}
