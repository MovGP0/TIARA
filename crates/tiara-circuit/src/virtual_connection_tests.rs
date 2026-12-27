use super::*;
use crate::{netlist, schematic_document::Pin, spice_netlist};

#[test]
fn virtual_many_labels_per_pin_resolve_and_report_errors_independently() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let target = device(&mut sheet, 20);
    let source = pin(device(&mut sheet, 30), 1);
    let lead = wire(&mut sheet, 10)?;
    let named = sheet.add_virtual_label(source, "LINK", Point::new(-1, 1))?;
    let number = sheet.add_virtual_label(source, "Q1.4", Point::new(-1, 2))?;
    let name = sheet.add_virtual_label(source, "Q1:4", Point::new(-1, 3))?;
    let peer = sheet.add_virtual_label(lead, "LINK", Point::new(1, -1))?;
    let bad = sheet.add_virtual_label(source, "Q7:UNKNOWN", Point::new(-1, 4))?;
    assert_eq!(
        sheet.document().virtual_label_ids().collect::<Vec<_>>(),
        [named, number, name, peer, bad]
    );
    assert!(sheet.document().is_selected(bad));
    let (labels, links) = sheet.document().virtual_connections();
    assert_eq!(links.len(), 3);
    assert_eq!(
        labels
            .iter()
            .filter(|l| l.error.is_some())
            .map(|l| l.id)
            .collect::<Vec<_>>(),
        [bad]
    );
    assert!(sheet.set_virtual_label(source, "").is_err());
    assert!(
        sheet
            .add_virtual_label(source, "Q1.4", Point::default())
            .is_err()
    );
    assert!(
        sheet
            .edit_virtual_label(name, "LINK", Point::default())
            .is_err()
    );
    sheet.remove_virtual_label(bad)?;
    assert!(sheet.document().virtual_connection_errors().is_empty());
    let net = netlist::net_at(sheet.document(), Point::new(0, 10)).ok_or("missing shared net")?;
    assert!(net.pins.contains(&(target, "CH1+".to_string())));
    assert!(net.pins.contains(&(target, "4".to_string())));
    assert!(net.pins.contains(&(source.id, "4".to_string())));
    sheet.edit_virtual_label(name, "Q1:B", Point::new(2, 2))?;
    let net = netlist::net_at(sheet.document(), Point::new(0, 10)).ok_or("missing edited net")?;
    assert!(net.pins.contains(&(target, "B".to_string())));
    assert!(!net.pins.contains(&(target, "4".to_string())));
    sheet.undo();
    assert_eq!(sheet.document().virtual_connections().0[2].id, name);
    assert_eq!(sheet.document().virtual_connections().0[2].label, "Q1:4");
    Ok(())
}

#[test]
fn virtual_labels_move_and_delete_independently_or_with_their_owner() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let source = pin(device(&mut sheet, 20), 1);
    let first = sheet.add_virtual_label(source, "ONE", Point::new(1, 2))?;
    let second = sheet.add_virtual_label(source, "TWO", Point::new(1, 3))?;
    sheet.move_selection(3, -1);
    let labels = sheet.document().virtual_connections().0;
    assert_eq!(labels[0].at, Point::new(21, 2));
    assert_eq!(labels[1].at, Point::new(24, 2));
    assert_eq!(labels[1].offset, Point::new(4, 2));
    assert_eq!(source.point(sheet.document()), Some(Point::new(20, 0)));
    sheet.select(source.id, true);
    sheet.move_selection(0, 5);
    let labels = sheet.document().virtual_connections().0;
    assert_eq!(labels[0].at, Point::new(21, 7));
    assert_eq!(labels[1].at, Point::new(24, 7));
    sheet.select(first, false);
    sheet.delete_selection();
    assert_eq!(
        sheet.document().virtual_label_ids().collect::<Vec<_>>(),
        [second]
    );
    sheet.undo();
    assert!(sheet.document().is_selected(first));
    sheet.select(source.id, false);
    sheet.delete_selection();
    assert!(!sheet.document().has_virtual_labels());
    sheet.undo();
    assert!(sheet.document().valid_virtual_labels());
    assert_eq!(
        sheet.document().virtual_label_id(first.number()),
        Some(first)
    );
    sheet.set_selection_locked(true);
    sheet.select(first, false);
    sheet.delete_selection();
    assert_eq!(sheet.document().virtual_label_ids().count(), 2);
    assert!(
        sheet
            .edit_virtual_label(second, "THREE", Point::default())
            .is_err()
    );
    Ok(())
}

