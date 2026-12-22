use super::*;
use crate::{ComponentLibrary, library::DRAFT_METERS};
use tiara_circuit::spice_netlist::{self, MeterBinding};

#[test]
fn wiring_and_meter_identity_survive_draft_save_and_repeated_selection() -> Result<(), String> {
    let path = editor_tests::test_file("draft-meters.tsm").map_err(|why| why.to_string())?;
    for (kind, _) in DRAFT_METERS {
        let mut editor = Editor::default();
        let placed = editor.edit(Edit::Place {
            kind: kind.into(),
            at: Point::default(),
        })?;
        let component = &placed.parts[0];
        let id = component.id;
        assert_eq!(placed.selected, [id.number()]);
        assert_eq!(
            component.pin_places(),
            [("+", Point::new(-3, 0)), ("-", Point::new(3, 0))]
        );
        assert!(draft_layout_supported(component));
        assert_eq!(
            editor
                .last_component(&placed.interactive_owner, &ComponentLibrary::default())?
                .tool,
            kind
        );
        assert!(editor.edit(Edit::Undo {})?.parts.is_empty());
        editor.edit(Edit::Redo {})?;
        wire_network(&mut editor)?;
        let saved = editor.save(&path)?;
        let mut reopened = Editor::default();
        let loaded = reopened.open(&path)?;
        std::fs::remove_file(&path).map_err(|why| why.to_string())?;
        assert_eq!(loaded.parts, saved.parts);
        assert_eq!(loaded.wires, saved.wires);
        assert_eq!(loaded.wires.len(), 5);
        for _ in 0..2 {
            let selected = reopened.edit(Edit::Select {
                id: Some(id.number()),
            })?;
            assert!(!selected.modified && !selected.can_undo);
            assert_eq!(selected.selected, [id.number()]);
        }
        let document = reopened.sheet.document();
        let data = serde_json::to_value(loaded).map_err(|why| why.to_string())?;
        let quick = &data["quickMeters"][0];
        match spice_netlist::meter_at(document, id).ok_or("Missing meter")?? {
            MeterBinding::Voltage(output) => {
                assert_eq!(kind, "Voltmeter");
                assert_eq!(quick["device"], "voltmeter");
                assert_eq!(quick["positive"], output.node);
                assert_eq!(quick["reference"], output.reference);
                assert_ne!(output.node, "0");
                assert_eq!(output.reference, "0");
            }
            MeterBinding::Current { branch, .. } => {
                assert_eq!(kind, "Ammeter");
                assert_eq!(quick["device"], "ammeter");
                assert_eq!(quick["branch"], branch);
                assert_eq!(quick["reference"], "0");
                let deck = spice_netlist::of(document, "Ammeter");
                let card = deck.lines.iter().find(|line| line.starts_with(&branch));
                let nodes: Vec<_> = card.ok_or("Missing branch")?.split_whitespace().collect();
                assert_ne!(nodes[1], "0");
                assert_eq!(nodes[2], "0");
            }
            MeterBinding::Impedance(port) => {
                assert!(matches!(kind, "ImpedanceMeter" | "Ohmmeter"));
                assert_eq!(port.supports_dc, kind == "Ohmmeter");
                assert_ne!(port.terminals[0].as_deref().ok_or("Missing HI")?, "0");
                assert_eq!(port.terminals[1].as_deref(), Some("0"));
                let info = &data["impedanceMeters"][0];
                assert_eq!(info["connected"], true);
                if port.supports_dc {
                    assert_eq!(info["settings"]["mode"], "resistance");
                } else {
                    assert_eq!(info["settings"]["frequencyHz"], 1_000.0);
                }
            }
            MeterBinding::Power { .. } => return Err("Unexpected power meter".into()),
        }
    }
    Ok(())
}

// Two series resistors provide a passive return path. Neither one bypasses
// the series ammeter and neither terminal is a dangling wire.
fn wire_network(editor: &mut Editor) -> Result<(), String> {
    for (kind, at) in [
        ("GND", Point::new(6, 0)),
        ("R", Point::new(-9, 0)),
        ("R", Point::new(-9, 6)),
    ] {
        editor.edit(Edit::Place {
            kind: kind.into(),
            at,
        })?;
    }
    for (from, to) in [
        (Point::new(-3, 0), Point::new(-6, 0)),
        (Point::new(3, 0), Point::new(6, 0)),
        (Point::new(-12, 0), Point::new(-12, 6)),
        (Point::new(-6, 6), Point::new(6, 6)),
        (Point::new(6, 6), Point::new(6, 0)),
    ] {
        editor.edit(Edit::Wire { from, to })?;
    }
    Ok(())
}

#[test]
fn draft_meter_placement_cannot_substitute_for_a_native_symbol() {
    let mut editor = Editor {
        native_file: true,
        ..Editor::default()
    };
    for (kind, _) in DRAFT_METERS {
        let result = editor.edit(Edit::Place {
            kind: kind.into(),
            at: Point::default(),
        });
        assert!(result.unwrap_err().contains("Native TSC placement"));
        assert!(editor.snapshot().parts.is_empty());
    }
}
