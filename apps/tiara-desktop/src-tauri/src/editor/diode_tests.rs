use super::*;
use crate::ComponentLibrary;
use tiara_circuit::spice_netlist;

#[test]
fn diode_placement_keeps_anode_cathode_order_and_requires_a_resolved_model() {
    let mut editor = Editor::default();
    let placed = editor
        .edit(Edit::Place {
            kind: "D".into(),
            at: Point::new(8, 9),
        })
        .unwrap();
    let part = &placed.parts[0];
    let id = part.id;
    assert!(part.value.is_empty());
    assert_eq!(
        part.pins,
        vec![
            Pin::new("A", Point::new(-3, 0)),
            Pin::new("K", Point::new(3, 0))
        ]
    );
    assert!(
        tiara_circuit::draft_symbols::definition("D")
            .unwrap()
            .matches(part)
    );
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert_eq!(
        editor
            .last_component(&placed.interactive_owner, &ComponentLibrary::default())
            .unwrap()
            .tool,
        "D"
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    for (from, to) in [
        (Point::new(5, 9), Point::new(5, 8)),
        (Point::new(11, 9), Point::new(11, 10)),
    ] {
        editor.edit(Edit::Wire { from, to }).unwrap();
    }
    let empty = spice_netlist::of(editor.sheet.document(), "Diode");
    assert!(
        empty
            .wanting
            .iter()
            .any(|why| why.contains("D1 has no value"))
    );
    editor
        .edit(Edit::Select {
            id: Some(id.number()),
        })
        .unwrap();
    let properties = editor.component_properties(id.number()).unwrap();
    let updated = editor
        .apply_component_properties(&properties.session, "D1".into(), "D1N4148".into())
        .unwrap();
    assert_eq!(updated.parts[0].value, "D1N4148");
    let configured = spice_netlist::of(editor.sheet.document(), "Diode");
    assert_eq!(configured.lines, ["D1 1 2 D1N4148"]);
    assert!(
        configured
            .wanting
            .iter()
            .any(|why| why.contains("D1") && why.contains("D1N4148"))
    );
    assert!(
        tiara_simulation::dc_solver::operating_point(&configured)
            .unwrap_err()
            .to_string()
            .contains("D1N4148")
    );
}

#[test]
fn diode_default_and_pins_survive_undo_redo_and_saved_document_round_trip() {
    let mut editor = Editor::default();
    editor
        .edit(Edit::Place {
            kind: "D".into(),
            at: Point::default(),
        })
        .unwrap();
    assert!(editor.edit(Edit::Undo {}).unwrap().parts.is_empty());
    editor.edit(Edit::Redo {}).unwrap();
    let text = serde_json::to_string(editor.sheet.document()).unwrap();
    let restored: Document = serde_json::from_str(&text).unwrap();
    assert_eq!(restored.parts()[0], editor.sheet.document().parts()[0]);
    assert!(restored.parts()[0].value.is_empty());
}

#[test]
fn native_diode_placement_finder_and_last_component_are_refused_without_mutation() {
    let mut editor = Editor {
        native_file: true,
        ..Editor::default()
    };
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(
        editor
            .edit(Edit::Place {
                kind: "D".into(),
                at: Point::default()
            })
            .unwrap_err()
            .contains("Native TSC placement")
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    let library = ComponentLibrary::default();
    let info = editor.open_finder(&library).unwrap();
    editor
        .change_finder_input(
            &info.session,
            "Diode".into(),
            Some(tiara_core::component_finder::MatchPosition::Anywhere),
        )
        .unwrap();
    let found = editor.search_finder(&info.session, &library).unwrap();
    assert_eq!(found.total, 1);
    assert!(!found.can_insert);
    assert!(found.reason.unwrap().contains("Native TSC placement"));
    editor.sheet.place_pinned("D", Point::default(), vec![]);
    let owner = editor.snapshot().interactive_owner;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(
        editor
            .last_component(&owner, &library)
            .unwrap_err()
            .contains("Native TSC placement")
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
}
