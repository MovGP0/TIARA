use super::*;
use crate::{ComponentLibrary, library::DRAFT_METERS};
use tiara_circuit::spice_netlist::{self, MeterBinding};

#[test]
fn bench_instruments_are_distinct_persistent_parts_without_phantom_spice_cards()
-> Result<(), String> {
    let path = editor_tests::test_file("bench-instruments.tsm").map_err(|why| why.to_string())?;
    let mut editor = Editor::default();
    wire_network(&mut editor, true)?;
    let original = spice_netlist::of(editor.sheet.document(), "test");
    let mut x = 20;
    for (kind, name) in tiara_circuit::draft_symbols::bench_instruments() {
        let mut previous = String::new();
        for _ in 0..2 {
            let added = editor.edit(Edit::Place {
                kind: kind.to_owned(),
                at: Point::new(x, 0),
            })?;
            x += 16;
            let part = added.parts.last().unwrap();
            assert_ne!(part.label, previous);
            previous.clone_from(&part.label);
            assert!(tiara_circuit::draft_symbols::is_bench_instrument(part));
            if matches!(kind, "Multimeter" | "ElectronicLoad") {
                assert_eq!(
                    part.pins
                        .iter()
                        .map(|pin| pin.name.as_str())
                        .collect::<Vec<_>>(),
                    ["+", "-", "S+", "S-"]
                );
            }
            assert_eq!(added.selected, [part.id.number()]);
            let choice =
                editor.last_component(&added.interactive_owner, &ComponentLibrary::default())?;
            assert_eq!(choice.tool, kind);
            assert_eq!(choice.name, name);
            assert!(!editor.edit(Edit::Undo {})?.parts.contains(part));
            assert!(editor.edit(Edit::Redo {})?.parts.contains(part));
        }
    }
    let saved = editor.save(&path)?;
    let mut reopened = Editor::default();
    let loaded = reopened.open(&path)?;
    std::fs::remove_file(path).map_err(|why| why.to_string())?;
    assert_eq!(loaded.parts, saved.parts);
    assert_eq!(loaded.wires, saved.wires);
    assert_eq!(
        spice_netlist::of(reopened.sheet.document(), "test"),
        original
    );
    assert_eq!(loaded.impedance_meters.len(), 2);
    Ok(())
}

