use super::{Document, Pin, Point, Sheet};
use crate::device_catalogue::{Identity, Kind, Symbol};

#[test]
fn native_record_classes_cannot_impersonate_draft_parts_after_json_round_trip() {
    for (kind, class) in [("R", 0x20a), ("GND", 0x7fff)] {
        let mut sheet = Sheet::default();
        let id = sheet.place_pinned(
            kind,
            Point::new(0, 0),
            vec![Pin::new("1", Point::new(0, 0))],
        );
        sheet.load_native_identity(id, class, vec![Pin::new("1", Point::new(0, 0))], true);
        let restored: Document =
            serde_json::from_str(&serde_json::to_string(sheet.document()).unwrap()).unwrap();
        let netlist = crate::spice_netlist::of(&restored, "Native export");
        assert!(netlist.lines.is_empty());
        assert!(
            netlist
                .wanting
                .iter()
                .any(|message| message.contains("native component")
                    && message.contains(&format!("0x{class:04X}")))
        );
        assert_eq!(restored.native_component_class(id), Some(class));
    }
}

fn identity(source: &str, name: &str, device: &str) -> Identity {
    Identity {
        catalogue: source.into(),
        name: name.into(),
        maker: "Owned maker".into(),
        category: "Owned".into(),
        kind: Kind::Subcircuit,
        symbol: Symbol::Stored {
            library: "Owned".into(),
            device: device.into(),
        },
        model_pins: vec!["IN".into(), "OUT".into()],
    }
}

#[test]
fn duplicate_model_names_keep_exact_identity_through_history_clipboard_and_serialization() {
    let mut sheet = Sheet::default();
    let pins = vec![
        Pin::new("1", Point::new(0, 0)),
        Pin::new("2", Point::new(5, 0)),
    ];
    let first = identity("first.tld", "SAME", "first");
    let second = identity("second.tld", "SAME", "second");
    sheet.place_catalogue(first.clone(), Point::new(4, 5), pins.clone());
    sheet.place_catalogue(second.clone(), Point::new(8, 9), pins.clone());
    sheet.copy_selection();
    sheet.paste(Point::new(2, 2));
    assert_eq!(
        sheet.document().parts()[2].catalogue.as_ref(),
        Some(&second)
    );
    sheet.undo();
    assert_eq!(sheet.document().parts().len(), 2);
    sheet.redo();
    sheet.rotate_selection(true);
    sheet.mirror_selection();
    let serialized = serde_json::to_string(sheet.document()).unwrap();
    let restored: Document = serde_json::from_str(&serialized).unwrap();
    assert_eq!(restored.parts(), sheet.document().parts());
    assert_eq!(restored.parts()[0].catalogue.as_ref(), Some(&first));
    assert_eq!(restored.parts()[2].catalogue.as_ref(), Some(&second));
    assert_eq!(restored.parts()[2].pins, pins);
    assert_eq!(restored.parts()[2].at, Point::new(10, 11));
}

#[test]
fn catalogue_kind_names_cannot_impersonate_built_in_components_or_drop_identity_in_native_files() {
    for name in ["R", "GND"] {
        let mut sheet = Sheet::default();
        sheet.place_catalogue(
            identity("owned.tld", name, "owned"),
            Point::new(1, 1),
            vec![Pin::new("IN", Point::new(0, 0))],
        );
        let netlist = crate::spice_netlist::of(sheet.document(), "Owned");
        assert!(netlist.lines.is_empty());
        assert!(
            netlist
                .wanting
                .iter()
                .any(|message| message.contains("catalogue model"))
        );
        assert!(crate::schematic_file::validate_write(&sheet).is_err());
    }
}

#[test]
fn renumber_uses_the_library_designator_instead_of_the_model_name() -> Result<(), String> {
    let mut device = identity("Example", "74HC125", "Gate");
    device.symbol = Symbol::Library {
        unit: 1,
        drawing: None,
        subcircuit: None,
        fields: vec![("Reference".into(), "U".into())],
        numbers: vec!["1".into(), "2".into()],
        pin_names: vec!["A".into(), "Y".into()],
        exclude_from_sim: false,
        include_in_bom: true,
        on_board: true,
    };
    let mut sheet = Sheet::default();
    sheet.place("U", Point::default());
    let id = sheet.place_catalogue(device.clone(), Point::new(1, 1), vec![]);
    assert!(sheet.rename(id, "Gate99"));
    sheet.renumber()?;
    assert_eq!(sheet.part_called("U2"), Some(id));
    assert_eq!(
        sheet.document().parts()[1].catalogue.as_ref(),
        Some(&device)
    );
    Ok(())
}
