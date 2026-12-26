use super::*;
use crate::editor::properties::ValueEditor;
use tiara_circuit::device_catalogue::{Identity, Kind, Symbol};

#[test]
fn legacy_passives_normalize_in_both_editors_and_preserve_the_binary_layout() -> Result<(), String>
{
    let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/numeric.tsc");
    let path = test_file("legacy-passive-values.tsc").map_err(|why| why.to_string())?;
    let mut editor = Editor::default();
    let opened = editor.open(&source)?;
    let id = opened
        .parts
        .iter()
        .find(|p| p.kind == "R")
        .ok_or("Missing resistor")?
        .id
        .number();
    editor.edit(Edit::Select { id: Some(id) })?;
    let dialog = editor.component_properties(id)?;
    assert_eq!(dialog.value_editor, ValueEditor::NumericPassive);
    for invalid in ["4 K", "1 k", "1K", "1g", "1Meg", "1e999", "NaN", "Gain"] {
        assert!(
            editor
                .apply_component_properties(&dialog.session, "R_changed".into(), invalid.into())
                .is_err()
        );
        assert_eq!(editor.snapshot().parts, opened.parts);
        assert!(!editor.snapshot().can_undo);
    }
    let edited =
        editor.apply_component_properties(&dialog.session, dialog.part.label, "2.2k".into())?;
    assert_eq!(
        edited
            .parts
            .iter()
            .find(|p| p.id.number() == id)
            .unwrap()
            .value,
        "2200"
    );
    assert_eq!(editor.edit(Edit::Undo {})?.parts, opened.parts);
    assert_eq!(editor.edit(Edit::Redo {})?.parts, edited.parts);
    editor.save(&path)?;
    let before = std::fs::read(&source).map_err(|why| why.to_string())?;
    let after = std::fs::read(&path).map_err(|why| why.to_string())?;
    assert_eq!(before.len(), after.len());
    assert!(before.windows(8).enumerate().any(|(at, bytes)| {
        bytes == 300.0_f64.to_le_bytes()
            && after[at..at + 8] == 2200.0_f64.to_le_bytes()
            && before[..at] == after[..at]
            && before[at + 8..] == after[at + 8..]
    }));
    assert_eq!(editor.open(&path)?.parts, edited.parts);
    for (kind, text, expected) in [
        ("R", "3M", 3e6_f64),
        ("C", "100n", 1e-7),
        ("L", "2.7m", 0.0027),
    ] {
        let prior = editor.snapshot();
        let id = prior
            .parts
            .iter()
            .find(|p| p.kind == kind)
            .ok_or("Missing passive")?
            .id
            .number();
        let changed = editor.edit(Edit::Value {
            id,
            value: text.into(),
        })?;
        let part = changed.parts.iter().find(|p| p.id.number() == id).unwrap();
        assert_eq!(part.value, expected.to_string());
        assert_eq!(editor.edit(Edit::Undo {})?.parts, prior.parts);
        assert_eq!(editor.edit(Edit::Redo {})?.parts, changed.parts);
    }
    let final_parts = editor.snapshot().parts;
    editor.save(&path)?;
    assert_eq!(Editor::default().open(&path)?.parts, final_parts);
    std::fs::remove_file(path).map_err(|why| why.to_string())?;
    Ok(())
}

#[test]
fn properties_diode_model_is_a_single_reference_and_survives_reopen() -> Result<(), String> {
    let mut editor = Editor::default();
    let placed = editor.edit(Edit::Place {
        kind: "D".into(),
        at: Point::new(8, 9),
    })?;
    let props = editor.component_properties(placed.selected[0])?;
    assert_eq!(props.value_editor, ValueEditor::DiodeModel);
    assert!(props.draft_source_unit.is_none() && props.generator_signal.is_none());
    assert!(
        editor
            .apply_component_properties(&props.session, "D2".into(), "D1N4148 extra".into())
            .is_err()
    );
    assert_eq!(editor.snapshot().parts, placed.parts);
    let edited =
        editor.apply_component_properties(&props.session, "D2".into(), "D1N4148".into())?;
    assert_eq!(editor.edit(Edit::Undo {})?.parts, placed.parts);
    assert_eq!(editor.edit(Edit::Redo {})?.parts, edited.parts);
    let path = test_file("diode-model.tsm").map_err(|why| why.to_string())?;
    editor.save(&path)?;
    let saved = Editor::default().open(&path)?;
    std::fs::remove_file(path).map_err(|why| why.to_string())?;
    assert_eq!(saved.parts, edited.parts);
    assert_eq!(saved.parts[0].value, "D1N4148");
    Ok(())
}

fn track(editor: &mut Editor) -> u32 {
    let numbers = ["1", "2", "3"].map(str::to_owned).to_vec();
    let identity = Identity {
        catalogue: "example.kicad_sym".into(),
        name: "Variable".into(),
        category: "Passive".into(),
        maker: String::new(),
        kind: Kind::Model,
        model_pins: numbers.clone(),
        symbol: Symbol::Library {
            subcircuit: None,
            unit: 1,
            drawing: None,
            fields: [
                ("Reference", "RV"),
                ("Value", "1k 40%"),
                ("Sim.Device", "R"),
                ("Sim.Type", "POT"),
                ("Sim.Pins", "1=r0 2=wiper 3=r1"),
            ]
            .map(|(key, value)| (key.into(), value.into()))
            .to_vec(),
            numbers,
            pin_names: vec![String::new(); 3],
            exclude_from_sim: false,
            include_in_bom: true,
            on_board: true,
        },
    };
    editor
        .sheet
        .place_catalogue(
            identity,
            Point::new(10, 10),
            vec![
                Pin::new("1", Point::new(0, 0)),
                Pin::new("2", Point::new(2, 2)),
                Pin::new("3", Point::new(4, 0)),
            ],
        )
        .number()
}

#[test]
fn properties_catalogue_track_preserves_pin_binding_and_combines_edits() -> Result<(), String> {
    let mut editor = Editor::default();
    let id = track(&mut editor);
    let before = editor.edit(Edit::Select { id: Some(id) })?;
    let props = editor.component_properties(id)?;
    assert_eq!(
        props.value_editor,
        ValueEditor::Potentiometer {
            resistance: "1k".into(),
            wiper: "40".into()
        }
    );
    for invalid in ["2k 101%", "-2k 25%", "2k missing%"] {
        assert!(
            editor
                .apply_component_properties(&props.session, "RV9".into(), invalid.into())
                .is_err()
        );
        assert_eq!(editor.snapshot().parts, before.parts);
    }
    let changed =
        editor.apply_component_properties(&props.session, "RV9".into(), "2k 25%".into())?;
    assert_eq!(changed.parts[0].catalogue, before.parts[0].catalogue);
    assert_eq!(editor.edit(Edit::Undo {})?.parts, before.parts);
    assert_eq!(editor.edit(Edit::Redo {})?.parts, changed.parts);
    let path = test_file("catalogue-track.tsm").map_err(|why| why.to_string())?;
    editor.save(&path)?;
    let saved = editor.open(&path)?;
    std::fs::remove_file(path).map_err(|why| why.to_string())?;
    assert_eq!(saved.parts, changed.parts);
    editor.edit(Edit::Select { id: Some(id) })?;
    let reopened = editor.component_properties(id)?;
    assert_eq!(
        reopened.value_editor,
        ValueEditor::Potentiometer {
            resistance: "2k".into(),
            wiper: "25".into()
        }
    );
    let plain = editor.apply_component_properties(&reopened.session, "RV9".into(), "3k".into())?;
    assert_eq!(plain.parts[0].value, "3k");
    Ok(())
}
