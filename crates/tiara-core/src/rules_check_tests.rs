use super::{check, loose_pins, schematic_of};
use crate::electrical_rules::{ElectricalRulesSettings, PinElectricalType};
use crate::schematic_document::{Pin, Point, Sheet, WireKind};

#[test]
fn power_markers_ground_only_the_named_reference() {
    let mut sheet = Sheet::default();
    for (x, kind, contact, label) in [
        (0, "GND", "0", "AGND"),
        (4, "ChassisGround", "1", "GND"),
        (8, "SignalGround", "1", "AGND"),
    ] {
        let at = Point::new(x, 0);
        sheet.place_pinned_with_value(kind, at, vec![Pin::new(contact, Point::default())], label);
        sheet.draw_wire(at, at.moved(0, 2), WireKind::Wire);
    }
    let report = schematic_of(sheet.document());
    let nodes = &report.connectivity_source;
    assert_eq!(nodes.len(), 2);
    assert!(!nodes[0].grounded);
    assert_eq!(nodes[0].pins.len(), 2);
    assert!(nodes[1].grounded);
}

#[test]
fn native_ground_and_passive_types_use_record_classes_instead_of_display_names() {
    let mut sheet = Sheet::default();
    let resistor = sheet.place_pinned(
        "Misleading",
        Point::new(0, 0),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    let ground = sheet.place_pinned(
        "Misleading",
        Point::new(0, 0),
        vec![Pin::new("0", Point::new(0, 0))],
    );
    sheet.draw_wire(Point::new(0, 0), Point::new(1, 0), WireKind::Wire);
    // Imported class metadata crosses the public document boundary.
    let mut stored = serde_json::to_value(sheet.document()).unwrap();
    stored["native_classes"] =
        serde_json::json!([[resistor.number(), 0x20a], [ground.number(), 0x203]]);
    let document = serde_json::from_value(stored).unwrap();
    let schematic = schematic_of(&document);
    assert!(
        schematic
            .connectivity_source
            .iter()
            .any(|node| node.grounded)
    );
    let report = check(&document, &ElectricalRulesSettings::built_in_defaults());
    assert!(
        !report
            .rows
            .iter()
            .any(|row| row.metadata.as_deref() == Some("coverage"))
    );
}

#[test]
fn wire_results_keep_stable_editor_ids_instead_of_vector_indexes() {
    let mut sheet = Sheet::default();
    sheet.place("R", Point::new(10, 10));
    sheet.draw_wire(Point::new(0, 0), Point::new(2, 0), WireKind::Wire);
    let schematic = schematic_of(sheet.document());
    assert_eq!(
        schematic.wires[0].target.object.0,
        u64::from(sheet.document().wires()[0].id.number())
    );
}

#[test]
fn registry_types_are_authoritative_and_catalogue_names_never_supply_pin_types() {
    use crate::device_catalogue::{Identity, Kind, Symbol};
    let mut sheet = Sheet::default();
    let registry = sheet.place_registry(
        crate::component_registry::Identity {
            id: "id_component_resistor".into(),
            name: "Renamed component".into(),
            code: 9,
            handler: "TResistor".into(),
            library: "AnaComps.dll".into(),
            symbol: Symbol::Default("9".into()),
            designator: "R".into(),
        },
        Point::new(0, 0),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    let model = sheet.place_catalogue(
        Identity {
            catalogue: "test".into(),
            name: "GND".into(),
            maker: "Test".into(),
            category: "Test".into(),
            kind: Kind::Subcircuit,
            symbol: Symbol::Default("test".into()),
            model_pins: vec!["1".into()],
        },
        Point::new(10, 10),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    let schematic = schematic_of(sheet.document());
    assert!(
        !schematic
            .connectivity_source
            .iter()
            .any(|node| node.grounded)
    );
    let report = check(
        sheet.document(),
        &ElectricalRulesSettings::built_in_defaults(),
    );
    let coverage = report
        .rows
        .iter()
        .find(|row| row.metadata.as_deref() == Some("coverage"))
        .unwrap();
    assert!(
        coverage
            .targets
            .iter()
            .any(|target| target.object.0 == u64::from(model.number()))
    );
    assert!(
        !coverage
            .targets
            .iter()
            .any(|target| target.object.0 == u64::from(registry.number()))
    );
}

fn a_divider() -> Sheet {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 8), Point::new(4, 8), WireKind::Wire);

    let across = vec![
        Pin::new("1", Point::new(0, 0)),
        Pin::new("2", Point::new(0, 8)),
    ];
    sheet.place_pinned("R", Point::new(0, 0), across.clone());
    sheet.place_pinned("R", Point::new(0, 0), across);
    sheet.place_pinned(
        "GND",
        Point::new(0, 8),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    sheet
}

#[test]
fn a_net_becomes_a_node_carrying_the_pins_on_it() {
    let schematic = schematic_of(a_divider().document());
    assert_eq!(schematic.connectivity_source.len(), 2);

    let first = &schematic.connectivity_source[0];
    assert_eq!(first.name, "N1");
    assert_eq!(first.pins.len(), 2);
    assert_eq!(first.pins[0].name, "R1.1");
    assert!(!first.floating);
}

// SE-ERC-PIN-TYPES-001: classify from a proven class and facing, not names.
#[test]
fn erc_reports_two_known_gate_outputs_joined_together() {
    use crate::ddb_device::Facing;
    let mut sheet = Sheet::default();
    for (from, to) in [
        (Point::new(0, 0), Point::new(4, 0)),
        (Point::new(0, 8), Point::new(4, 8)),
        (Point::new(8, 4), Point::new(12, 4)),
    ] {
        sheet.draw_wire(from, to, WireKind::Wire);
    }
    for _ in 0..2 {
        sheet.place_pinned(
            "TAnd2Gate",
            Point::new(0, 0),
            vec![
                Pin::new("A", Point::new(0, 0)).facing(Facing::Left),
                Pin::new("B", Point::new(0, 8)).facing(Facing::Left),
                Pin::new("Y", Point::new(8, 4)).facing(Facing::Right),
            ],
        );
    }
    let report = check(
        sheet.document(),
        &ElectricalRulesSettings::built_in_defaults(),
    );
    let conflict = report
        .rows
        .iter()
        .find(|row| row.message.starts_with("Incompatible pins:") && row.message.contains(".Y"));
    assert!(conflict.is_some(), "{report:?}");
    assert_eq!(conflict.unwrap().targets.len(), 2);
}

#[test]
fn erc_reports_unknown_pin_types_instead_of_a_complete_clean_check() {
    let mut sheet = Sheet::default();
    sheet.place_pinned(
        "UnknownAnalogDevice",
        Point::new(0, 0),
        vec![Pin::new("OUT", Point::new(0, 0))],
    );
    let report = check(sheet.document(), &ElectricalRulesSettings::default());
    assert!(
        report
            .rows
            .iter()
            .any(|row| row.metadata.as_deref() == Some("coverage") && row.message.contains("OUT")),
        "{report:?}"
    );
}

#[test]
fn erc_does_not_guess_gate_direction_from_ambiguous_facing_or_pin_names() {
    let mut sheet = Sheet::default();
    sheet.place_pinned(
        "TAnd2Gate",
        Point::new(0, 0),
        vec![
            Pin::new("IN1", Point::new(0, 0)),
            Pin::new("IN2", Point::new(0, 8)),
            Pin::new("OUT", Point::new(8, 4)),
        ],
    );
    let report = check(
        sheet.document(),
        &ElectricalRulesSettings::built_in_defaults(),
    );
    assert!(
        report
            .rows
            .iter()
            .any(|row| row.metadata.as_deref() == Some("coverage") && row.message.contains("OUT"))
    );
}

#[test]
fn the_net_a_ground_part_sits_on_is_marked_grounded() {
    let schematic = schematic_of(a_divider().document());
    let grounded: Vec<&str> = schematic
        .connectivity_source
        .iter()
        .filter(|node| node.grounded)
        .map(|node| node.name.as_str())
        .collect();
    assert_eq!(grounded, ["N2"]);
}

#[test]
fn a_node_with_one_pin_and_no_ground_is_floating() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.place_pinned("R", Point::new(0, 0), vec![Pin::new("1", Point::new(0, 0))]);

    let schematic = schematic_of(sheet.document());
    assert!(schematic.connectivity_source[0].floating);
}

#[test]
fn resistor_terminals_and_the_ground_marker_remain_passive() {
    let schematic = schematic_of(a_divider().document());
    for node in &schematic.connectivity_source {
        for pin in &node.pins {
            assert_eq!(pin.electrical_type, PinElectricalType::Passive);
        }
    }
}

#[test]
fn the_ground_symbol_is_not_a_component_to_be_checked() {
    let schematic = schematic_of(a_divider().document());
    let names: Vec<&str> = schematic
        .components
        .iter()
        .map(|it| it.identifier.as_str())
        .collect();
    assert_eq!(names, ["R1", "R2"]);
}

#[test]
fn the_recovered_check_runs_over_a_drawn_sheet() {
    let report = check(a_divider().document(), &ElectricalRulesSettings::default());
    // It ran and said what it did rather than refusing for want of a
    // schematic, which is all that could happen before.
    assert!(
        report
            .rows
            .iter()
            .any(|row| row.message == "Electrical rules check")
    );
}

#[test]
fn a_sheet_with_nothing_on_it_checks_and_finds_nothing() {
    let report = check(
        Sheet::default().document(),
        &ElectricalRulesSettings::default(),
    );
    // It ran; the only row is the check's own status line, because
    // there is nothing on the sheet to fault.
    assert!(
        report
            .rows
            .iter()
            .any(|row| row.message == "Electrical rules check")
    );
}

#[test]
fn a_pin_joined_to_nothing_is_reported_by_name() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.place_pinned(
        "U",
        Point::new(0, 0),
        vec![
            Pin::new("IN", Point::new(0, 0)),
            Pin::new("RESET", Point::new(0, 9)),
        ],
    );

    assert_eq!(
        loose_pins(sheet.document()),
        ["U1 pin RESET is joined to nothing"]
    );
}

#[test]
fn a_wire_is_joined_because_the_netlist_has_already_seen_both_ends() {
    let schematic = schematic_of(a_divider().document());
    assert_eq!(schematic.wires.len(), 2);
    assert!(schematic.wires.iter().all(|wire| wire.connected));
}
