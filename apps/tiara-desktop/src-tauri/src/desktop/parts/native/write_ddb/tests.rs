use super::super::ddb;
use super::*;
use tiara_format_ddb::Library;
use tiara_parts::{
    Field,
    drawing::{Artwork, Stroke},
};

fn graphic(geometry: Geometry) -> Graphic {
    Graphic {
        unit: 1,
        style: 1,
        geometry,
        stroke: Stroke {
            width_nm: NM,
            pattern: "solid".into(),
            color: Some([10, 20, 30, 255]),
        },
        fill: Fill::Color {
            rgba: [40, 50, 60, 255],
        },
    }
}

fn sample_part() -> Component {
    let pins = [
        ("IN", [-2 * GRID, GRID], 0),
        ("V+", [0, 2 * GRID], 270),
        ("OUT", [2 * GRID, 0], 180),
        ("V-", [0, -2 * GRID], 90),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (name, position_nm, angle))| Terminal {
        number: (i + 1).to_string(),
        name: name.into(),
        position_nm,
        angle,
        shape: "line".into(),
        electrical: "unspecified".into(),
        function: 0,
        functions: vec![],
        hidden: false,
        show_stack_numbers: false,
        length_nm: GRID,
        name_size_nm: 0,
        number_size_nm: 0,
        unit: 1,
        style: 1,
    })
    .collect();
    Component {
        name: "DEMO".into(),
        pins,
        power: None,
        bonds: vec![],
        package_bonds: vec![],
        artwork: Artwork {
            graphics: vec![
                graphic(Geometry::Rectangle {
                    start: [-GRID, GRID],
                    end: [GRID, -GRID],
                }),
                graphic(Geometry::Circle {
                    center: [NM, -NM],
                    radius_nm: 2 * NM,
                }),
                graphic(Geometry::Polyline {
                    points: vec![[0, 0], [NM, 0], [NM, NM], [0, 0]],
                }),
                graphic(Geometry::Text {
                    label: Box::new(Label {
                        value: "Demo".into(),
                        at: [-NM, 2 * NM],
                        angle: 0,
                        size_nm: [4 * NM; 2],
                        thickness_nm: None,
                        face: Some("Arial".into()),
                        bold: true,
                        italic: false,
                        justify: vec!["left".into(), "top".into()],
                        color: Some([4, 3, 2, 255]),
                        box_size: None,
                        margins: [0; 4],
                    }),
                }),
            ],
            show_names: false,
            show_numbers: false,
            name_offset_nm: 0,
        },
        fields: vec![
            Field {
                name: "Reference".into(),
                value: "U".into(),
            },
            Field {
                name: "Value".into(),
                value: "DEMO".into(),
            },
        ],
        body_styles: vec!["Standard".into()],
        simulation: None,
        include_in_bom: true,
        on_board: true,
        exclude_from_sim: false,
    }
}

fn roundtrip(part: &Component, warnings: &mut BTreeSet<String>) -> Result<Component, String> {
    let record = encode(part, warnings)?;
    let bytes = Library {
        records: vec![record.clone()],
        ..Library::default()
    }
    .encode()
    .map_err(|e| e.to_string())?;
    let parsed = Library::parse(&bytes).map_err(|e| e.to_string())?;
    assert_eq!(parsed.records, [record]);
    let mut result = None;
    ddb::visit(&bytes, &mut |part| {
        result = Some(part);
        Ok(())
    })?;
    result.ok_or_else(|| "Missing converted symbol".into())
}

#[test]
fn round_trip_preserves_native_contacts_and_common_shapes() -> Result<(), String> {
    let part = sample_part();
    let mut warnings = BTreeSet::new();
    let result = roundtrip(&part, &mut warnings)?;
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(part.name, result.name);
    assert_eq!(result.field("Reference"), "U");
    let source = &part.artwork.graphics;
    let graphics = &result.artwork.graphics;
    assert_eq!(graphics[..3], source[..3]);
    assert_eq!(graphics[3].geometry, source[3].geometry);
    assert_eq!(result.pins.len(), 4);
    for (before, after) in part.pins.iter().zip(&result.pins) {
        assert_eq!(before.number, after.number);
        assert_eq!(before.name, after.name);
        assert_eq!(before.position_nm, after.position_nm);
        assert_eq!(before.angle, after.angle);
    }
    Ok(())
}

fn verify_probe_nets(part: &Component) -> Result<(), String> {
    use tiara_circuit::{
        device_catalogue::Symbol,
        netlist,
        schematic_document::{Point as GridPoint, Sheet, WireKind},
        symbol_library::SymbolLibrary,
    };
    use tiara_parts::drawing::{Drawing, placement_grid_nm};
    let drawing = Drawing {
        style: 1,
        style_name: "Standard".into(),
        grid_nm: placement_grid_nm(&part.pins)?,
        pins: part.pins.clone(),
        supplies: vec![],
        bonds: vec![],
        package: None,
        power: None,
        artwork: part.artwork.clone(),
    };
    let symbol = Symbol::Library {
        unit: 1,
        drawing: Some(Box::new(drawing)),
        subcircuit: None,
        fields: vec![],
        numbers: part.pins.iter().map(|p| p.number.clone()).collect(),
        pin_names: part.pins.iter().map(|p| p.name.clone()).collect(),
        exclude_from_sim: false,
        include_in_bom: true,
        on_board: true,
    };
    let mut doc = Sheet::default();
    let pins = SymbolLibrary::default().pins_of(&symbol);
    assert_eq!(pins.len(), 4);
    let id = doc.place_pinned("DEMO", GridPoint::new(10, 10), pins);
    // Wire independent probes at fixed schematic coordinates. These are
    // specified by the original fixture, not derived from the exported pins.
    let probes = [
        ("1", (8, 9), (7, 9)),
        ("2", (10, 8), (10, 7)),
        ("3", (12, 10), (13, 10)),
        ("4", (10, 12), (10, 13)),
    ];
    for (_, (x, y), (a, b)) in probes {
        doc.draw_wire(GridPoint::new(x, y), GridPoint::new(a, b), WireKind::Wire)
            .ok_or("missing probe wire")?;
    }
    for (number, _, (x, y)) in probes {
        let net =
            netlist::net_at(doc.document(), GridPoint::new(x, y)).ok_or("missing probe net")?;
        assert_eq!(net.pins, [(id, number.to_owned())]);
    }
    Ok(())
}

