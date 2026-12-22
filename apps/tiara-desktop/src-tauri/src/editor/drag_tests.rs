use super::*;

fn drag(snapshot: &Snapshot, id: u32, to: Point) -> Result<Edit, String> {
    serde_json::from_value(drag_data(snapshot, id, to)?).map_err(|error| error.to_string())
}

fn drag_data(snapshot: &Snapshot, id: u32, to: Point) -> Result<serde_json::Value, String> {
    let part = snapshot
        .parts
        .iter()
        .find(|part| part.id.number() == id)
        .ok_or("part")?;
    Ok(serde_json::json!({
        "type": "drag", "id": id, "from": part.at, "to": to, "selected": snapshot.selected,
    }))
}

#[test]
fn dragging_an_unselected_part_is_one_real_move_and_keeps_wires_and_pins() -> Result<(), String> {
    let mut editor = Editor::default();
    let placed = editor.edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(5, 6),
    })?;
    let id = placed.parts[0].id.number();
    editor.edit(Edit::Place {
        kind: "C".into(),
        at: Point::new(10, 12),
    })?;
    editor.edit(Edit::Wire {
        from: Point::new(8, 6),
        to: Point::new(10, 6),
    })?;
    let before = editor.snapshot();
    let moved = editor.edit(drag(&before, id, Point::new(8, 8))?)?;
    assert_eq!(moved.parts[0].at, Point::new(8, 8));
    assert_eq!(moved.parts[0].pins, before.parts[0].pins);
    assert_eq!(moved.parts[1], before.parts[1]);
    assert_eq!(moved.wires, before.wires);
    assert_eq!(moved.selected, [id]);
    let undo = editor.edit(Edit::Undo {})?;
    assert_eq!(undo.parts, before.parts);
    assert_eq!(undo.wires, before.wires);
    assert_eq!(editor.edit(Edit::Redo {})?.parts, moved.parts);
    Ok(())
}

#[test]
fn dragging_a_group_moves_selected_geometry_once_and_skips_locked_parts() -> Result<(), String> {
    let mut editor = Editor::default();
    let first = editor
        .edit(Edit::Place {
            kind: "R".into(),
            at: Point::new(5, 6),
        })?
        .parts[0]
        .id
        .number();
    editor.edit(Edit::Place {
        kind: "C".into(),
        at: Point::new(10, 12),
    })?;
    editor.edit(Edit::Lock { locked: true })?;
    editor.edit(Edit::Wire {
        from: Point::new(8, 6),
        to: Point::new(10, 6),
    })?;
    editor.edit(Edit::SelectAll {})?;
    let before = editor.snapshot();
    let moved = editor.edit(drag(&before, first, Point::new(8, 8))?)?;
    assert_eq!(moved.parts[0].at, Point::new(8, 8));
    assert_eq!(moved.parts[1], before.parts[1]);
    assert_eq!(moved.wires[0].from, Point::new(11, 8));
    assert_eq!(moved.wires[0].to, Point::new(13, 8));
    assert_eq!(moved.selected, before.selected);
    let undo = editor.edit(Edit::Undo {})?;
    assert_eq!(undo.parts, before.parts);
    assert_eq!(undo.wires, before.wires);
    Ok(())
}

#[test]
fn stale_locked_and_overflowing_drag_requests_leave_document_and_history_unchanged()
-> Result<(), String> {
    let mut editor = Editor::default();
    editor.edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(i32::MAX, 6),
    })?;
    let added = editor.edit(Edit::Place {
        kind: "C".into(),
        at: Point::new(10, 12),
    })?;
    let id = added.parts[1].id.number();
    editor.edit(Edit::SelectAll {})?;
    let before = editor.snapshot();
    let json = serde_json::to_value(&before).map_err(|error| error.to_string())?;
    assert!(editor.edit(drag(&before, id, Point::new(11, 12))?).is_err());
    assert_eq!(
        serde_json::to_value(editor.snapshot()).map_err(|error| error.to_string())?,
        json
    );
    let mut stale = drag_data(&before, id, Point::new(9, 12))?;
    stale["from"]["x"] = 11.into();
    assert!(
        editor
            .edit(serde_json::from_value(stale).map_err(|error| error.to_string())?)
            .is_err()
    );
    editor.edit(Edit::Select { id: Some(id) })?;
    let before = editor.snapshot();
    let stale = drag(&before, id, Point::new(9, 12))?;
    editor.edit(Edit::SelectAll {})?;
    let unchanged = serde_json::to_value(editor.snapshot()).map_err(|error| error.to_string())?;
    assert!(editor.edit(stale).is_err());
    assert_eq!(
        serde_json::to_value(editor.snapshot()).map_err(|error| error.to_string())?,
        unchanged
    );
    editor.edit(Edit::Select { id: Some(id) })?;
    editor.edit(Edit::Lock { locked: true })?;
    let before = editor.snapshot();
    let unchanged = serde_json::to_value(&before).map_err(|error| error.to_string())?;
    assert!(editor.edit(drag(&before, id, Point::new(9, 12))?).is_err());
    assert_eq!(
        serde_json::to_value(editor.snapshot()).map_err(|error| error.to_string())?,
        unchanged
    );
    Ok(())
}

#[test]
fn native_drag_uses_checked_write_and_round_trips_actual_component_positions() -> Result<(), String>
{
    let input = Path::new(env!("TIARA_EXAMPLES")).join("1st Steps/RLC_1.TSC");
    let mut editor = Editor::default();
    let before = editor.open(&input)?;
    let part = before
        .parts
        .iter()
        .find(|part| part.kind == "R")
        .ok_or("native resistor")?;
    let id = part.id.number();
    let destination = part.at.moved(2, 1);
    let moved = editor.edit(drag(&before, id, destination)?)?;
    assert_eq!(
        moved
            .parts
            .iter()
            .find(|part| part.id.number() == id)
            .ok_or("moved part")?
            .at,
        destination
    );
    assert_eq!(moved.wires, before.wires);
    let path = test_file("native-component-drag.tsc").map_err(|error| error.to_string())?;
    editor.save(&path)?;
    let reopened = Editor::default().open(&path)?;
    assert_eq!(reopened.parts, moved.parts);
    assert_eq!(reopened.wires, moved.wires);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}
