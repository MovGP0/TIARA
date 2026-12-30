use super::*;
use crate::schematic_document::Pin;

const fn p(x: i32, y: i32) -> Point {
    Point::new(x, y)
}

fn terminal(sheet: &mut Sheet, at: Point) -> Id {
    sheet.place_pinned("X", at, vec![Pin::new("1", Point::default())])
}

fn wire(sheet: &mut Sheet, from: Point, to: Point) {
    sheet.draw_wire(from, to, WireKind::Wire);
}

#[test]
fn stretching_an_attached_wire_retains_its_name_label_and_single_undo() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let left = sheet.place_pinned(
        "R",
        p(0, 0),
        vec![Pin::new("1", p(-3, 0)), Pin::new("2", p(3, 0))],
    );
    let right = terminal(&mut sheet, p(17, 0));
    sheet.load_wire(&[p(3, 0), p(17, 0)], Some(("Sense".into(), true)));
    let id = sheet.document.wires[0].id;
    let end = ConnectionEnd { id, pin: None };
    sheet.add_virtual_label(end, "OUT", p(2, 1))?;
    sheet.select(left, false);
    let bounds = BTreeMap::from([
        (
            left,
            Body {
                left: -3,
                top: 0,
                right: 3,
                bottom: 0,
            },
        ),
        (
            right,
            Body {
                left: 17,
                top: 0,
                right: 23,
                bottom: 0,
            },
        ),
    ]);
    let before = sheet.document.clone();
    sheet.move_connected(2, 5, &bounds)?;
    let after = sheet.document.clone();
    let [a, b] = after.wires() else {
        return Err("Expected one bend".into());
    };
    assert_eq!(
        (a.id, a.from, a.to, b.from, b.to),
        (id, p(5, 5), p(17, 5), p(17, 5), p(17, 0))
    );
    assert_eq!(a.identifier, before.wires[0].identifier);
    assert_eq!(b.identifier, a.identifier);
    let labels = after.virtual_connections().0;
    assert_eq!(labels[0].end, end);
    assert_eq!(labels[0].label, "OUT");
    assert_eq!(
        netlist::nets(&after)[0].pins,
        [(left, "2".into()), (right, "1".into())]
    );
    sheet.undo();
    assert!(sheet.document.same_contents(&before));
    assert!(sheet.document.is_selected(left));
    sheet.redo();
    assert!(sheet.document.same_contents(&after));
    Ok(())
}

#[test]
fn a_moved_group_carries_internal_bends_but_keeps_the_loose_end_fixed() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let a = terminal(&mut sheet, p(0, 0));
    let b = terminal(&mut sheet, p(8, 6));
    let c = terminal(&mut sheet, p(20, 0));
    wire(&mut sheet, p(0, 0), p(8, 0));
    wire(&mut sheet, p(8, 0), p(8, 6));
    wire(&mut sheet, p(20, 0), p(30, 0));
    wire(&mut sheet, p(0, 20), p(8, 20));
    let untouched = sheet.document.wires[3].clone();
    sheet.select(a, false);
    sheet.select(b, true);
    sheet.select(c, true);
    sheet.move_connected(2, 3, &BTreeMap::new())?;
    let wires = sheet.document.wires();
    assert_eq!((wires[0].from, wires[0].to), (p(2, 3), p(10, 3)));
    assert_eq!((wires[1].from, wires[1].to), (p(10, 3), p(10, 9)));
    assert!(wires.iter().any(|w| w.to == p(30, 0)));
    assert!(wires.contains(&untouched));
    Ok(())
}

#[test]
fn moving_one_pin_at_a_shared_branch_adds_one_lead_and_keeps_the_junction() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let a = terminal(&mut sheet, p(0, 0));
    let b = terminal(&mut sheet, p(0, 0));
    sheet.set_selection_locked(true);
    for end in [p(-5, 0), p(5, 0), p(0, 5)] {
        wire(&mut sheet, p(0, 0), end);
    }
    let old = sheet.document.wires.clone();
    sheet.select(a, true);
    sheet.move_connected(0, -4, &BTreeMap::new())?;
    assert_eq!(sheet.document.wires[..3], old);
    assert_eq!(sheet.document.wires.len(), 4);
    let lead = &sheet.document.wires[3];
    assert_eq!((lead.from, lead.to), (p(0, 0), p(0, -4)));
    assert_eq!(netlist::nets(&sheet.document)[0].parts, [a, b]);
    assert_eq!(sheet.document.parts[1].at, p(0, 0));
    Ok(())
}

