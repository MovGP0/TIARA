use super::*;
use crate::ComponentLibrary;
use tiara_circuit::spice_netlist;

#[test]
fn plain_current_source_polarity_matches_the_upward_arrow_and_kcl() {
    let mut editor = Editor::default();
    let first = editor
        .edit(Edit::Place {
            kind: "I".into(),
            at: Point::default(),
        })
        .unwrap();
    let source = &first.parts[0];
    assert_eq!(source.value, "1m");
    assert_eq!(
        source.pins,
        vec![
            Pin::new("1", Point::new(0, 3)),
            Pin::new("2", Point::new(0, -3))
        ]
    );
    let choice = editor
        .last_component(&first.interactive_owner, &ComponentLibrary::default())
        .unwrap();
    assert_eq!(choice.tool, "I");
    editor
        .edit(Edit::Place {
            kind: "R".into(),
            at: Point::new(6, 0),
        })
        .unwrap();
    let resistor = editor.sheet.document().parts().last().unwrap().id;
    editor
        .edit(Edit::Value {
            id: resistor.number(),
            value: "2k".into(),
        })
        .unwrap();
    editor
        .edit(Edit::Place {
            kind: "GND".into(),
            at: Point::new(0, 3),
        })
        .unwrap();
    for (from, to) in [
        (Point::new(0, -3), Point::new(3, -3)),
        (Point::new(3, -3), Point::new(3, 0)),
        (Point::new(0, 3), Point::new(9, 3)),
        (Point::new(9, 3), Point::new(9, 0)),
    ] {
        editor.edit(Edit::Wire { from, to }).unwrap();
    }
    let netlist = spice_netlist::of(editor.sheet.document(), "Current source");
    assert!(netlist.wanting.is_empty(), "{:?}", netlist.wanting);
    let line = netlist
        .lines
        .iter()
        .find(|line| line.starts_with("I1 "))
        .unwrap();
    let nodes = line.split_whitespace().collect::<Vec<_>>();
    assert_eq!(
        nodes[1], "0",
        "positive current leaves ground at the lower tail"
    );
    let table = tiara_simulation::dc_solver::operating_point(&netlist).unwrap();
    let voltage = table.column(&format!("V({})", nodes[2])).unwrap()[0];
    let current = tiara_formats::numeric_format::parse_engineering_number("1m").unwrap();
    let resistance = tiara_formats::numeric_format::parse_engineering_number("2k").unwrap();
    let expected = current * resistance;
    assert!((voltage - expected).abs() < 1e-9);
}

#[test]
fn plain_current_source_undo_removes_the_whole_placement() {
    let mut editor = Editor::default();
    let snapshot = editor
        .edit(Edit::Place {
            kind: "I".into(),
            at: Point::new(4, 5),
        })
        .unwrap();
    assert!(snapshot.can_undo);
    assert!(
        tiara_circuit::draft_symbols::definition("I")
            .unwrap()
            .matches(&snapshot.parts[0])
    );
    assert!(editor.edit(Edit::Undo {}).unwrap().parts.is_empty());
    let restored = editor.edit(Edit::Redo {}).unwrap();
    assert_eq!(restored.parts[0].kind, "I");
    assert_eq!(restored.parts[0].value, "1m");
    let saved = serde_json::to_string(editor.sheet.document()).unwrap();
    let restored: tiara_circuit::schematic_document::Document =
        serde_json::from_str(&saved).unwrap();
    assert_eq!(
        restored.parts()[0].pins,
        editor.sheet.document().parts()[0].pins
    );
    assert!(
        tiara_circuit::draft_symbols::definition("I")
            .unwrap()
            .matches(&restored.parts()[0])
    );
}

#[test]
fn native_current_source_alias_uses_the_existing_is_schema_and_repeats_as_i() {
    use std::collections::BTreeMap;
    use tiara_circuit::ddb_device::{Figure, Place};
    use tiara_circuit::symbol_library::{SymbolDrawing, SymbolLibrary};
    let mut editor = Editor {
        native_file: true,
        symbols: SymbolLibrary::holding(
            "DEVICES",
            BTreeMap::from([(
                "13".into(),
                SymbolDrawing {
                    designator: "I".into(),
                    figures: vec![Figure::Line {
                        from: Place { x: 0, y: 0 },
                        to: Place { x: 0, y: -48 },
                    }],
                    pins: vec![
                        Pin::new("1", Point::new(0, 3)),
                        Pin::new("2", Point::new(0, -3)),
                    ],
                },
            )]),
        ),
        ..Editor::default()
    };
    let id = tiara_circuit::schematic_file::place_stock(
        &mut editor.sheet,
        &mut editor.symbols,
        "I",
        Point::default(),
        "1m",
    )
    .unwrap();
    assert_eq!(
        editor.sheet.document().native_component_class(id),
        Some(0x020e)
    );
    assert_eq!(editor.sheet.document().parts()[0].kind, "IS");
    let owner = editor.snapshot().interactive_owner;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert_eq!(
        editor
            .last_component(&owner, &ComponentLibrary::default())
            .unwrap()
            .tool,
        "I"
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
}
