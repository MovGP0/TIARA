use super::{loose_pins, net_at, nets, unjoined, wire_nets};
use crate::schematic_document::{Pin, Point, Rotation, Sheet, WireKind};

mod fixture {
    use crate as tiara_circuit;
    include!(concat!(env!("TIARA_TEST_FIXTURES"), "/digital/symbols.rs"));
}

fn jumper(sheet: &mut Sheet, at: Point, label: &str) -> crate::schematic_document::Id {
    let identity = crate::component_registry::Identity {
        id: "id_component_jumper".into(),
        name: "Jumper".into(),
        code: 3,
        handler: "TJumper".into(),
        library: "AnaComps.dll".into(),
        symbol: crate::device_catalogue::Symbol::Default("3".into()),
        designator: "J".into(),
    };
    let id = sheet.place_registry(identity, at, vec![Pin::new("1", Point::default())]);
    assert!(sheet.rename(id, label));
    id
}

#[test]
fn power_marker_taps_one_wire_without_shorting_a_crossing() {
    let mut sheet = Sheet::default();
    let at = Point::new(4, 0);
    sheet.draw_wire(Point::default(), Point::new(8, 0), WireKind::Wire);
    let id = sheet.place_pinned_with_value(
        "PowerRail",
        at,
        vec![Pin::new("1", Point::default())],
        "VDD",
    );
    assert_eq!(net_at(sheet.document(), at).unwrap().parts, [id]);
    sheet.draw_wire(Point::new(4, -2), Point::new(4, 2), WireKind::Wire);
    assert_eq!(nets(sheet.document()).len(), 2);
    assert!(net_at(sheet.document(), at).is_none());
}

#[test]
fn power_markers_join_exact_names_and_follow_relabel_hide_and_undo() {
    use crate::schematic_document::virtual_connections::ConnectionEnd;
    use crate::spice_netlist::node_at;
    let mut sheet = Sheet::default();
    let at = |x| Point::new(x, 0);
    for (x, kind, value) in [
        (0, "PowerRail", "VCC"),
        (1, "PowerPositive", "VCC"),
        (2, "PowerRail", "vcc"),
        (3, "GND", "AGND"),
        (4, "SignalGround", "AGND"),
        (5, "GND", "DGND"),
        (6, "GND", ""),
        (7, "ChassisGround", "GND"),
        (8, "PowerRail", "VCC"),
    ] {
        let pin = if kind == "GND" { "0" } else { "1" };
        sheet.place_pinned_with_value(kind, at(x), vec![Pin::new(pin, Point::default())], value);
        let wire = if x == 8 {
            WireKind::Bus
        } else {
            WireKind::Wire
        };
        sheet.draw_wire(at(x), Point::new(x, 3), wire);
    }
    let wire = sheet
        .draw_wire(at(9), Point::new(9, 3), WireKind::Wire)
        .unwrap();
    sheet
        .set_virtual_label(
            ConnectionEnd {
                id: wire,
                pin: None,
            },
            "VCC",
        )
        .unwrap();
    let doc = sheet.document();
    let original = nets(doc);
    assert_eq!(original.len(), 6);
    assert_eq!(super::connected_wires(doc), original);
    assert!(original[0].holds(at(1)) && original[0].holds(at(9)));
    assert!(!original[0].holds(at(2)) && !original[0].holds(at(8)));
    assert!(net_at(doc, at(3)).unwrap().holds(at(4)));
    assert_ne!(node_at(doc, at(3)), node_at(doc, at(5)));
    for x in [3, 5] {
        assert_ne!(node_at(doc, at(x)).as_deref(), Some("0"));
    }
    for x in [6, 7] {
        assert_eq!(node_at(doc, at(x)).as_deref(), Some("0"));
    }
    assert!(
        crate::spice_netlist::of(doc, "Bus")
            .wanting
            .iter()
            .any(|e| e.contains("scalar wire"))
    );
    let id = doc.parts()[1].id;
    sheet.set_value(id, "VDD");
    assert!(!net_at(sheet.document(), at(0)).unwrap().holds(at(1)));
    sheet.undo();
    sheet.select(id, false);
    sheet.hide_or_reconnect_selection();
    assert!(!net_at(sheet.document(), at(0)).unwrap().holds(at(1)));
    sheet.undo();
    assert_eq!(nets(sheet.document()), original);
}