#[test]
fn placed_scope_taps_both_resistor_nodes_without_loading_them() -> Result<(), String> {
    let mut editor = Editor::default();
    for (kind, at) in [
        ("R", Point::default()),
        ("GND", Point::new(3, 5)),
        ("Oscilloscope", Point::new(14, 7)),
    ] {
        editor.edit(Edit::Place {
            kind: kind.to_owned(),
            at,
        })?;
    }
    for (from, to) in [
        ((-3, 0), (-3, -3)),
        ((-3, -3), (8, -3)),
        ((8, -3), (8, 0)),
        ((3, 0), (3, 2)),
        ((3, 2), (3, 5)),
        ((3, 2), (8, 2)),
    ] {
        editor.edit(Edit::Wire {
            from: Point::new(from.0, from.1),
            to: Point::new(to.0, to.1),
        })?;
    }
    let doc = editor.sheet.document();
    let scope = doc.parts().last().unwrap();
    assert_eq!(scope.pin_places()[0], ("CH1+", Point::new(8, 0)));
    assert_eq!(scope.pin_places()[1], ("CH1-", Point::new(8, 2)));
    assert_eq!(
        spice_netlist::node_at(doc, Point::new(8, 0)),
        Some("1".into())
    );
    assert_eq!(
        spice_netlist::node_at(doc, Point::new(8, 2)),
        Some("0".into())
    );
    let deck = spice_netlist::of(doc, "scope");
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    assert_eq!(deck.lines.len(), 1);
    Ok(())
}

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
        let inline = kind == "Ammeter";
        let expected = if inline {
            [("+", Point::new(-3, 0)), ("-", Point::new(3, 0))]
        } else {
            [("+", Point::new(-3, -1)), ("-", Point::new(-3, 1))]
        };
        assert_eq!(component.pin_places(), expected);
        assert!(draft_layout_supported(component));
        assert_eq!(
            editor
                .last_component(&placed.interactive_owner, &ComponentLibrary::default())?
                .tool,
            kind
        );
        assert!(editor.edit(Edit::Undo {})?.parts.is_empty());
        editor.edit(Edit::Redo {})?;
        wire_network(&mut editor, inline)?;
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
fn wire_network(editor: &mut Editor, inline: bool) -> Result<(), String> {
    let (positive_y, negative, ground) = if inline {
        (0, Point::new(3, 0), Point::new(6, 0))
    } else {
        (-1, Point::new(-3, 1), Point::new(-3, 4))
    };
    for (kind, at) in [
        ("GND", ground),
        ("R", Point::new(-9, positive_y)),
        ("R", Point::new(-9, 6)),
    ] {
        editor.edit(Edit::Place {
            kind: kind.into(),
            at,
        })?;
    }
    for (from, to) in [
        (Point::new(-3, positive_y), Point::new(-6, positive_y)),
        (negative, ground),
        (Point::new(-12, positive_y), Point::new(-12, 6)),
        (Point::new(-6, 6), Point::new(ground.x, 6)),
        (Point::new(ground.x, 6), ground),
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

#[test]
fn legacy_electronic_load_reopens_with_only_its_original_force_pins() -> Result<(), String> {
    let path = editor_tests::test_file("legacy-el.tsm").map_err(|why| why.to_string())?;
    let mut editor = Editor::default();
    editor.sheet.place_pinned(
        "ElectronicLoad",
        Point::new(8, 10),
        vec![
            tiara_circuit::schematic_document::Pin::new("+", Point::new(-6, -1)),
            tiara_circuit::schematic_document::Pin::new("-", Point::new(-6, 1)),
        ],
    );
    let saved = editor.save(&path)?;
    let mut reopened = Editor::default();
    let loaded = reopened.open(&path)?;
    std::fs::remove_file(path).map_err(|why| why.to_string())?;
    assert_eq!(loaded.parts, saved.parts);
    let load = loaded.parts.first().ok_or("Missing saved load")?;
    assert_eq!(load.pins.len(), 2);
    assert!(tiara_circuit::draft_symbols::is_bench_instrument(load));
    let body = tiara_circuit::draft_symbols::for_part(load).ok_or("Missing load drawing")?;
    assert!(!body.svg().contains("S+"));
    Ok(())
}

#[test]
fn legacy_supply_preserves_all_six_power_pins_without_digital_io() -> Result<(), String> {
    let path = editor_tests::test_file("legacy-supply.tsm").map_err(|why| why.to_string())?;
    let mut editor = Editor::default();
    editor.sheet.place_pinned(
        "PowerSupply",
        Point::new(10, 20),
        definition("PowerSupply").0,
    );
    let saved = editor.save(&path)?;
    let mut reopened = Editor::default();
    let loaded = reopened.open(&path)?;
    std::fs::remove_file(path).map_err(|why| why.to_string())?;
    assert_eq!(loaded.parts, saved.parts);
    let supply = loaded.parts.first().ok_or("Missing supply")?;
    assert_eq!(supply.pins.len(), 6);
    let body = tiara_circuit::draft_symbols::for_part(supply).ok_or("Missing supply drawing")?;
    assert!(!body.svg().contains("DGND"));
    Ok(())
}

#[test]
fn legacy_rf_preserves_both_original_pins_without_lf() -> Result<(), String> {
    let path = editor_tests::test_file("legacy-source.tsm").map_err(|why| why.to_string())?;
    let mut editor = Editor::default();
    editor.sheet.place_pinned(
        "RFGenerator",
        Point::new(10, 20),
        definition("RFGenerator").0,
    );
    let saved = editor.save(&path)?;
    let mut reopened = Editor::default();
    let loaded = reopened.open(&path)?;
    std::fs::remove_file(path).map_err(|why| why.to_string())?;
    assert_eq!(loaded.parts, saved.parts);
    let source = loaded.parts.first().ok_or("Missing source")?;
    assert_eq!(source.pins.len(), 2);
    let body = tiara_circuit::draft_symbols::for_part(source).ok_or("Missing source drawing")?;
    assert!(!body.svg().contains("LF+"));
    Ok(())
}

#[test]
fn legacy_generator_preserves_four_output_pins_without_counter() -> Result<(), String> {
    let path = editor_tests::test_file("legacy-generator.tsm").map_err(|why| why.to_string())?;
    let mut editor = Editor::default();
    editor.sheet.place_pinned(
        "FunctionGenerator",
        Point::new(10, 20),
        definition("FunctionGenerator").0,
    );
    let saved = editor.save(&path)?;
    let loaded = Editor::default().open(&path)?;
    std::fs::remove_file(path).map_err(|why| why.to_string())?;
    assert_eq!(loaded.parts, saved.parts);
    let source = loaded.parts.first().ok_or("Missing generator")?;
    assert_eq!(source.pins.len(), 4);
    let body = tiara_circuit::draft_symbols::for_part(source).ok_or("Missing generator drawing")?;
    assert!(!body.svg().contains("CNT+"));
    Ok(())
}

#[test]
fn legacy_generator_with_counter_keeps_its_six_terminals() -> Result<(), String> {
    let path = editor_tests::test_file("counter-generator.tsm").map_err(|why| why.to_string())?;
    let mut editor = Editor::default();
    let mut pins = definition("FunctionGenerator").0;
    pins.extend([
        Pin::new("CNT+", Point::new(-6, -1)),
        Pin::new("CNT-", Point::new(-6, 1)),
    ]);
    editor
        .sheet
        .place_pinned("FunctionGenerator", Point::new(10, 20), pins);
    let saved = editor.save(&path)?;
    let loaded = Editor::default().open(&path)?;
    std::fs::remove_file(path).map_err(|why| why.to_string())?;
    assert_eq!(loaded.parts, saved.parts);
    let source = loaded.parts.first().ok_or("Missing generator")?;
    let drawing = tiara_circuit::draft_symbols::for_part(source).ok_or("Missing drawing")?;
    assert_eq!(drawing.pins.len(), 6);
    assert!(drawing.svg().contains("CNT+"));
    assert!(!drawing.svg().contains("SY1+"));
    Ok(())
}
