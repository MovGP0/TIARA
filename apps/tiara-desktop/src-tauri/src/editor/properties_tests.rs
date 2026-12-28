use super::*;

#[path = "properties_value_tests.rs"]
mod values;

#[path = "properties_bom_tests.rs"]
mod bom;

#[test]
fn impedance_frequency_edits_are_independent_and_survive_reopening() -> Result<(), String> {
    let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("measurements/series.tsc");
    let mut editor = Editor::default();
    let opened = editor.open(&source)?;
    let original = opened
        .parts
        .iter()
        .find(|p| p.kind == "ImpedanceMeter")
        .unwrap()
        .id
        .number();
    editor.edit(Edit::Select { id: Some(original) })?;
    editor.edit(Edit::Copy {})?;
    let copied = editor.edit(Edit::Paste {})?;
    let copy = copied.selected[0];
    assert_ne!(copy, original);
    for (id, label, frequency) in [(original, "Z1", "50"), (copy, "Z2", "200000")] {
        let before = editor.edit(Edit::Select { id: Some(id) })?;
        let props = editor.component_properties(id)?;
        assert_eq!(props.impedance_frequency_editable, Some(true));
        assert_eq!(props.part.value, "1000");
        editor.cancel_component_properties(&props.session);
        assert!(
            editor
                .apply_component_properties(&props.session, label.into(), frequency.into())
                .is_err()
        );
        let session = editor.component_properties(id)?.session;
        let error = editor
            .apply_component_properties(&session, label.into(), "0".into())
            .unwrap_err();
        assert!(error.contains("frequency"), "{error}");
        assert_eq!(editor.snapshot().parts, before.parts);
        let edited = editor.apply_component_properties(&session, label.into(), frequency.into())?;
        assert_eq!(editor.edit(Edit::Undo {})?.parts, before.parts);
        assert_eq!(editor.edit(Edit::Redo {})?.parts, edited.parts);
    }
    let path = test_file("meter-frequencies.tsc").map_err(|e| e.to_string())?;
    editor.save(&path)?;
    let reopened = Editor::default().open(&path)?;
    std::fs::remove_file(path).map_err(|e| e.to_string())?;
    for (name, frequency) in [("Z1", "50"), ("Z2", "200000")] {
        let part = reopened.parts.iter().find(|p| p.label == name).unwrap();
        assert_eq!(part.value, frequency);
    }
    Ok(())
}

#[test]
fn draft_source_cards_preserve_voltage_and_current_units_on_reopen() -> Result<(), String> {
    let mut editor = Editor::default();
    let mut cards = Vec::new();
    for (column, kind, unit) in [(0, "I", "A"), (1, "V", "V")] {
        for (row, signal) in [
            (0, "PULSE(0 1 1u 0 0 2u)"),
            (1, "SIN(1 2 1k 0 5 90)"),
            (2, "EXP(0 3 1u 2u 5u 1u)"),
            (3, "SFAM(2 5 1k 0.5 100)"),
            (4, "SFFM(2 5 1k 0.5 100)"),
        ] {
            let placed = editor.edit(Edit::Place {
                kind: kind.into(),
                at: Point::new(10 + 20 * column, 10 + 20 * row),
            })?;
            let props = editor.component_properties(placed.selected[0])?;
            assert_eq!(props.draft_source_unit, Some(unit));
            let card = format!("DC -2 AC 1 {signal}");
            let curve = editor.preview_draft_source(&props.session, &card, "10u")?;
            assert_eq!(curve.unit, unit);
            assert!(curve.points.len() > 2);
            let name = props.part.label;
            editor.apply_component_properties(&props.session, name.clone(), card.clone())?;
            cards.push((name, card));
        }
    }
    // Each voltage source drives the current source on the same row.
    for row in 0..5 {
        for y in [7 + row * 20, 13 + row * 20] {
            editor.edit(Edit::Wire {
                from: Point::new(10, y),
                to: Point::new(30, y),
            })?;
        }
    }
    let path = test_file("all-source-cards.tsm").map_err(|why| why.to_string())?;
    editor.save(&path)?;
    let mut reopened = Editor::default();
    reopened.open(&path)?;
    std::fs::remove_file(path).map_err(|why| why.to_string())?;
    let deck = tiara_circuit::spice_netlist::of(reopened.sheet.document(), "test");
    for (name, value) in cards {
        assert!(
            deck.lines
                .iter()
                .any(|line| line.starts_with(&format!("{name} ")) && line.ends_with(&value)),
            "{name} {value} in {deck:?}"
        );
    }
    Ok(())
}