#[test]
fn power_markers_can_meet_pins_directly_but_cannot_impersonate_native_devices() {
    let mut sheet = Sheet::default();
    let origin = Point::default();
    let other = Point::new(40, 50);
    let pin = || vec![Pin::new("1", Point::default())];
    let rail = sheet.place_pinned_with_value("PowerRail", origin, pin(), "GND");
    let remote = sheet.place_pinned_with_value("ProtectiveEarth", other, pin(), "GND");
    let doc = sheet.document();
    let net = net_at(doc, origin).unwrap();
    assert!(net.terminal_only());
    assert_eq!(net.parts, [rail, remote]);
    assert!(super::connected_wires(doc).is_empty());
    let mut value = serde_json::to_value(doc).unwrap();
    value["native_classes"] = serde_json::json!([[rail.number(), 0x20a]]);
    let fake = serde_json::from_value(value).unwrap();
    assert!(!crate::library_symbol::valid(&fake));
    assert!(!crate::spice_netlist::is_reference(&fake, &fake.parts()[0]));
    assert!(nets(&fake).is_empty());
    sheet.set_value(rail, " VCC ");
    assert!(!crate::library_symbol::valid(sheet.document()));
    assert!(
        crate::spice_netlist::of(sheet.document(), "Invalid")
            .wanting
            .iter()
            .any(|e| e.contains("valid net name"))
    );
}

#[test]
fn jumper_spice_divider_has_one_midpoint_and_no_extra_cards() {
    let mut sheet = Sheet::default();
    for y in [0, 4, 8, 12] {
        sheet.draw_wire(Point::new(0, y), Point::new(4, y), WireKind::Wire);
    }
    for y in [0, 8] {
        let r = sheet.place_pinned(
            "R",
            Point::new(0, y),
            vec![
                Pin::new("1", Point::default()),
                Pin::new("2", Point::new(0, 4)),
            ],
        );
        sheet.set_value(r, "1k");
    }
    sheet.place_pinned(
        "GND",
        Point::new(0, 12),
        vec![Pin::new("1", Point::default())],
    );
    for y in [4, 8] {
        jumper(&mut sheet, Point::new(4, y), "GND");
    }
    let deck = crate::spice_netlist::of(sheet.document(), "Remote divider");
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    assert_eq!(deck.lines, ["R1 1 2 1k", "R2 2 0 1k"]);
    jumper(&mut sheet, Point::new(10, 4), "GND");
    let invalid = crate::spice_netlist::of(sheet.document(), "Open jumper");
    assert_eq!(invalid.wanting, ["Jumper GND is not connected"]);
}

#[test]
fn scalar_jumpers_merge_transitively_and_follow_rename_hide_and_undo() {
    let mut sheet = Sheet::default();
    let at = |y| Point::new(0, y);
    for y in 0..10 {
        sheet.draw_wire(
            at(y),
            Point::new(4, y),
            if y == 5 {
                WireKind::Bus
            } else {
                WireKind::Wire
            },
        );
    }
    jumper(&mut sheet, at(0), "A");
    jumper(&mut sheet, at(1), "B");
    let alias = jumper(&mut sheet, at(2), "B");
    jumper(&mut sheet, Point::new(4, 2), "A");
    for (row, label) in [
        (3, "~A~"),
        (4, "a"),
        (5, "A"),
        (6, ""),
        (7, ""),
        (8, "A "),
        (10, "A"),
    ] {
        jumper(&mut sheet, at(row), label);
    }
    // A user label on a different single-pin device is not a jumper.
    let output = sheet.place_pinned("Output", at(9), vec![Pin::new("1", Point::default())]);
    sheet.rename(output, "A");
    let joined = nets(sheet.document());
    assert_eq!(joined.len(), 8);
    assert_eq!(joined[0].places.len(), 6);
    assert!(joined[0].holds(at(0)) && joined[0].holds(at(1)) && joined[0].holds(at(2)));
    assert_eq!(joined[0].pins.len(), 4);
    assert_eq!(joined[1].number, 2);
    assert!(joined[1].holds(at(3)));
    assert!(joined[3].is_a_bus);
    assert_eq!(unjoined(sheet.document()).len(), 1);
    assert_eq!(wire_nets(sheet.document().wires()).len(), 10);
    sheet.rename(alias, "C");
    assert_eq!(nets(sheet.document()).len(), 9);
    sheet.undo();
    assert_eq!(nets(sheet.document()), joined);
    sheet.select(alias, false);
    sheet.hide_or_reconnect_selection();
    assert_eq!(nets(sheet.document()).len(), 9);
    sheet.undo();
    assert_eq!(nets(sheet.document()), joined);
    let mut other = Sheet::default();
    other.draw_wire(at(1), Point::new(4, 1), WireKind::Wire);
    jumper(&mut other, at(1), "A");
    assert_eq!(nets(other.document())[0].places.len(), 2);
}

