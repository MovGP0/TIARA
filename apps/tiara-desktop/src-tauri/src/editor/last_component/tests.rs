use super::*;
use crate::{Edit, Workspace};
use std::collections::BTreeMap;
use tiara_circuit::ddb_device::{Figure, Place};
use tiara_circuit::device_catalogue::{Catalogue, read_line};
use tiara_circuit::schematic_document::{Pin, Point};
use tiara_circuit::symbol_library::{SymbolDrawing, SymbolLibrary};

#[test]
fn active_sheet_tail_follows_undo_and_delete_without_editing_the_sheet() {
    let mut editor = Editor::default();
    let library = ComponentLibrary::default();
    let owner = editor.interactive_owner();
    assert!(editor.last_component(&owner, &library).is_err());
    for (kind, x) in [("R", 0), ("C", 12), ("L", 24)] {
        editor
            .edit(Edit::Place {
                kind: kind.into(),
                at: Point::new(x, 0),
            })
            .unwrap();
    }
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert_eq!(editor.last_component(&owner, &library).unwrap().tool, "L");
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    editor.edit(Edit::Undo {}).unwrap();
    assert_eq!(editor.last_component(&owner, &library).unwrap().tool, "C");
    let id = editor.sheet.document().parts().last().unwrap().id;
    editor
        .edit(Edit::Select {
            id: Some(id.number()),
        })
        .unwrap();
    editor.edit(Edit::Delete {}).unwrap();
    assert_eq!(editor.last_component(&owner, &library).unwrap().tool, "R");
}

#[test]
fn document_switches_and_unsupported_kinds_cannot_substitute_a_capacitor() {
    let mut workspace = Workspace::default();
    let owner = workspace.snapshot().interactive_owner;
    workspace.new_document(false);
    assert!(
        workspace
            .active_mut()
            .last_component(&owner, &ComponentLibrary::default())
            .is_err()
    );
    let editor = workspace.active_mut();
    editor
        .sheet
        .place("Comparator_without_origin", Point::default());
    let owner = editor.interactive_owner();
    assert!(
        editor
            .last_component(&owner, &ComponentLibrary::default())
            .unwrap_err()
            .contains("Comparator_without_origin")
    );
}

#[test]
fn comparator_model_choice_previews_real_pins_and_preserves_the_circuit() {
    let entry = read_line(
        "SUBCKT CMP PLUS MINUS OUT Owned:Comparator [Comparator]",
        "Owned",
    )
    .unwrap();
    let library = ComponentLibrary::holding_catalogue(Catalogue::holding(vec![entry.clone()]));
    let mut editor = Editor {
        symbols: SymbolLibrary::holding(
            "Owned",
            BTreeMap::from([(
                "Comparator".into(),
                SymbolDrawing {
                    designator: "U".into(),
                    figures: vec![Figure::Line {
                        from: Place { x: 0, y: 0 },
                        to: Place { x: 40, y: 0 },
                    }],
                    pins: vec![
                        Pin::new("PLUS", Point::new(0, 0)),
                        Pin::new("MINUS", Point::new(0, 2)),
                        Pin::new("OUT", Point::new(5, 1)),
                    ],
                },
            )]),
        ),
        ..Editor::default()
    };
    editor.place_model(&entry, Point::default()).unwrap();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let choice = editor
        .last_component(&editor.interactive_owner(), &library)
        .unwrap();
    let id = choice.tool.strip_prefix("model:").unwrap().parse().unwrap();
    assert_eq!(library.model(id).unwrap().identity(), entry.identity());
    assert_eq!(choice.name, "CMP");
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    editor
        .place_model(library.model(id).unwrap(), Point::new(10, 0))
        .unwrap();
    assert_eq!(editor.sheet.document().parts()[1].pins.len(), 3);
}

#[test]
fn native_stock_voltage_source_repeats_as_v_without_aliasing_a_generator() {
    let mut editor = Editor {
        native_file: true,
        symbols: SymbolLibrary::holding(
            "DEVICES",
            BTreeMap::from([(
                "14".into(),
                SymbolDrawing {
                    designator: "V".into(),
                    figures: vec![Figure::Line {
                        from: Place { x: 0, y: 0 },
                        to: Place { x: 40, y: 0 },
                    }],
                    pins: vec![
                        Pin::new("+", Point::new(0, 0)),
                        Pin::new("-", Point::new(5, 0)),
                    ],
                },
            )]),
        ),
        ..Editor::default()
    };
    tiara_circuit::schematic_file::place_stock(
        &mut editor.sheet,
        &mut editor.symbols,
        "V",
        Point::default(),
        "10",
    )
    .unwrap();
    assert_eq!(editor.sheet.document().parts().last().unwrap().kind, "VS");
    let owner = editor.interactive_owner();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert_eq!(
        editor
            .last_component(&owner, &ComponentLibrary::default())
            .unwrap()
            .tool,
        "V"
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    editor.sheet.place("VG", Point::default());
    assert!(
        editor
            .last_component(&owner, &ComponentLibrary::default())
            .unwrap_err()
            .contains("VG")
    );
}
