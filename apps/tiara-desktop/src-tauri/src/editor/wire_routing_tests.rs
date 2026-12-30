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
    let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc");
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

fn resistors(xs: &[i32]) -> Result<Editor, String> {
    let mut editor = Editor::default();
    for &x in xs {
        editor.edit(Edit::Place {
            kind: "R".into(),
            at: Point::new(x, 0),
        })?;
    }
    Ok(editor)
}

#[test]
fn insert_collision_is_atomic_and_paste_searches_past_the_entire_group() -> Result<(), String> {
    let mut editor = resistors(&[0, 20])?;
    let place = |x| Edit::Place {
        kind: "R".into(),
        at: Point::new(x, 0),
    };
    assert!(editor.edit(place(1)).is_err_and(|e| e.contains("overlap")));
    editor.edit(Edit::SelectAll {})?;
    let original = editor.edit(Edit::Group {})?;
    assert!(editor.edit(place(10)).is_err_and(|e| e.contains("group")));
    assert_eq!(editor.snapshot().parts, original.parts);
    editor.edit(Edit::Copy {})?;
    let pasted = editor.edit(Edit::Paste {})?;
    assert_eq!(pasted.groups.len(), 2);
    assert_ne!(pasted.parts[2].at, Point::new(2, 2));
    assert_eq!(
        pasted.parts[3].at,
        Point::new(pasted.parts[2].at.x + 20, pasted.parts[2].at.y)
    );
    let restored = editor.edit(Edit::Undo {})?;
    assert_eq!(restored.parts, original.parts);
    assert_eq!(restored.groups, original.groups);
    editor.edit(Edit::FocusGroup {
        id: Some(original.groups[0].id),
    })?;
    let inside = editor.edit(place(10))?;
    assert!(inside.groups[0].members.contains(&inside.parts[2].id));
    Ok(())
}

#[test]
fn component_motion_checks_subgrid_extents_in_all_modes() -> Result<(), String> {
    for automatic in [false, true] {
        let mut editor = resistors(&[0, 20])?;
        let original = editor.snapshot();
        let id = original.parts[1].id.number();
        editor.edit(Edit::Select { id: Some(id) })?;
        // The resistor centers are on different grid lines, but their bodies overlap.
        let target = Point::new(0, 1);
        let from = original.parts[1].at;
        for edit in [
            Edit::Move { dx: -20, dy: 1 },
            Edit::Drag {
                id,
                selected: vec![id],
                from,
                to: target,
            },
            Edit::ComponentPlacement(ComponentPlacement {
                id,
                owner: editor.interactive_owner(),
                from,
                at: target,
                rotation: Rotation::None,
                from_rotation: Rotation::None,
            }),
        ] {
            assert!(
                editor
                    .edit_with_wire_routing(edit, automatic)
                    .is_err_and(|e| e.contains("overlap"))
            );
            assert_eq!(editor.snapshot().parts, original.parts);
        }
        let safe = editor.edit_with_wire_routing(Edit::Move { dx: -20, dy: 2 }, automatic)?;
        assert_eq!(safe.parts[1].at, Point::new(0, 2));
        assert_eq!(editor.edit(Edit::Undo {})?.parts, original.parts);
        assert_eq!(editor.edit(Edit::Undo {})?.parts.len(), 1);
    }
    Ok(())
}