#[test]
fn permuted_pad_order_keeps_wires_on_the_same_named_and_numbered_contacts() -> Result<(), String> {
    // The label "4" is distinct from pad 4. Input is deliberately out of order.
    let source = br#"(kicad_symbol_lib (version 20251024)
      (symbol "DEMO" (property "Reference" "U")
        (symbol "DEMO_1_1"
          (pin input line (at 0 -2.54 90) (length 1.27) (name "V-") (number "4"))
          (pin output line (at 2.54 0 180) (length 1.27) (name "OUT") (number "3"))
          (pin input line (at 0 2.54 270) (length 1.27) (name "V+") (number "2"))
          (pin input line (at -2.54 1.27 0) (length 1.27) (name "4") (number "1"))
        )))"#;
    let mut imported = None;
    tiara_format_kicad_symbol::Symbols::visit_folder_definitions(
        &[source.to_vec()],
        &mut |part, _, _| {
            imported = Some(part);
            Ok(())
        },
    )?;
    let part = imported.ok_or("missing source symbol")?;
    let mut expected = sample_part().pins;
    expected[0].name = "4".into();
    verify_probe_nets(&part)?;
    let result = roundtrip(&part, &mut BTreeSet::new())?;
    verify_probe_nets(&result)?;
    for (before, after) in expected.iter().zip(&result.pins) {
        assert_eq!(before.number, after.number);
        assert_eq!(before.name, after.name);
        assert_eq!(before.position_nm, after.position_nm);
        assert_eq!(before.angle, after.angle);
    }
    assert_eq!(result.pins[0].name, "4");
    assert_eq!(result.pins[3].name, "V-");
    Ok(())
}

#[test]
fn reports_metadata_losses_and_substitutes_blank_names() -> Result<(), String> {
    let mut part = sample_part();
    part.pins[0].name.clear();
    part.pins[0].electrical = "input".into();
    part.fields.push(Field {
        name: "Datasheet".into(),
        value: "source".into(),
    });
    part.artwork.graphics.push(graphic(Geometry::Circle {
        center: [22, 0],
        radius_nm: GRID,
    }));
    let mut warnings = BTreeSet::new();
    let result = roundtrip(&part, &mut warnings)?;
    assert_eq!(result.pins[0].name, "1");
    assert_eq!(result.pins[0].number, "1");
    assert!(warnings.iter().any(|s| s.contains("Unnamed")));
    assert!(warnings.contains(ROUNDING));
    assert!(warnings.iter().any(|s| s.contains("Electrical")));
    assert!(warnings.iter().any(|s| s.contains("properties")));
    let unique = warnings.clone();
    encode(&part, &mut warnings)?;
    assert_eq!(unique, warnings);
    Ok(())
}

#[test]
fn refuses_changes_to_contact_topology_and_names_the_symbol() {
    let mut original = sample_part();
    for edit in [
        |p: &mut Component| p.pins[0].position_nm[0] += 1,
        |p: &mut Component| p.pins[1].position_nm = p.pins[0].position_nm,
        |p: &mut Component| p.pins[0].number = "2".into(),
        |p: &mut Component| p.pins[0].number = "5".into(),
        |p: &mut Component| p.pins[0].number = "A1".into(),
        |p: &mut Component| p.pins[0].number = "01".into(),
        |p: &mut Component| p.pins[0].name = "OUT".into(),
        |p: &mut Component| p.pins[0].electrical = "no_connect".into(),
        |p: &mut Component| p.pins[0].unit = 2,
        |p: &mut Component| p.pins[0].hidden = true,
        |p: &mut Component| p.bonds.push(vec!["1".into(), "2".into()]),
        |p: &mut Component| p.pins[0].name = "Long label beyond DDB".into(),
    ] {
        let mut part = original.clone();
        edit(&mut part);
        assert!(encode(&part, &mut BTreeSet::new()).is_err_and(|e| e.contains("DEMO")));
    }
    original.pins[0].position_nm = [i32::MIN, 0];
    assert!(encode(&original, &mut BTreeSet::new()).is_err());
}

#[test]
fn arcs_and_cubic_approximations_retain_endpoints_and_report_loss() -> Result<(), String> {
    let mut part = sample_part();
    let arc = Geometry::Arc {
        start: [-GRID, 0],
        mid: [0, GRID],
        end: [GRID, 0],
    };
    let curve = Geometry::Bezier {
        points: [[-GRID, 0], [-GRID, GRID], [GRID, GRID], [GRID, 0]],
    };
    assert_eq!(sample(&arc)?[16], [0, GRID]);
    assert_eq!(sample(&curve)?[16], [0, GRID * 3 / 4]);
    part.artwork.graphics = vec![graphic(arc), graphic(curve)];
    let mut warnings = BTreeSet::new();
    let result = roundtrip(&part, &mut warnings)?;
    assert!(warnings.iter().any(|s| s.contains("Curves")));
    assert!(result.artwork.graphics.len() > 10);
    assert_eq!(result.pins[1].position_nm, [0, 2 * GRID]);
    Ok(())
}