#[test]
fn draft_source_preview_is_session_bound_and_edits_round_trip() -> Result<(), String> {
    let mut editor = Editor::default();
    let before = editor.example();
    let source = before.parts.iter().find(|p| p.label == "V1").unwrap();
    let id = source.id.number();
    editor.edit(Edit::Select { id: Some(id) })?;
    let properties = editor.component_properties(id)?;
    assert_eq!(properties.draft_source_unit, Some("V"));
    let card = "DC 1 AC 0 PULSE(-2 4 1u 0 0 3u 10u)";
    let token = &properties.session;
    let preview = editor.preview_draft_source(token, card, "6u")?;
    assert_eq!(preview.unit, "V");
    assert!(
        preview
            .points
            .windows(2)
            .any(|p| p == [[1e-6, -2.0], [1e-6, 4.0]])
    );
    assert!(editor.preview_draft_source(token, card, "0").is_err());
    assert_eq!(editor.snapshot().parts, before.parts);
    let edited = editor.apply_component_properties(token, "V1".into(), card.into())?;
    assert!(editor.preview_draft_source(token, card, "6u").is_err());
    assert_eq!(editor.edit(Edit::Undo {})?.parts, before.parts);
    assert_eq!(editor.edit(Edit::Redo {})?.parts, edited.parts);
    let path = test_file("generator-card.tsm").map_err(|why| why.to_string())?;
    editor.save(&path)?;
    let mut reopened = Editor::default();
    reopened.open(&path)?;
    std::fs::remove_file(path).map_err(|why| why.to_string())?;
    let deck = tiara_circuit::spice_netlist::of(reopened.sheet.document(), "source");
    assert!(deck.lines.iter().any(|line| line.ends_with(card)));
    Ok(())
}