#[test]
fn native_jumpers_connect_gate_contacts_without_admitting_unverified_pins() {
    let mut symbols = fixture::symbols();
    let file = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/feedback.tsc");
    let doc = crate::schematic_file::read_with_symbols(&file, &mut symbols).unwrap();
    let jumpers = doc.parts().iter().filter(|p| doc.is_jumper(p)).count();
    assert_eq!(jumpers, 18);
    let mut sheet = Sheet::holding(doc);
    let contact = Point::new(23, 44);
    let remote = Point::new(30, 43);
    let extra = sheet.place_pinned("Output", contact, vec![Pin::new("1", Point::default())]);
    let found = nets(sheet.document());
    let inverted = found.iter().find(|net| net.holds(contact)).unwrap();
    assert!(inverted.holds(remote));
    assert!(inverted.is_contact(contact));
    assert!(!inverted.holds_pin(contact, extra, "1"));
    assert!(loose_pins(sheet.document()).contains(&(extra, "1".into())));
    let clock = found
        .iter()
        .find(|net| net.holds(Point::new(13, 40)))
        .unwrap();
    assert!(clock.holds(Point::new(30, 18)));
    assert_ne!(inverted.number, clock.number);
    assert!(!clock.holds(contact));
    let kind = crate::schematic_document::NoteKind::Output;
    sheet
        .place_analysis_marker(kind, contact, Point::new(13, 40))
        .unwrap();
    let markers = crate::spice_netlist::analysis_marker_nodes(sheet.document(), kind).unwrap();
    let marker = markers.last().unwrap();
    assert_eq!(
        marker.signal,
        crate::spice_netlist::node_at(sheet.document(), remote).unwrap()
    );
    assert_ne!(marker.signal, marker.reference);
    // Each of eight pairs bridges two physical nets. Two labels are unique.
    let mut unlinked = Sheet::holding(sheet.document().clone());
    for part in sheet
        .document()
        .parts()
        .iter()
        .filter(|part| sheet.document().is_jumper(part))
    {
        unlinked.rename(part.id, format!("J{}", part.id.number()));
    }
    assert_eq!(found.len() + 8, nets(unlinked.document()).len());
}

#[test]
fn wire_connectivity_keeps_names_places_and_buses_without_attaching_component_pins() {
    let mut sheet = Sheet::default();
    let part = sheet.place_pinned(
        "R",
        Point::new(7, 5),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(3, 0)),
        ],
    );
    sheet.draw_wire(Point::new(7, 5), Point::new(10, 5), WireKind::Bus);
    sheet.draw_wire(Point::new(-4, 0), Point::new(-1, 0), WireKind::Wire);
    let wire_only = wire_nets(sheet.document().wires());
    let attached = nets(sheet.document());
    assert_eq!(wire_only.len(), 2);
    assert_eq!(wire_only[0].name(), "N1");
    assert_eq!(wire_only[0].places, [Point::new(7, 5), Point::new(10, 5)]);
    assert!(wire_only[0].is_a_bus);
    assert_eq!(wire_only[1].name(), "N2");
    assert_eq!(wire_only[1].places, [Point::new(-4, 0), Point::new(-1, 0)]);
    assert!(!wire_only[1].is_a_bus);
    assert_eq!(attached[0].pins, [(part, "1".into()), (part, "2".into())]);
    for (plain, mut full) in wire_only.into_iter().zip(attached) {
        assert!(plain.parts.is_empty());
        assert!(plain.pins.is_empty());
        full.parts.clear();
        full.pins.clear();
        assert_eq!(plain, full);
    }
}