#[test]
fn group_frames_protect_open_space_and_sibling_borders() -> Result<(), String> {
    let mut editor = resistors(&[0, 20, 40, 60])?;
    let ids: Vec<_> = editor
        .snapshot()
        .parts
        .iter()
        .map(|p| p.id.number())
        .collect();
    editor.edit(Edit::SelectMany {
        ids: ids[..2].to_vec(),
        add: false,
    })?;
    let grouped = editor.edit(Edit::Group {})?;
    let group = grouped.groups[0].id;
    editor.edit(Edit::Select { id: Some(ids[2]) })?;
    let drag = Edit::Drag {
        id: ids[2],
        from: Point::new(40, 0),
        to: Point::new(10, 0),
        selected: vec![ids[2]],
    };
    #[cfg(feature = "desktop")]
    assert!(
        editor
            .route_preview(&drag, false)
            .is_err_and(|e| e.contains("group"))
    );
    assert!(editor.edit(drag).is_err_and(|e| e.contains("group")));
    editor.edit(Edit::SelectMany {
        ids: ids[..2].to_vec(),
        add: false,
    })?;
    assert!(
        editor
            .edit(Edit::Move { dx: 30, dy: 0 })
            .is_err_and(|e| e.contains("group"))
    );
    editor.edit(Edit::SelectMany {
        ids: ids[2..].to_vec(),
        add: false,
    })?;
    let pair = editor.edit(Edit::Group {})?;
    // At 8 grid steps only the padded outlines intersect.
    assert!(
        editor
            .edit(Edit::Move { dx: -12, dy: 0 })
            .is_err_and(|e| e.contains("overlap"))
    );
    assert_eq!(editor.snapshot().groups, pair.groups);
    assert_eq!(editor.snapshot().parts, pair.parts);
    let clear = editor.edit(Edit::Move { dx: -11, dy: 0 })?;
    assert_eq!(clear.parts[2].at, Point::new(29, 0));
    editor.edit(Edit::FocusGroup { id: Some(group) })?;
    editor.edit(Edit::Select { id: Some(ids[0]) })?;
    assert_eq!(
        editor.edit(Edit::Move { dx: 4, dy: 0 })?.parts[0].at,
        Point::new(4, 0)
    );
    editor.edit(Edit::Select { id: Some(ids[1]) })?;
    assert!(
        editor
            .edit(Edit::Move { dx: 1, dy: 0 })
            .is_err_and(|e| e.contains("overlap"))
    );
    Ok(())
}

#[test]
fn automatic_wiring_prefers_a_detour_and_drag_and_keyboard_keep_the_two_pins() -> Result<(), String>
{
    let mut editor = resistors(&[0, 20, 10])?;
    let before = editor.snapshot();
    let from = Point::new(3, 0);
    let to = Point::new(17, 0);
    let routed = editor.edit_with_wire_routing(Edit::Wire { from, to }, true)?;
    assert_eq!(routed.parts, before.parts);
    assert!(routed.wires.len() >= 3);
    for x in 7..=13 {
        assert!(
            routed
                .wires
                .iter()
                .all(|w| !tiara_circuit::netlist::on_segment(Point::new(x, 0), w.from, w.to))
        );
    }
    let id = routed.parts[0].id;
    let drag = Edit::Drag {
        id: id.number(),
        from: Point::default(),
        to: Point::new(-2, 4),
        selected: routed.selected.clone(),
    };
    let dragged = editor.edit_with_wire_routing(drag, true)?;
    let nudged = editor.edit_with_wire_routing(Edit::Move { dx: -1, dy: 0 }, true)?;
    assert_eq!(nudged.parts[0].at, Point::new(-3, 4));
    let nets = tiara_circuit::netlist::nets(editor.sheet.document());
    assert_eq!(nets.len(), 1);
    assert!(nets[0].holds(Point::new(0, 4)) && nets[0].holds(to));
    assert_eq!(
        nets[0].pins,
        [(id, "2".to_owned()), (routed.parts[1].id, "1".to_owned())]
    );
    assert_eq!(editor.edit(Edit::Undo {})?.wires, dragged.wires);
    assert_eq!(editor.edit(Edit::Undo {})?.wires, routed.wires);
    let manual = editor.edit_with_wire_routing(Edit::Move { dx: -1, dy: 0 }, false)?;
    assert_eq!(manual.wires, routed.wires);
    Ok(())
}