#[test]
fn selected_wire_keeps_its_stationary_terminal() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let a = terminal(&mut sheet, p(0, 0));
    let b = terminal(&mut sheet, p(10, 0));
    wire(&mut sheet, p(0, 0), p(10, 0));
    sheet.select(a, false);
    sheet.select(sheet.document.wires[0].id, true);
    sheet.move_connected(2, 3, &BTreeMap::new())?;
    assert_eq!(netlist::nets(&sheet.document)[0].parts, [a, b]);
    assert!(
        sheet
            .document
            .wires
            .iter()
            .all(|w| sheet.document.is_selected(w.id))
    );
    assert_eq!(sheet.document.wires.last().map(|w| w.to), Some(p(10, 0)));
    Ok(())
}

#[test]
fn scalar_tap_does_not_drag_its_bus() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let a = terminal(&mut sheet, p(0, 0));
    sheet.draw_wire(p(0, 0), p(10, 0), WireKind::Bus);
    wire(&mut sheet, p(0, 0), p(-5, 0));
    let bus = sheet.document.wires[0].clone();
    sheet.select(a, false);
    sheet.move_connected(0, 4, &BTreeMap::new())?;
    assert_eq!(sheet.document.wires[0], bus);
    let nets = netlist::nets(&sheet.document);
    assert_eq!(nets.len(), 2);
    assert!(nets[0].is_a_bus && nets[0].parts.is_empty());
    assert!(!nets[1].is_a_bus && nets[1].parts == [a]);
    Ok(())
}

#[test]
fn a_power_tap_in_the_middle_of_a_span_gets_a_real_junction() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let a = terminal(&mut sheet, p(0, 0));
    let b = terminal(&mut sheet, p(12, 0));
    wire(&mut sheet, p(0, 0), p(12, 0));
    let marker =
        sheet.place_pinned_with_value("PowerRail", p(6, 0), vec![Pin::new("1", p(0, 0))], "VCC");
    sheet.move_connected(0, -4, &BTreeMap::new())?;
    assert_eq!(sheet.document.wires.len(), 3);
    assert_eq!(netlist::nets(&sheet.document)[0].parts, [a, b, marker]);
    Ok(())
}

#[test]
fn a_fixed_power_tap_remains_connected_when_the_wire_end_moves() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let a = terminal(&mut sheet, p(0, 0));
    let b = terminal(&mut sheet, p(12, 0));
    wire(&mut sheet, p(0, 0), p(12, 0));
    let marker =
        sheet.place_pinned_with_value("PowerRail", p(6, 0), vec![Pin::new("1", p(0, 0))], "VCC");
    sheet.select(a, false);
    sheet.move_connected(0, 4, &BTreeMap::new())?;
    assert!(
        sheet
            .document
            .wires()
            .iter()
            .any(|w| w.from == p(6, 0) && w.to == p(12, 0))
    );
    assert_eq!(netlist::nets(&sheet.document)[0].parts, [a, b, marker]);
    Ok(())
}

#[test]
fn accidental_contacts_and_range_failures_are_atomic() {
    let mut sheet = Sheet::default();
    let moving = terminal(&mut sheet, p(0, 0));
    wire(&mut sheet, p(0, 0), p(10, 0));
    wire(&mut sheet, p(0, 4), p(-10, 4));
    let fixed = terminal(&mut sheet, p(20, 0));
    sheet.select(moving, false);
    let bounds = BTreeMap::from([
        (
            moving,
            Body {
                left: 0,
                top: 0,
                right: 2,
                bottom: 1,
            },
        ),
        (
            fixed,
            Body {
                left: 20,
                top: 0,
                right: 22,
                bottom: 1,
            },
        ),
    ]);
    let before = sheet.document.clone();
    let mut sheet = Sheet::holding(before.clone());
    assert!(sheet.move_connected(0, 4, &BTreeMap::new()).is_err());
    assert!(sheet.move_connected(19, 0, &bounds).is_err());
    assert!(sheet.move_connected(0, 3, &bounds).is_err());
    assert!(sheet.move_connected(i32::MAX, 0, &bounds).is_err());
    assert_eq!(sheet.document, before);
    assert!(!sheet.can_undo());
}

fn grouped() -> Result<(Sheet, Id, Id), String> {
    let mut sheet = Sheet::default();
    let a = terminal(&mut sheet, p(0, 0));
    let b = terminal(&mut sheet, p(4, 0));
    terminal(&mut sheet, p(14, 0));
    wire(&mut sheet, p(0, 0), p(4, 0));
    wire(&mut sheet, p(4, 0), p(14, 0));
    let external = sheet.document.wires[1].id;
    sheet.select(a, false);
    sheet.select(b, true);
    sheet.group_selection()?;
    assert!(sheet.document.is_selected(sheet.document.wires[0].id));
    assert!(!sheet.document.is_selected(external));
    Ok((sheet, b, external))
}