#[test]
fn a_sheet_with_nothing_on_it_has_no_nets() {
    assert!(nets(Sheet::default().document()).is_empty());
}

#[test]
fn one_wire_is_one_net_of_two_places() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);

    let found = nets(sheet.document());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name(), "N1");
    assert_eq!(found[0].places.len(), 2);
    assert!(found[0].holds(Point::new(0, 0)));
    assert!(found[0].holds(Point::new(4, 0)));
    assert!(!found[0].holds(Point::new(2, 0)));
}

#[test]
fn two_wires_that_touch_are_one_net() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(4, 0), Point::new(4, 4), WireKind::Wire);

    let found = nets(sheet.document());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].places.len(), 3);
}

#[test]
fn two_wires_that_do_not_touch_are_two_nets() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 8), Point::new(4, 8), WireKind::Wire);

    let found = nets(sheet.document());
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].name(), "N1");
    assert_eq!(found[1].name(), "N2");
}

#[test]
fn a_chain_of_wires_is_one_net_however_it_was_drawn() {
    let mut sheet = Sheet::default();
    // Drawn out of order: the middle one joins the other two last.
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(8, 0), Point::new(12, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(4, 0), Point::new(8, 0), WireKind::Wire);

    let found = nets(sheet.document());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].places.len(), 4);
}

#[test]
fn a_part_joins_the_net_its_place_sits_on() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    let resistor = sheet.place("R", Point::new(4, 0));
    let alone = sheet.place("C", Point::new(20, 20));

    let found = nets(sheet.document());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].parts, [resistor]);
    assert_eq!(unjoined(sheet.document()), [alone]);
}

#[test]
fn a_part_taken_out_of_the_circuit_joins_nothing() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    let resistor = sheet.place("R", Point::new(4, 0));
    sheet.select(resistor, false);
    sheet.hide_or_reconnect_selection();

    let found = nets(sheet.document());
    assert!(found[0].parts.is_empty());
    // And it is not complained about either: it was taken out on
    // purpose.
    assert!(unjoined(sheet.document()).is_empty());
}

#[test]
fn a_bus_continues_across_a_scalar_tap_without_collecting_its_pin() {
    let tap = Point::new(4, 0);
    for order in [
        [WireKind::Bus, WireKind::Wire],
        [WireKind::Wire, WireKind::Bus],
    ] {
        let mut sheet = Sheet::default();
        for kind in order {
            let end = if kind == WireKind::Bus {
                Point::default()
            } else {
                Point::new(4, 4)
            };
            sheet.draw_wire(tap, end, kind);
        }
        sheet.draw_wire(tap, Point::new(8, 0), WireKind::Bus);
        let output = sheet.place_pinned("Output", tap, vec![Pin::new("1", Point::default())]);
        let found = nets(sheet.document());
        assert_eq!(found.len(), 2);
        let bus = found.iter().find(|net| net.is_a_bus).unwrap();
        assert!(bus.holds(Point::default()) && bus.holds(Point::new(8, 0)));
        assert!(bus.pins.is_empty() && bus.holds(tap));
        let scalar = net_at(sheet.document(), tap).unwrap();
        assert!(!scalar.is_a_bus && scalar.holds(Point::new(4, 4)));
        assert_eq!(scalar.pins, [(output, "1".into())]);
    }
}

#[test]
fn the_net_at_a_place_is_the_one_holding_it() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 8), Point::new(4, 8), WireKind::Wire);

    assert_eq!(
        net_at(sheet.document(), Point::new(4, 0)).unwrap().name(),
        "N1"
    );
    assert_eq!(
        net_at(sheet.document(), Point::new(0, 8)).unwrap().name(),
        "N2"
    );
    assert_eq!(net_at(sheet.document(), Point::new(9, 9)), None);
}

