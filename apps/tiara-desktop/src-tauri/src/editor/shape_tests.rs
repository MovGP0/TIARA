use super::*;

#[test]
fn polygon_command_drag_undo_and_draft_reopen_preserve_order_and_bounds() -> Result<(), String> {
    let mut editor = Editor::default();
    let points = [
        Point::new(5, 6),
        Point::new(3, -2),
        Point::new(-1, 4),
        Point::new(3, 3),
    ];
    let command = serde_json::from_value(serde_json::json!({"type":"polygon","points":points}))
        .map_err(|why| why.to_string())?;
    let placed = editor.edit(command)?;
    let shape = &placed.shapes[0];
    assert_eq!(shape.kind, ShapeKind::Polygon);
    assert_eq!(shape.from, Point::new(-1, -2));
    assert_eq!(shape.to, Point::new(5, 6));
    let drag = |from, to| Edit::Drag {
        id: shape.id.number(),
        from,
        to,
        selected: placed.selected.clone(),
    };
    assert!(editor.edit(drag(shape.to, shape.from)).is_err());
    assert!(
        editor
            .edit(drag(shape.from, Point::new(i32::MAX - 2, 0)))
            .is_err()
    );
    let moved = editor.edit(drag(shape.from, Point::new(2, 1)))?;
    assert_eq!(moved.selected, [shape.id.number()]);
    assert_eq!(moved.shapes[0].points, points.map(|p| p.moved(3, 3)));
    assert_eq!(editor.edit(Edit::Undo {})?.shapes, placed.shapes);
    assert!(
        editor
            .edit(Edit::Polygon {
                points: vec![points[0]; 3]
            })
            .is_err()
    );
    assert!(
        editor
            .edit(Edit::Shape {
                kind: ShapeKind::Arc,
                from: shape.from,
                to: shape.from.moved(5, 0)
            })
            .is_err()
    );
    assert_eq!(editor.edit(Edit::Redo {})?.shapes, moved.shapes);
    let path = test_file("polygon-reopen.tsm").map_err(|why| why.to_string())?;
    editor.save(&path)?;
    let saved = Editor::default().open(&path)?;
    std::fs::remove_file(path).map_err(|why| why.to_string())?;
    assert_eq!(saved.shapes, moved.shapes);
    assert!(saved.parts.is_empty() && saved.wires.is_empty());
    Ok(())
}