#[test]
fn automatic_wiring_shifts_one_free_blocker_only_as_a_last_resort() -> Result<(), String> {
    let mut editor = resistors(&[0, 20])?;
    // Imported sheets may contain a blocker that new placements would reject.
    editor
        .sheet
        .place_pinned("R", Point::new(4, 0), definition("R").0);
    let before = editor.snapshot();
    let connect = || Edit::Wire {
        from: Point::new(3, 0),
        to: Point::new(17, 0),
    };
    let routed = editor.edit_with_wire_routing(connect(), true)?;
    assert_eq!(routed.parts[..2], before.parts[..2]);
    // Both resistor bodies extend 0.75 grid units past their center lines.
    assert_eq!(routed.parts[2].at.y.abs(), 2);
    assert_eq!(routed.wires.len(), 1);
    let nets = tiara_circuit::netlist::nets(editor.sheet.document());
    assert_eq!(nets[0].parts, [before.parts[0].id, before.parts[1].id]);
    let restored = editor.edit(Edit::Undo {})?;
    assert_eq!(restored.parts, before.parts);
    assert!(restored.wires.is_empty());
    assert_eq!(editor.edit(Edit::Redo {})?.parts, routed.parts);
    editor.edit(Edit::Undo {})?;
    editor.edit(Edit::Select {
        id: Some(before.parts[2].id.number()),
    })?;
    let locked = editor.edit(Edit::Lock { locked: true })?;
    assert!(editor.edit_with_wire_routing(connect(), true).is_err());
    assert_eq!(editor.snapshot().parts, locked.parts);
    assert!(editor.snapshot().wires.is_empty());
    Ok(())
}

#[test]
fn nested_schematic_groups_focus_placement_editing_and_reopen() -> Result<(), String> {
    let mut editor = resistors(&[0, 12, 24])?;
    for (a, b) in [(3, 9), (15, 21)] {
        editor.edit_with_wire_routing(
            Edit::Wire {
                from: Point::new(a, 0),
                to: Point::new(b, 0),
            },
            true,
        )?;
    }
    let source = editor.snapshot();
    let first = source.parts[0].id;
    let second = source.parts[1].id;
    let outside = source.parts[2].id;
    editor.edit(Edit::SelectMany {
        ids: vec![first.number(), second.number()],
        add: false,
    })?;
    let grouped = editor.edit(Edit::Group {})?;
    let group = &grouped.groups[0];
    assert_eq!(group.ports.len(), 1);
    assert_eq!(group.ports[0].at, Point::new(15, 0));
    let moved = editor.edit(Edit::Move { dx: 0, dy: 4 })?;
    assert_eq!(moved.groups[0].ports[0].key, group.ports[0].key);
    assert_eq!(moved.groups[0].ports[0].at, Point::new(15, 4));
    assert_eq!(moved.parts[2], source.parts[2]);
    assert_eq!(editor.edit(Edit::Undo {})?.groups, grouped.groups);
    editor.edit(Edit::RenameGroup {
        id: group.id,
        name: "Front end".into(),
    })?;
    let nested = editor.edit(Edit::CreateGroup {
        name: "Filter".into(),
        parent: Some(group.id),
    })?;
    let child = nested.groups[1].id;
    editor.edit(Edit::AssignGroup {
        ids: vec![first],
        target: Some(child),
    })?;
    let path = test_file("group-focus.tsm").map_err(|why| why.to_string())?;
    editor.save(&path)?;
    let focused = editor.edit(Edit::FocusGroup { id: Some(child) })?;
    assert!(!focused.modified);
    assert_eq!(focused.active_group, Some(child));
    assert_eq!(editor.edit(Edit::SelectAll {})?.selected, [first.number()]);
    assert!(
        editor
            .edit(Edit::Value {
                id: outside.number(),
                value: "8k".into()
            })
            .is_err()
    );
    assert_eq!(editor.snapshot().parts[2], source.parts[2]);
    let placed = editor.edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(0, 12),
    })?;
    let added = placed.parts[3].id;
    assert_eq!(placed.groups[1].members, [first, added]);
    let mut copy = Editor::default();
    editor.save(&path)?;
    let loaded = copy.open(&path)?;
    std::fs::remove_file(path).map_err(|why| why.to_string())?;
    assert_eq!(loaded.groups, placed.groups);
    assert_eq!(loaded.active_group, None);
    assert!(
        copy.edit(Edit::ReparentGroup {
            id: group.id,
            parent: Some(child)
        })
        .is_err()
    );
    let dissolved = copy.edit(Edit::DeleteGroup { id: child })?;
    assert_eq!(dissolved.groups.len(), 1);
    assert!(dissolved.groups[0].members.contains(&first));
    assert_eq!(dissolved.parts, placed.parts);
    assert_eq!(dissolved.wires, placed.wires);
    assert_eq!(copy.edit(Edit::Undo {})?.groups, placed.groups);
    Ok(())
}