#[test]
fn virtual_standalone_label_pastes_only_on_one_unambiguous_destination() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let a = wire(&mut sheet, 1)?;
    let b = wire(&mut sheet, 4)?;
    let target = device(&mut sheet, 20);
    let label = sheet.add_virtual_label(a, "BUSY", Point::new(1, -1))?;
    sheet.capture_selection().map_err(|why| why.to_string())?;
    assert_eq!(sheet.clipboard().anchor(), Point::new(0, 1));
    assert_eq!(sheet.clipboard().virtual_labels()[0].id, label);
    assert!(crate::schematic_file::encode_clipboard(sheet.clipboard()).is_err());
    let original = sheet.document().clone();
    assert!(sheet.paste_selection_checked(Point::new(0, 7)).is_err());
    assert!(sheet.document().same_contents(&original));
    sheet.paste_selection_checked(Point::new(3, 3))?;
    let entries = sheet.document().virtual_connections().0;
    assert_eq!(entries.len(), 2);
    assert_ne!(entries[1].id, label);
    assert_eq!(entries[1].end, b);
    assert_eq!(entries[1].at, Point::new(4, 3));
    assert_eq!(sheet.document().wires().len(), 2);
    assert_eq!(netlist::nets(sheet.document()).len(), 1);
    sheet.undo();
    assert!(sheet.document().same_contents(&original));
    sheet.paste_selection_checked(Point::new(20, 0))?;
    assert_eq!(
        sheet.document().virtual_connections().0[1].end,
        pin(target, 2)
    );
    sheet.undo();
    sheet
        .draw_wire(Point::new(3, 3), Point::new(3, 7), WireKind::Wire)
        .ok_or("missing wire")?;
    assert!(sheet.paste_selection_checked(Point::new(3, 3)).is_err());
    assert_eq!(sheet.document().virtual_label_ids().count(), 1);
    Ok(())
}

#[test]
fn virtual_selecting_a_name_label_centers_its_star_and_copies_siblings() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let a = wire(&mut sheet, 1)?;
    let b = wire(&mut sheet, 2)?;
    let c = wire(&mut sheet, 3)?;
    for end in [a, b, c] {
        sheet.add_virtual_label(end, "SYNC", Point::new(1, -1))?;
    }
    let (_, links) = sheet.document().virtual_connections();
    assert_eq!(links.len(), 2);
    assert!(links.iter().all(|l| l.from == c));
    let first = sheet.add_virtual_label(c, "OTHER", Point::new(2, 1))?;
    sheet.select(c.id, false);
    sheet.copy_selection();
    sheet.paste_selection_checked(Point::new(0, 7))?;
    let labels = sheet.document().virtual_connections().0;
    assert_eq!(labels.len(), 6);
    assert_eq!(labels[5].offset, Point::new(2, 1));
    assert_eq!(labels[5].at, Point::new(2, 11));
    assert_ne!(labels[5].id, first);
    assert_eq!(labels[4].end, labels[5].end);
    assert!(sheet.document().valid_virtual_labels());
    Ok(())
}

fn pin(id: Id, ordinal: usize) -> ConnectionEnd {
    ConnectionEnd {
        id,
        pin: Some(ordinal),
    }
}

fn wire(sheet: &mut Sheet, y: i32) -> Result<ConnectionEnd, String> {
    let id = sheet
        .draw_wire(Point::new(0, y), Point::new(10, y), WireKind::Wire)
        .ok_or("missing test wire")?;
    Ok(ConnectionEnd { id, pin: None })
}

fn device(sheet: &mut Sheet, x: i32) -> Id {
    let pins = ["4", "A", "B", "CH1+"]
        .into_iter()
        .zip(0..)
        .map(|(name, y)| Pin::new(name, Point::new(0, y)))
        .collect();
    sheet.place_pinned("Q", Point::new(x, 0), pins)
}

#[test]
fn virtual_numeric_pin_names_are_distinct_from_pin_numbers() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let target = device(&mut sheet, 20);
    assert!(sheet.rename(target, "=UNIT+A-S-Q1"));
    let number = wire(&mut sheet, 6)?;
    let name = wire(&mut sheet, 9)?;
    sheet.set_virtual_label(number, "=UNIT+A-S-Q1.4")?;
    sheet.set_virtual_label(name, "=UNIT+A-S-Q1:4")?;
    let nets = netlist::nets(sheet.document());
    assert_eq!(nets.len(), 2);
    assert_eq!(nets[0].pins, [(target, "CH1+".to_string())]);
    assert_eq!(nets[1].pins, [(target, "4".to_string())]);
    assert_eq!(netlist::connected_wires(sheet.document()).len(), 2);
    let at = Point::new(20, 3);
    assert_eq!(
        spice_netlist::probe_node(sheet.document(), at, None),
        spice_netlist::probe_node(sheet.document(), Point::default(), Some(number.id))
    );
    sheet.set_virtual_label(name, "=UNIT+A-S-Q1:CH1+")?;
    assert_eq!(netlist::nets(sheet.document()).len(), 1);
    Ok(())
}

