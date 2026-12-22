use super::*;

#[test]
fn routed_wires_and_buses_keep_selection_and_reference_per_leg_undo() -> Result<(), String> {
    for bus in [false, true] {
        let path = test_file(if bus { "auto-bus.tsm" } else { "auto-wire.tsm" })
            .map_err(|error| error.to_string())?;
        let mut editor = Editor::default();
        let placed = editor.edit(Edit::Place {
            kind: "R".into(),
            at: Point::new(0, 0),
        })?;
        editor.save(&path)?;
        let from = Point::new(-8, 3);
        let to = Point::new(4, -6);
        let action = if bus {
            Edit::Bus { from, to }
        } else {
            Edit::Wire { from, to }
        };
        let routed = editor.edit_with_wire_routing(action, true)?;
        let wires = &routed.wires;
        assert_eq!(wires.len(), 2);
        assert_eq!((wires[0].from, wires[0].to), (from, Point::new(4, 3)));
        assert_eq!((wires[1].from, wires[1].to), (Point::new(4, 3), to));
        assert!(
            wires
                .iter()
                .all(|wire| wire.kind == if bus { WireKind::Bus } else { WireKind::Wire })
        );
        assert_eq!(routed.selected, placed.selected);
        assert!(routed.modified);
        let undo = editor.edit(Edit::Undo {})?;
        assert_eq!(undo.wires.len(), 1);
        assert_eq!(undo.wires[0].to, Point::new(4, 3));
        let undo = editor.edit(Edit::Undo {})?;
        assert!(undo.wires.is_empty());
        assert!(!undo.modified);
        assert_eq!(undo.selected, placed.selected);
        editor.edit(Edit::Redo {})?;
        let redone = editor.edit(Edit::Redo {})?;
        assert_eq!(redone.wires, routed.wires);
        std::fs::remove_file(path).map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[test]
fn disabled_routing_raw_edits_axis_aligned_wires_and_noop_endpoints_keep_their_meaning()
-> Result<(), String> {
    let mut editor = Editor::default();
    let from = Point::new(0, 0);
    let to = Point::new(8, 4);
    let direct = editor.edit_with_wire_routing(Edit::Wire { from, to }, false)?;
    assert_eq!(direct.wires.len(), 1);
    assert_eq!((direct.wires[0].from, direct.wires[0].to), (from, to));
    assert_eq!(editor.edit(Edit::Wire { from, to })?.wires.len(), 2);
    assert_eq!(
        editor
            .edit_with_wire_routing(
                Edit::Wire {
                    from,
                    to: Point::new(0, 9)
                },
                true
            )?
            .wires
            .len(),
        3
    );
    assert_eq!(
        editor
            .edit_with_wire_routing(
                Edit::Wire {
                    from,
                    to: Point::new(9, 0)
                },
                true
            )?
            .wires
            .len(),
        4
    );
    let before = serde_json::to_value(editor.snapshot()).map_err(|error| error.to_string())?;
    editor.edit_with_wire_routing(Edit::Wire { from, to: from }, true)?;
    assert_eq!(
        serde_json::to_value(editor.snapshot()).map_err(|error| error.to_string())?,
        before
    );
    Ok(())
}

#[test]
fn native_routing_round_trips_and_a_refused_second_leg_accepts_neither_leg() -> Result<(), String> {
    let source = Path::new(env!("TIARA_EXAMPLES")).join("1st Steps/RLC_1.TSC");
    let path = test_file("auto-wire-native.tsc").map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    let initial = editor.open(&source)?;
    let before = serde_json::to_value(editor.snapshot()).map_err(|error| error.to_string())?;
    assert!(
        editor
            .edit_with_wire_routing(
                Edit::Wire {
                    from: Point::new(0, 0),
                    to: Point::new(8, i32::MAX)
                },
                true
            )
            .is_err()
    );
    assert_eq!(
        serde_json::to_value(editor.snapshot()).map_err(|error| error.to_string())?,
        before
    );
    let from = Point::new(200, 200);
    let to = Point::new(208, 204);
    let routed = editor.edit_with_wire_routing(Edit::Wire { from, to }, true)?;
    assert_eq!(routed.wires.len(), initial.wires.len() + 2);
    editor.save(&path)?;
    let mut reopened = Editor::default();
    let loaded = reopened.open(&path)?;
    assert!(
        loaded
            .wires
            .iter()
            .any(|wire| wire.from == from && wire.to == Point::new(208, 200))
    );
    assert!(
        loaded
            .wires
            .iter()
            .any(|wire| wire.from == Point::new(208, 200) && wire.to == to)
    );
    assert_eq!(loaded.wires.len(), routed.wires.len());
    assert!(!loaded.modified);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}
