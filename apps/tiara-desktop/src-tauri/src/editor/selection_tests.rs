use super::*;

#[test]
fn jumper_selection_follows_the_clock_across_the_sheet_without_editing() -> Result<(), String> {
    if std::env::var_os("TIARA_TINA_HOME").is_none() {
        return Ok(());
    }
    let mut editor = Editor::default();
    let before =
        editor.open(&std::path::Path::new(env!("TIARA_EXAMPLES")).join("MEAS/TC-0500.TSC"))?;
    let wire_at = |x, y| {
        before
            .wires
            .iter()
            .find(|w| w.from == Point::new(x, y))
            .unwrap()
            .id
            .number()
    };
    let local = wire_at(13, 40);
    let remote = wire_at(30, 18);
    let inverted = wire_at(30, 43);
    let owner = editor.interactive_owner();
    let selected = editor.edit(Edit::SelectNet { id: local })?;
    assert!(selected.selected.contains(&remote));
    assert!(selected.selected.contains(&local));
    assert!(!selected.selected.contains(&inverted));
    assert!(
        selected
            .selected
            .iter()
            .all(|id| before.wires.iter().any(|w| w.id.number() == *id))
    );
    assert_eq!(
        editor.edit(Edit::SelectNet { id: remote })?.selected,
        selected.selected
    );
    assert_eq!(selected.modified, before.modified);
    assert_eq!(selected.can_undo, before.can_undo);
    assert_eq!(editor.interactive_owner(), owner);
    assert!(
        editor
            .edit(Edit::SelectNet {
                id: before.parts[0].id.number()
            })
            .is_err()
    );
    assert_eq!(editor.snapshot().selected, selected.selected);
    assert_eq!(
        editor.edit(Edit::Select { id: Some(local) })?.selected,
        [local]
    );
    Ok(())
}

#[test]
fn group_selection_is_atomic_covers_all_items_and_does_not_change_history() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(10, 10),
    })?;
    editor.edit(Edit::Place {
        kind: "C".into(),
        at: Point::new(20, 10),
    })?;
    editor.edit(Edit::Lock { locked: true })?;
    editor.edit(Edit::Wire {
        from: Point::new(13, 10),
        to: Point::new(17, 10),
    })?;
    editor.edit(Edit::Shape {
        kind: ShapeKind::Rectangle,
        from: Point::new(5, 5),
        to: Point::new(8, 8),
    })?;
    editor.edit(Edit::Note {
        kind: NoteKind::Text,
        at: Point::new(5, 15),
    })?;
    editor.sheet.mark_saved();
    let before = editor.snapshot();
    let ids: Vec<_> = before
        .parts
        .iter()
        .map(|part| part.id.number())
        .chain(before.wires.iter().map(|wire| wire.id.number()))
        .chain(before.shapes.iter().map(|shape| shape.id.number()))
        .chain(before.notes.iter().map(|note| note.id.number()))
        .collect();
    let selected = editor.edit(Edit::SelectMany {
        ids: ids.clone(),
        add: false,
    })?;
    assert_eq!(selected.selected, ids);
    assert_eq!(selected.parts, before.parts);
    assert_eq!(selected.wires, before.wires);
    assert_eq!(selected.shapes, before.shapes);
    assert_eq!(selected.notes, before.notes);
    assert_eq!(
        (selected.modified, selected.can_undo, selected.can_redo),
        (before.modified, before.can_undo, before.can_redo)
    );
    let unchanged = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(
        editor
            .edit(Edit::SelectMany {
                ids: vec![ids[0], u32::MAX],
                add: false
            })
            .is_err()
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), unchanged);
    editor.edit(Edit::SelectMany {
        ids: Vec::new(),
        add: false,
    })?;
    let first = editor.edit(Edit::SelectMany {
        ids: vec![ids[0], ids[0]],
        add: true,
    })?;
    assert_eq!(first.selected, [ids[0]]);
    let added = editor.edit(Edit::SelectMany {
        ids: vec![ids[1]],
        add: true,
    })?;
    assert_eq!(added.selected, ids[..2]);
    assert!(!added.modified);
    Ok(())
}

#[test]
fn group_selection_in_a_native_circuit_keeps_the_saved_bytes() -> Result<(), String> {
    let input = Path::new(env!("TIARA_EXAMPLES")).join("1st Steps/RLC_1.TSC");
    let source = std::fs::read(&input).map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    let opened = editor.open(&input)?;
    let ids: Vec<_> = opened
        .parts
        .iter()
        .take(2)
        .map(|part| part.id.number())
        .collect();
    assert_eq!(ids.len(), 2);
    let selected = editor.edit(Edit::SelectMany {
        ids: ids.clone(),
        add: false,
    })?;
    assert_eq!(selected.selected, ids);
    assert!(!selected.modified);
    let output = test_file("group-selection-native.tsc").map_err(|error| error.to_string())?;
    editor.save(&output)?;
    assert_eq!(
        std::fs::read(&output).map_err(|error| error.to_string())?,
        source
    );
    std::fs::remove_file(output).map_err(|error| error.to_string())?;
    Ok(())
}