#[test]
fn virtual_pin_paths_follow_moves_rotations_references_and_reconnection() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let left = device(&mut sheet, 20);
    let right = device(&mut sheet, 30);
    sheet.set_virtual_label(pin(right, 1), "Q1:CH1+")?;
    sheet.select(left, false);
    sheet.rotate_selection(true);
    sheet.move_selection(3, -7);
    assert!(sheet.set_properties(left, "=Rack+A1-Q9".into(), String::new()));
    let (labels, links) = sheet.document().virtual_connections();
    assert_eq!(labels[0].label, "=Rack+A1-Q9:CH1+");
    assert_eq!(
        links,
        [VirtualLink {
            from: pin(right, 1),
            to: pin(left, 4)
        }]
    );
    let nets = netlist::nets(sheet.document());
    assert_eq!(nets.len(), 1);
    assert!(nets[0].holds(Point::new(20, -7)));
    assert!(nets[0].holds(Point::new(30, 0)));
    sheet.delete_selection();
    assert!(netlist::nets(sheet.document()).is_empty());
    assert!(sheet.document().virtual_connections().0[0].error.is_some());
    sheet.undo();
    assert_eq!(netlist::nets(sheet.document()), nets);
    sheet.set_virtual_label(pin(right, 1), " ")?;
    assert!(!sheet.document().has_virtual_labels());
    sheet.undo();
    assert_eq!(netlist::nets(sheet.document()), nets);
    Ok(())
}

#[test]
fn virtual_shared_nets_and_wire_paths_are_electrical_not_geometric() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let source = wire(&mut sheet, 1)?;
    let crossing = wire(&mut sheet, 5)?;
    let target = wire(&mut sheet, 9)?;
    let extra = wire(&mut sheet, 12)?;
    let component = device(&mut sheet, 20);
    for end in [source, target, pin(component, 1)] {
        sheet.set_virtual_label(end, "CLK")?;
    }
    sheet.set_virtual_label(extra, &format!("W{}", source.id.number()))?;
    sheet.select(target.id, false);
    let (_, links) = sheet.document().virtual_connections();
    assert_eq!(links.iter().filter(|l| l.from == target).count(), 2);
    let nets = netlist::nets(sheet.document());
    assert_eq!(nets.len(), 2);
    assert!(!nets[0].holds(Point::new(0, 5)));
    assert!(nets[0].holds(Point::new(10, 12)));
    assert!(nets[1].holds(Point::new(0, 5)));
    sheet.set_virtual_label(crossing, "@W1")?;
    assert_eq!(netlist::nets(sheet.document()).len(), 2);
    sheet.set_virtual_label(pin(component, 2), "W1")?;
    assert!(netlist::nets(sheet.document())[0].holds(Point::new(20, 1)));
    assert_eq!(sheet.document().wires().len(), 4);
    Ok(())
}

#[test]
fn virtual_invalid_or_ambiguous_labels_never_short_a_circuit() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let a = wire(&mut sheet, 0)?;
    let b = device(&mut sheet, 23);
    let c = device(&mut sheet, 37);
    sheet.rename(c, "Q1");
    assert!(sheet.set_virtual_label(a, "Q1:").is_err());
    assert!(sheet.set_virtual_label(a, &"X".repeat(257)).is_err());
    assert!(sheet.set_virtual_label(pin(b, 0), "TEST").is_err());
    assert!(sheet.set_virtual_label(pin(b, 5), "TEST").is_err());
    let bus = sheet
        .draw_wire(Point::new(0, 10), Point::new(5, 10), WireKind::Bus)
        .ok_or("bus")?;
    assert!(
        sheet
            .set_virtual_label(ConnectionEnd { id: bus, pin: None }, "DATA")
            .is_err()
    );
    for bad in ["Q1:4", "W1", "W99", "Q3.1"] {
        sheet.set_virtual_label(a, bad)?;
        let (labels, links) = sheet.document().virtual_connections();
        assert_eq!(labels.len(), 1);
        assert!(links.is_empty());
        let error = labels[0].error.as_ref().ok_or("no diagnostic")?;
        assert!(
            spice_netlist::of(sheet.document(), "invalid")
                .wanting
                .contains(error)
        );
    }
    Ok(())
}