#[test]
fn whole_group_keeps_internal_wire_and_port_identity_through_undo_and_reopen() -> Result<(), String>
{
    let (mut sheet, _, _) = grouped()?;
    let old = sheet.document.clone();
    assert!(old.move_touches_group());
    let mut expected = old.group_views();
    assert_eq!(expected[0].ports.len(), 1);
    expected[0].ports[0].at = p(5, 3);
    sheet.move_connected(1, 3, &BTreeMap::new())?;
    let internal = &sheet.document.wires[0];
    assert_eq!(internal.id, old.wires[0].id);
    assert_eq!((internal.from, internal.to), (p(1, 3), p(5, 3)));
    assert_eq!(sheet.document.group_views(), expected);
    let json = serde_json::to_vec(&sheet.document).map_err(|why| why.to_string())?;
    let restored: Document = serde_json::from_slice(&json).map_err(|why| why.to_string())?;
    assert!(restored.valid_groups());
    assert_eq!(restored.group_views(), expected);
    assert_eq!(netlist::nets(&restored)[0].parts.len(), 3);
    sheet.undo();
    assert!(sheet.document.same_contents(&old));
    sheet.redo();
    assert_eq!(sheet.document.group_views(), expected);
    Ok(())
}

#[test]
fn dragging_exterior_wire_joins_both_fixed_ends_without_moving_group_ports() -> Result<(), String> {
    let (mut sheet, _, external) = grouped()?;
    sheet.select(external, false);
    assert!(sheet.document.move_touches_group());
    let old = sheet.document.clone();
    sheet.move_connected(0, 3, &BTreeMap::new())?;
    assert_eq!(sheet.document.group_views(), old.group_views());
    assert_eq!(sheet.document.parts, old.parts);
    assert_eq!(sheet.document.wires[0], old.wires[0]);
    let moved = &sheet.document.wires[1];
    assert_eq!(
        (moved.id, moved.from, moved.to),
        (external, p(4, 3), p(14, 3))
    );
    assert_eq!(sheet.document.wires.len(), 4);
    let nets = netlist::nets(&sheet.document);
    assert_eq!(nets.len(), 1);
    assert_eq!(nets[0].parts.len(), 3);
    // The span is now separated from the group by a lead. Further nudges
    // stretch that lead without detaching it or accumulating new bends.
    assert!(sheet.document.move_touches_group());
    sheet.move_connected(0, -1, &BTreeMap::new())?;
    assert_eq!(sheet.document.group_views(), old.group_views());
    assert_eq!(sheet.document.wires[1].from, p(4, 2));
    assert_eq!(sheet.document.wires.len(), 4);
    assert_eq!(netlist::nets(&sheet.document)[0].parts.len(), 3);
    sheet.undo();
    sheet.undo();
    assert!(sheet.document.same_contents(&old));
    Ok(())
}

#[test]
fn moving_a_port_owner_requires_focusing_its_group() -> Result<(), String> {
    let (mut sheet, owner, _) = grouped()?;
    let group = sheet.document.group_views().remove(0);
    sheet.select(owner, false);
    let old = sheet.document.clone();
    assert!(sheet.move_connected(1, 3, &BTreeMap::new()).is_err());
    assert_eq!(sheet.document, old);
    sheet.focus_group(Some(group.id))?;
    sheet.select(owner, false);
    sheet.move_connected(1, 3, &BTreeMap::new())?;
    let moved = &sheet.document.group_views()[0];
    assert_eq!(moved.ports.len(), 1);
    assert_eq!(moved.ports[0].key, group.ports[0].key);
    assert_eq!(moved.ports[0].at, p(5, 3));
    assert!(sheet.document.valid_groups());
    assert_eq!(netlist::nets(&sheet.document)[0].parts.len(), 3);
    Ok(())
}

#[test]
fn a_child_group_moves_rigidly_inside_its_parent_without_changing_parent_ports()
-> Result<(), String> {
    let (mut sheet, _, external) = grouped()?;
    let child = sheet.document.groups()[0].clone();
    sheet.create_group("Enclosure", None)?;
    let parent = sheet.document.groups()[1].id;
    sheet.reparent_group(child.id, Some(parent))?;
    sheet.assign_group(&[external], Some(parent))?;
    let original = sheet.document.group_views();
    assert_eq!(original[1].ports[0].owner, external);
    sheet.focus_group(Some(parent))?;
    for &id in &child.members {
        sheet.select(id, true);
    }
    sheet.move_connected(1, 3, &BTreeMap::new())?;
    let moved = sheet.document.group_views();
    assert_eq!(moved[1].ports, original[1].ports);
    assert_eq!(moved[0].ports[0].at, p(5, 3));
    assert_eq!(moved[0].members, original[0].members);
    assert!(sheet.document.valid_groups());
    assert_eq!(netlist::nets(&sheet.document)[0].parts.len(), 3);
    Ok(())
}
