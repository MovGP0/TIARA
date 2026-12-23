use super::{Interface, PinBinding, Source};
use crate::macro_file::{self, Macro};
use crate::schematic_document::Document;

fn definition() -> Interface {
    Interface {
        name: "Buffer".into(),
        source: Source::Spice {
            library: "original.lib".into(),
            model: "Buf".into(),
            defaults: "gain=2".into(),
            embedded: Some(".SUBCKT Buf a b params: gain=2\nR1 a b 1k\n.ENDS".into()),
        },
        terminals: vec!["a".into(), "b".into()],
        pins: vec![
            PinBinding {
                name: "Output".into(),
                terminal: 1,
            },
            PinBinding {
                name: "Input".into(),
                terminal: 0,
            },
        ],
        device: None,
    }
}

#[test]
fn label_edits_and_reordering_preserve_nodes_until_an_explicit_swap() -> Result<(), &'static str> {
    let mut interface = definition();
    interface.validate(&Document::default())?;
    interface.pins[1].name = "IN+".into();
    assert_eq!(interface.in_terminal_order(&[22, 11])?, [&11, &22]);
    interface.pins.swap(0, 1);
    assert_eq!(interface.in_terminal_order(&[11, 22])?, [&11, &22]);
    interface.pins[0].terminal = 1;
    interface.pins[1].terminal = 0;
    assert_eq!(interface.in_terminal_order(&[11, 22])?, [&22, &11]);
    Ok(())
}

#[test]
fn rejects_partial_duplicate_and_out_of_bounds_bindings() {
    for index in [1, 2, usize::MAX] {
        let mut bad = definition();
        bad.pins[1].terminal = index;
        assert!(bad.in_terminal_order(&[1, 2]).is_err());
        assert!(Document::default().with_macro_interface(bad).is_err());
    }
    let mut bad = definition();
    bad.pins.pop();
    assert!(Document::default().with_macro_interface(bad).is_err());
}

#[test]
fn standalone_macro_keeps_source_and_mapping_and_rejects_tampering()
-> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::temp_dir().join(format!("tiara-mapping-{}.tsm", std::process::id()));
    let what = Macro {
        name: "Buffer".into(),
        circuit: Document::default().with_macro_interface(definition())?,
        ..Macro::default()
    };
    macro_file::write(&path, &what)?;
    assert_eq!(macro_file::read(&path)?, what);
    let mut data: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert_eq!(data["version"], 10);
    data["version"] = 9.into();
    std::fs::write(&path, serde_json::to_vec(&data)?)?;
    assert!(macro_file::read(&path).is_err());
    data["version"] = 10.into();
    data["circuit"]["macro_interface"]["pins"][0]["terminal"] = 0.into();
    std::fs::write(&path, serde_json::to_vec(&data)?)?;
    assert!(macro_file::read(&path).is_err());
    std::fs::remove_file(path)?;
    Ok(())
}

#[test]
fn macro_placement_copy_history_and_nested_version() -> Result<(), Box<dyn std::error::Error>> {
    use crate::schematic_document::{Point, Sheet};
    let mut sheet = Sheet::default();
    let body = Document::default().with_macro_interface(definition())?;
    let at = Point::new(1, 2);
    assert!(sheet.place_macro(body.clone(), vec![], at).is_err());
    let pins = crate::automatic_symbol::drawing(&["Output".into(), "Input".into()])
        .ok_or("missing drawing")?
        .pins;
    let id = sheet.place_macro(body.clone(), pins, at)?;
    assert!(!sheet.enter_macro());
    assert_eq!(sheet.document().macro_body(id), Some(&body));
    sheet.undo();
    assert!(sheet.document().parts().is_empty());
    assert!(sheet.document().macro_body(id).is_none());
    sheet.redo();
    assert_eq!(sheet.document().macro_body(id), Some(&body));
    sheet.copy_selection();
    sheet.paste(Point::new(50, 0));
    let copy = &sheet.document().parts()[1];
    assert_ne!(copy.id, id);
    assert_eq!(copy.label, "U2");
    assert_eq!(sheet.document().macro_body(copy.id), Some(&body));
    let path = std::env::temp_dir().join(format!("tiara-nested-macro-{}.tsm", std::process::id()));
    let what = Macro {
        circuit: sheet.project_document(),
        ..Macro::default()
    };
    macro_file::write(&path, &what)?;
    let mut data: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert_eq!(data["version"], 10);
    let reopened = macro_file::read(&path)?;
    assert_eq!(reopened.circuit.macro_body(copy.id), Some(&body));
    data["circuit"]["parts"][1]["pins"][0]["name"] = "renamed".into();
    std::fs::write(&path, serde_json::to_vec(&data)?)?;
    assert!(macro_file::read(&path).is_err());
    std::fs::remove_file(path)?;
    Ok(())
}