#[test]
fn virtual_copy_remaps_internal_wire_and_pin_destinations() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let lead = wire(&mut sheet, 1)?;
    let a = device(&mut sheet, 23);
    let b = device(&mut sheet, 37);
    sheet.set_virtual_label(lead, "Q1:4")?;
    sheet.set_virtual_label(pin(b, 1), &format!("W{}", lead.id.number()))?;
    sheet.select_all();
    sheet.copy_selection();
    sheet.paste_selection_checked(Point::new(0, 12))?;
    let nets = netlist::nets(sheet.document());
    assert_eq!(nets.len(), 2);
    assert_eq!(nets[0].parts, [a, b]);
    assert!(nets[1].parts.iter().all(|id| *id != a && *id != b));
    assert_eq!(nets[1].parts.len(), 2);
    assert!(sheet.document().virtual_connection_errors().is_empty());
    Ok(())
}

#[test]
fn virtual_meter_references_use_the_instrument_prefix_after_paste_and_renumber()
-> Result<(), String> {
    let mut sheet = Sheet::default();
    let meter = sheet.place_pinned(
        "Multimeter",
        Point::new(30, 0),
        vec![
            Pin::new("+", Point::new(-6, -1)),
            Pin::new("-", Point::new(-6, 1)),
        ],
    );
    sheet.rename(meter, "DMM7");
    let lead = wire(&mut sheet, 4)?;
    sheet.set_virtual_label(lead, "DMM7:+")?;
    sheet.select_all();
    sheet.copy_selection();
    sheet.paste_selection_checked(Point::new(0, 12))?;
    let copied = sheet.document().virtual_connections().0;
    assert!(copied[1].label.starts_with("DMM"));
    assert_ne!(copied[1].label, copied[0].label);
    sheet.renumber()?;
    let labels = sheet.document().virtual_connections().0;
    assert_eq!(labels[0].label, "DMM1:+");
    assert_eq!(labels[1].label, "DMM2:+");
    assert!(sheet.document().virtual_connection_errors().is_empty());
    Ok(())
}

#[test]
fn renumber_rebinds_number_and_name_in_each_instance_even_when_labels_swap() -> Result<(), String> {
    let mut body = Sheet::default();
    let first = device(&mut body, 20);
    let second = device(&mut body, 30);
    assert!(body.rename(first, "Q2"));
    assert!(body.rename(second, "Q1"));
    let number = wire(&mut body, 6)?;
    let named = wire(&mut body, 8)?;
    body.add_virtual_label(number, "Q2.4", Point::default())?;
    body.add_virtual_label(named, "Q1:4", Point::default())?;
    body.add_virtual_label(pin(first, 2), "@Q1.4", Point::default())?;
    body.add_virtual_label(pin(second, 2), "@Q1.4", Point::default())?;
    let original = body.project_document();
    let mut sheet = Sheet::default();
    for x in [0, 20] {
        let id = sheet.place("U", Point::new(x, 0));
        assert!(sheet.set_macro_body(id, original.clone()));
    }
    sheet.mark_saved();
    sheet.renumber()?;
    for (instance, expected) in sheet
        .document()
        .parts()
        .iter()
        .zip([["Q1.4", "Q2:4"], ["Q3.4", "Q4:4"]])
    {
        let scope = sheet
            .document()
            .macro_body(instance.id)
            .ok_or("missing child")?;
        assert_eq!(netlist::nets(scope), netlist::nets(&original));
        let labels = scope.virtual_connections().0;
        assert_eq!(labels[0].label, expected[0]);
        assert_eq!(labels[1].label, expected[1]);
        assert_eq!(labels[2].label, "@Q1.4");
        assert_eq!(labels[3].label, "@Q1.4");
        assert!(scope.virtual_connection_errors().is_empty());
    }
    sheet.renumber()?;
    sheet.undo();
    assert!(!sheet.is_modified(), "a second renumber must be a no-op");
    Ok(())
}

#[test]
fn renumber_never_attaches_a_dangling_address_to_a_new_owner() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let device = device(&mut sheet, 20);
    assert!(sheet.rename(device, "Q9"));
    let lead = wire(&mut sheet, 6)?;
    sheet.add_virtual_label(lead, "Q1.4", Point::default())?;
    sheet.mark_saved();
    let why = sheet.renumber().err().ok_or("dangling link accepted")?;
    assert!(why.contains("Q1.4"));
    assert!(!sheet.is_modified());
    assert_eq!(sheet.part_called("Q9"), Some(device));
    Ok(())
}
