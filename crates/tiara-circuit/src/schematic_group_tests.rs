use super::*;
use crate::{
    netlist::nets,
    schematic_document::{Pin, ShapeKind, virtual_connections::ConnectionEnd},
};

#[test]
fn grouping_discovers_direct_runs_and_ports_without_rewiring() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let a = Point::default();
    let b = Point::new(8, 3);
    let bend = Point::new(8, 0);
    let first = sheet.place_pinned("R", a, vec![Pin::new("x", a)]);
    let last = sheet.place("R", b);
    let wire = sheet.draw_wire(a, bend, WireKind::Wire).ok_or("wire")?;
    let tail = sheet.draw_wire(bend, b, WireKind::Wire).ok_or("wire")?;
    sheet.draw_wire(Point::new(4, -3), Point::new(4, 3), WireKind::Wire);
    sheet.draw_wire(Point::new(-4, 0), a, WireKind::Wire);
    sheet.draw_wire(Point::new(-4, -2), a, WireKind::Wire);
    let before = nets(sheet.document());
    sheet.select(first, false);
    assert!(sheet.group_selection().is_err());
    sheet.select(last, true);
    sheet.group_selection()?;
    let views = sheet.document().group_views();
    assert_eq!(views[0].members, [first, last, wire, tail]);
    assert_eq!(views[0].ports.len(), 1);
    let port = &views[0].ports[0];
    assert_eq!((port.owner, port.at, port.bus), (first, a, false));
    assert_eq!(nets(sheet.document()), before);
    assert!(sheet.group_selection().is_err());
    sheet.select(first, false);
    assert!(!sheet.document().is_selected(last));
    sheet.ungroup_selection()?;
    assert!(sheet.document().groups().is_empty());
    assert_eq!(nets(sheet.document()), before);
    sheet.undo();
    assert_eq!(sheet.document().group_views(), views);
    sheet.undo();
    assert!(sheet.document().groups().is_empty());
    sheet.redo();
    assert_eq!(sheet.document().group_views(), views);
    Ok(())
}

#[test]
fn ports_use_inner_wire_ends_and_separate_buses_from_scalar_junctions() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let at = Point::new(2, 2);
    let scalar = sheet
        .draw_wire(Point::new(-2, 2), at, WireKind::Wire)
        .ok_or("wire")?;
    let bus = sheet
        .draw_wire(at, Point::new(2, 8), WireKind::Bus)
        .ok_or("bus")?;
    sheet.draw_wire(at, Point::new(12, 2), WireKind::Wire);
    sheet.create_group("Links", None)?;
    let id = sheet.document().groups()[0].id;
    sheet.assign_group(&[scalar, bus], Some(id))?;
    let views = sheet.document().group_views();
    assert_eq!(views[0].ports.len(), 1);
    assert_eq!(views[0].ports[0].owner, scalar);
    sheet.draw_wire(at, Point::new(2, -8), WireKind::Bus);
    let both = sheet.document().group_views();
    assert_eq!(both[0].ports.len(), 2);
    assert_eq!(both[0].ports[0], views[0].ports[0]);
    assert_eq!(both[0].ports[1].owner, bus);
    assert!(both[0].ports[1].bus);
    Ok(())
}

#[test]
fn focused_hierarchy_has_exclusive_ownership_and_rejects_cycles_atomically() -> Result<(), String> {
    let mut sheet = Sheet::default();
    sheet.create_group(" Left ", None)?;
    let left = sheet.document().groups()[0].id;
    assert!(sheet.create_group("LEFT", None).is_err());
    sheet.create_group("Right", None)?;
    let right = sheet.document().groups()[1].id;
    sheet.focus_group(Some(left))?;
    let a = sheet.place("R", Point::default());
    let b = sheet.place("C", Point::new(1, 1));
    sheet.assign_new_group_members(&[a, b], left)?;
    sheet.select(a, true);
    sheet.group_selection_in(Some(left))?;
    let child = sheet.document().groups()[2].id;
    assert!(sheet.document().groups()[0].members.is_empty());
    assert_eq!(sheet.document().group_views()[0].members, [a, b]);
    let snapshot = sheet.document().clone();
    assert!(sheet.reparent_group(left, Some(child)).is_err());
    assert!(sheet.rename_group(right, "left").is_err());
    assert!(sheet.assign_group(&[a, Id::none()], Some(right)).is_err());
    assert!(sheet.document().same_contents(&snapshot));
    sheet.reparent_group(child, Some(right))?;
    sheet.rename_group(child, "Passive")?;
    sheet.assign_group(&[a], Some(left))?;
    assert_eq!(sheet.document().group_views()[1].members, [b]);
    sheet.focus_group(Some(child))?;
    assert!(!sheet.document().has_selection());
    sheet.dissolve_group(child)?;
    assert_eq!(sheet.document().active_group(), Some(right));
    assert_eq!(sheet.document().groups()[1].members, BTreeSet::from([b]));
    sheet.select(b, false);
    sheet.delete_selection();
    assert!(sheet.document().valid_groups());
    assert!(sheet.document().groups()[1].members.is_empty());
    sheet.undo();
    assert!(sheet.document().groups()[1].members.contains(&b));
    Ok(())
}

#[test]
fn clipboard_remaps_complete_subtrees_and_mixed_items_only()
-> Result<(), Box<dyn std::error::Error>> {
    let mut sheet = Sheet::default();
    let a = sheet.place("R", Point::default());
    let b = sheet.place("C", Point::new(5, 0));
    let wire = sheet
        .draw_wire(Point::default(), Point::new(5, 0), WireKind::Wire)
        .ok_or("wire")?;
    let label = sheet.add_virtual_label(
        ConnectionEnd {
            id: wire,
            pin: None,
        },
        "SIG",
        Point::default(),
    )?;
    let shape = sheet
        .draw_shape(ShapeKind::Rectangle, Point::new(1, 1), Point::new(3, 3))
        .ok_or("shape")?;
    let text = sheet.write_text("test".into(), Point::new(1, 4));
    sheet.create_group("A", None)?;
    let root = sheet.document().groups()[0].id;
    sheet.create_group("B", Some(root))?;
    let child = sheet.document().groups()[1].id;
    sheet.assign_group(&[a, b, wire], Some(root))?;
    sheet.assign_group(&[shape, text, label], Some(child))?;
    sheet.select(a, false);
    sheet.capture_selection()?;
    assert!(sheet.clipboard().document().groups().is_empty());
    sheet.select_all();
    sheet.capture_selection()?;
    let prior = sheet.document().clone();
    sheet.paste_selection_checked(Point::new(20, 0))?;
    let doc = sheet.document();
    let groups = doc.groups();
    assert!(doc.valid_groups());
    assert_eq!(groups.len(), 4);
    assert_eq!(groups[2].name, "A 2");
    assert_eq!(groups[3].parent, Some(groups[2].id));
    assert_eq!(
        groups[2].members,
        BTreeSet::from([doc.parts()[2].id, doc.parts()[3].id, doc.wires()[1].id])
    );
    let pasted_label = doc.virtual_connections().0[1].id;
    assert_eq!(
        groups[3].members,
        BTreeSet::from([doc.shapes()[1].id, doc.notes()[1].id, pasted_label])
    );
    sheet.undo();
    assert!(sheet.document().same_contents(&prior));
    Ok(())
}