#[test]
fn properties_applies_both_fields_as_one_undo_and_round_trips() -> Result<(), String> {
    let mut editor = Editor::default();
    let before = editor.example();
    let id = before.selected[0];
    let mut expected = before.parts.clone();
    let part = expected
        .iter_mut()
        .find(|part| part.id.number() == id)
        .unwrap();
    part.label = "V INPUT".into();
    part.value = "12".into();
    let session = editor.component_properties(id)?.session;
    assert_eq!(editor.snapshot().parts, before.parts);
    assert!(!editor.snapshot().can_undo);
    assert_eq!(
        editor
            .apply_component_properties(&session, "V INPUT".into(), "12".into())?
            .parts,
        expected
    );
    assert!(
        editor
            .apply_component_properties(&session, "again".into(), "1".into())
            .is_err()
    );
    assert_eq!(editor.edit(Edit::Undo {})?.parts, before.parts);
    assert!(!editor.snapshot().can_undo);
    assert_eq!(editor.edit(Edit::Redo {})?.parts, expected);
    let path = test_file("properties.tsm").map_err(|error| error.to_string())?;
    editor.save(&path)?;
    assert_eq!(Editor::default().open(&path)?.parts, expected);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn properties_cancel_unchanged_and_invalid_input_leave_history_and_session_correct()
-> Result<(), String> {
    let mut editor = Editor::default();
    let before = editor.example();
    let id = before.selected[0];
    let session = editor.component_properties(id)?;
    editor.cancel_component_properties(&session.session);
    assert!(
        editor
            .apply_component_properties(&session.session, "X".into(), "20".into())
            .is_err()
    );
    let session = editor.component_properties(id)?;
    for (label, value) in [
        ("x".repeat(257), "10".into()),
        ("V1".into(), "x".repeat(257)),
        ("bad\nlabel".into(), "10".into()),
        ("V1".into(), "\0".into()),
    ] {
        assert!(
            editor
                .apply_component_properties(&session.session, label, value)
                .is_err()
        );
        assert_eq!(editor.snapshot().parts, before.parts);
        assert!(!editor.snapshot().can_undo);
    }
    let unchanged = editor.apply_component_properties(
        &session.session,
        session.part.label,
        session.part.value,
    )?;
    assert_eq!(unchanged.parts, before.parts);
    assert!(!unchanged.can_undo);
    Ok(())
}

#[test]
fn properties_reject_stale_sessions_locked_parts_selection_and_replaced_documents()
-> Result<(), String> {
    let mut editor = Editor::default();
    let original = editor.example();
    let id = original.selected[0];
    let first = editor.component_properties(id)?.session;
    let second = editor.component_properties(id)?.session;
    editor.cancel_component_properties(&first);
    assert!(
        editor
            .apply_component_properties(&first, "X".into(), "1".into())
            .is_err()
    );
    editor.edit(Edit::Value {
        id,
        value: "11".into(),
    })?;
    assert!(
        editor
            .apply_component_properties(&second, "X".into(), "1".into())
            .unwrap_err()
            .contains("changed")
    );
    editor.edit(Edit::Lock { locked: true })?;
    assert!(editor.component_properties(id).is_err());
    editor.edit(Edit::Undo {})?;
    let stale = editor.component_properties(id)?.session;
    editor.example();
    assert!(
        editor
            .apply_component_properties(&stale, "X".into(), "1".into())
            .is_err()
    );
    editor.edit(Edit::Select { id: None })?;
    assert!(editor.component_properties(id).is_err());
    editor.edit(Edit::SelectAll {})?;
    assert!(editor.component_properties(id).is_err());
    Ok(())
}

#[test]
fn native_properties_refusal_is_atomic_and_corrected_values_reopen() -> Result<(), String> {
    let path = test_file("properties-native.tsc").map_err(|error| error.to_string())?;
    let mut sheet = Sheet::default();
    let id = sheet.place("R", Point::new(5, 10));
    sheet.set_value(id, "1k");
    schematic_file::write(&path, &mut sheet).map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    editor.open(&path)?;
    let before = editor.edit(Edit::Select {
        id: Some(id.number()),
    })?;
    let session = editor.component_properties(id.number())?.session;
    assert!(
        editor
            .apply_component_properties(&session, "R CHANGED".into(), "invalid".into())
            .is_err()
    );
    assert_eq!(editor.snapshot().parts, before.parts);
    assert!(!editor.snapshot().can_undo);
    let accepted =
        editor.apply_component_properties(&session, "R CHANGED".into(), "2.2k".into())?;
    assert_eq!(accepted.parts[0].label, "R CHANGED");
    assert_eq!(editor.edit(Edit::Undo {})?.parts, before.parts);
    editor.edit(Edit::Redo {})?;
    editor.save(&path)?;
    assert_eq!(Editor::default().open(&path)?.parts, accepted.parts);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn native_properties_edit_a_startup_preset_on_a_lossy_capacitor() -> Result<(), String> {
    use tiara_circuit::schematic_file::StorageStartup;

    let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/secondary.tsc");
    let mut editor = Editor::default();
    let opened = editor.open(&source)?;
    let capacitor = opened
        .parts
        .iter()
        .find(|part| part.label == "C3")
        .ok_or("Missing C3")?;
    let id = capacitor.id.number();
    let before = editor.edit(Edit::Select { id: Some(id) })?;

    let mut preset = StorageStartup {
        enabled: true,
        value: "invalid_startup".into(),
    };
    let properties = editor.component_properties(id)?;
    assert_eq!(
        properties.storage_startup,
        Some(StorageStartup {
            enabled: true,
            value: "0".into()
        })
    );
    assert!(
        editor
            .apply_component_properties_with_parameters(
                &properties.session,
                "C3 CHANGED".into(),
                properties.part.value.clone(),
                None,
                Some(&preset),
            )
            .is_err()
    );
    assert_eq!(editor.snapshot().parts, before.parts);
    assert!(!editor.snapshot().can_undo);

    editor.cancel_component_properties(&properties.session);
    assert_eq!(editor.snapshot().parts, before.parts);
    let properties = editor.component_properties(id)?;
    preset.value = "125m".into();
    let changed = editor.apply_component_properties_with_parameters(
        &properties.session,
        properties.part.label,
        properties.part.value,
        None,
        Some(&preset),
    )?;
    assert_ne!(changed.parts, before.parts);
    assert_eq!(editor.edit(Edit::Undo {})?.parts, before.parts);
    assert_eq!(editor.edit(Edit::Redo {})?.parts, changed.parts);

    let path = test_file("properties-lossy-capacitor.tsc").map_err(|why| why.to_string())?;
    let result = (|| {
        editor.save(&path)?;
        let reopened = editor.open(&path)?;
        let part = reopened
            .parts
            .iter()
            .find(|part| part.label == "C3")
            .ok_or("Missing saved C3")?;
        let id = part.id.number();
        editor.edit(Edit::Select { id: Some(id) })?;
        assert_eq!(
            editor.component_properties(id)?.storage_startup,
            Some(preset)
        );
        Ok(())
    })();
    let _ = std::fs::remove_file(path);
    result
}