#[test]
fn a_part_that_carries_pins_joins_a_net_at_each_of_them() {
    let mut sheet = Sheet::default();
    // Two wires that do not touch each other, and a resistor across
    // them. Without pins this is one part on one net; with pins it is
    // what a divider actually looks like.
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(9, 0), Point::new(14, 0), WireKind::Wire);
    let resistor = sheet.place_with_pins(
        "R",
        Point::new(4, 0),
        Rotation::None,
        false,
        "R1",
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(5, 0)),
        ],
    );

    let found = nets(sheet.document());
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].parts, [resistor]);
    assert_eq!(found[1].parts, [resistor]);
    assert_eq!(found[0].pins, [(resistor, "1".to_owned())]);
    assert_eq!(found[1].pins, [(resistor, "2".to_owned())]);
    assert!(unjoined(sheet.document()).is_empty());
    assert!(loose_pins(sheet.document()).is_empty());
}

#[test]
fn a_part_without_pins_still_joins_at_its_own_place() {
    // Nothing changes for a part whose symbol is not known.
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    let resistor = sheet.place("R", Point::new(4, 0));

    let found = nets(sheet.document());
    assert_eq!(found[0].parts, [resistor]);
    assert!(found[0].pins.is_empty());
}

#[test]
fn a_pin_that_is_wired_to_nothing_is_reported() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    let chip = sheet.place_with_pins(
        "U",
        Point::new(4, 0),
        Rotation::None,
        false,
        "U1",
        vec![
            Pin::new("IN", Point::new(0, 0)),
            Pin::new("RESET", Point::new(0, 4)),
        ],
    );

    // The part is joined, so the part-level check says nothing ...
    assert!(unjoined(sheet.document()).is_empty());
    // ... but the pin-level one names the pin that is loose.
    assert_eq!(loose_pins(sheet.document()), [(chip, "RESET".to_owned())]);
}

#[test]
fn turning_a_part_turns_where_its_pins_are() {
    let pin = Pin::new("1", Point::new(2, 0));
    let at = Point::new(10, 10);

    assert_eq!(pin.at(at, Rotation::None, false), Point::new(12, 10));
    assert_eq!(pin.at(at, Rotation::Quarter, false), Point::new(10, 12));
    assert_eq!(pin.at(at, Rotation::Half, false), Point::new(8, 10));
    assert_eq!(
        pin.at(at, Rotation::ThreeQuarters, false),
        Point::new(10, 8)
    );
    // Mirroring is across the upright, and it happens before the turn.
    assert_eq!(pin.at(at, Rotation::None, true), Point::new(8, 10));
    assert_eq!(pin.at(at, Rotation::Quarter, true), Point::new(10, 8));
}

#[test]
fn a_turned_part_joins_the_net_its_turned_pin_lands_on() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(4, 6), Point::new(4, 10), WireKind::Wire);
    let resistor = sheet.place_with_pins(
        "R",
        Point::new(4, 4),
        Rotation::Quarter,
        false,
        "R1",
        vec![Pin::new("1", Point::new(2, 0))],
    );

    // Turned a quarter, the pin that was to the right is below.
    let found = nets(sheet.document());
    assert_eq!(found[0].pins, [(resistor, "1".to_owned())]);
}

#[test]
fn a_part_counts_once_on_a_net_however_many_of_its_pins_land_there() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    let shorted = sheet.place_with_pins(
        "R",
        Point::new(0, 0),
        Rotation::None,
        false,
        "R1",
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(4, 0)),
        ],
    );

    let found = nets(sheet.document());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].parts, [shorted]);
    // Both pins are on it, and the net says so even though the part is
    // named once.
    assert_eq!(found[0].pins.len(), 2);
}

#[test]
fn a_sheet_of_parts_and_no_wires_joins_nothing() {
    let mut sheet = Sheet::default();
    let first = sheet.place("R", Point::new(0, 0));
    let second = sheet.place("C", Point::new(4, 0));

    assert!(nets(sheet.document()).is_empty());
    assert_eq!(unjoined(sheet.document()), [first, second]);
}
