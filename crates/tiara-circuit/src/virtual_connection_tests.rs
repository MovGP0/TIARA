use super::*;
use crate::{netlist, schematic_document::Pin, spice_netlist};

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
    sheet.renumber();
    let labels = sheet.document().virtual_connections().0;
    assert_eq!(labels[0].label, "DMM1:+");
    assert_eq!(labels[1].label, "DMM2:+");
    assert!(sheet.document().virtual_connection_errors().is_empty());
    Ok(())
}
