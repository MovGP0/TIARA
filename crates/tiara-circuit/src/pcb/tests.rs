//! Synthetic board and document round trips.
use super::{Board, Document, Id, Pad, Part, Symbol, project};
use crate::{
    device_catalogue::{Identity, Kind},
    library_symbol,
    macro_interface::{Interface, PinBinding, Source},
    package::{PackageId, PackageSelection},
    schematic_document::{
        FootprintChange, Pin, Point, Rotation, Sheet, WireKind, virtual_connections::ConnectionEnd,
    },
    schematic_file::{self, Tsc},
    symbol_library::SymbolLibrary,
};
use tiara_format_ports::Export;
use tiara_parts::{
    Terminal,
    drawing::{Artwork, Drawing, Package, PowerScope},
};

type Test<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn embedded(doc: &Document) -> Result<Board, String> {
    project(doc, |_, part| {
        Err(format!("Unexpected native lookup of {}", part.label))
    })
}

fn pad(reference: &str, number: &str) -> Pad {
    Pad {
        reference: reference.into(),
        number: number.into(),
    }
}

fn terminal(number: &str, name: &str, x: i32) -> Terminal {
    Terminal {
        number: number.into(),
        name: name.into(),
        electrical: "passive".into(),
        shape: "line".into(),
        hidden: false,
        position_nm: [x * 1_270_000, 0],
        angle: 0,
        length_nm: 1_270_000,
        name_size_nm: 500_000,
        number_size_nm: 500_000,
        unit: 0,
        style: 0,
        show_stack_numbers: false,
        functions: Vec::new(),
        function: 0,
    }
}

fn drawing() -> Drawing {
    Drawing {
        grid_nm: 1_270_000,
        pins: vec![terminal("1", "2", 0), terminal("2", "1", 5)],
        supplies: Vec::new(),
        style: 1,
        style_name: "Standard".into(),
        bonds: Vec::new(),
        package: None,
        power: None,
        artwork: Artwork::default(),
    }
}

fn place(
    sheet: &mut Sheet,
    x: i32,
    body: Drawing,
    unit: u16,
    onboard: bool,
    value: &str,
) -> Test<Id> {
    let all = body.pins.iter().chain(&body.supplies);
    let numbers: Vec<_> = all.clone().map(|p| p.number.clone()).collect();
    let names = all.map(|p| p.name.clone()).collect();
    let symbol = Symbol::Library {
        unit,
        drawing: Some(Box::new(body)),
        subcircuit: None,
        fields: [
            ("Reference", "U"),
            ("Value", value),
            ("Footprint", "Example:SO8"),
        ]
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .to_vec(),
        numbers: numbers.clone(),
        pin_names: names,
        exclude_from_sim: true,
        include_in_bom: false,
        on_board: onboard,
    };
    let pins = library_symbol::drawing(&symbol)
        .ok_or("Invalid synthetic geometry")?
        .pins;
    Ok(sheet.place_catalogue(
        Identity {
            name: "Gate".into(),
            catalogue: "Example.kicad_sym".into(),
            maker: String::new(),
            category: String::new(),
            kind: Kind::Model,
            model_pins: numbers,
            symbol,
        },
        Point::new(x, 0),
        pins,
    ))
}

#[test]
fn export_preserves_native_pad_order_and_unconnected_pads_after_reopen() -> Test {
    let mut sheet = Sheet::default();
    let mut symbols = SymbolLibrary::at(None);
    let mut changes = Vec::new();
    for x in [0, 10] {
        let id =
            schematic_file::place_stock(&mut sheet, &mut symbols, "R", Point::new(x, 0), "1k")?;
        changes.push(FootprintChange {
            id,
            previous: String::new(),
            footprint: "R_0805".into(),
        });
    }
    sheet.draw_wire(Point::new(5, 0), Point::new(10, 0), WireKind::Wire);
    assert!(embedded(sheet.document()).is_err_and(|e| e.contains("Unassigned footprint")));
    sheet.set_footprints(&changes)?;
    let lookup = |_: &Document, part: &Part| {
        assert_eq!(
            part.native_package().map(|p| p.footprint.as_str()),
            Some("R_0805")
        );
        Ok(vec![vec!["5".into()], vec!["4".into(), "3".into()]])
    };
    let before = project(sheet.document(), lookup)?;
    assert_eq!(before.parts[0].pads, ["5", "4", "3"]);
    assert_eq!(before.nets.len(), 1);
    assert_eq!(before.nets[0].name, "N00001");
    assert_eq!(
        before.nets[0].pads,
        [pad("R1", "3"), pad("R1", "4"), pad("R2", "5")]
    );
    let mut bytes = Vec::new();
    Tsc.export(sheet.document(), &mut bytes)?;
    let saved = schematic_file::read_bytes_with_symbols(&bytes, &mut symbols)?;
    assert_eq!(project(&saved, lookup)?, before);
    Ok(())
}

#[test]
fn native_units_combine_only_when_pad_and_footprint_ownership_agree() -> Test {
    let mut sheet = Sheet::default();
    for (x, unit) in [(0, 1), (10, 2)] {
        let id = sheet.place("R", Point::new(x, 0));
        sheet.rename(id, "U7");
        sheet.load_native_identity(id, 0x20a, vec![Pin::new("A", Point::default())], true);
        sheet.load_native_package(
            id,
            PackageSelection {
                id: PackageId {
                    component: "R".into(),
                    footprint: "DUAL".into(),
                    unit,
                },
                permutations: Vec::new(),
            },
        );
        sheet.draw_wire(Point::new(x, 0), Point::new(x, 3), WireKind::Wire);
    }
    let board = project(sheet.document(), |_, part| {
        let unit = part.native_package().ok_or("Unassigned unit")?.unit;
        Ok(vec![vec![unit.to_string()]])
    })?;
    assert_eq!(board.parts.len(), 1);
    assert_eq!(board.parts[0].reference, "U7");
    assert_eq!(board.parts[0].pads, ["1", "2"]);
    assert_eq!(board.nets.len(), 2);
    assert!(
        project(sheet.document(), |_, _| Ok(vec![vec!["1".into()]]))
            .is_err_and(|why| why.contains("different electrical nets"))
    );
    assert!(project(sheet.document(), |_, _| Ok(vec![])).is_err());
    Ok(())
}

#[test]
fn named_virtual_links_and_distinct_number_paths_survive_serialization() -> Test {
    let mut sheet = Sheet::default();
    let first = place(&mut sheet, 0, drawing(), 1, true, "Gate")?;
    let second = place(&mut sheet, 20, drawing(), 1, true, "Gate")?;
    place(&mut sheet, 40, drawing(), 1, false, "TestOnly")?;
    let pin = |id, pin| ConnectionEnd { id, pin: Some(pin) };
    sheet.set_virtual_label(pin(first, 1), "U2:2")?;
    sheet.set_virtual_label(pin(first, 2), "U2.2")?;
    sheet.add_virtual_label(pin(first, 1), "@DATA", Point::default())?;
    sheet.add_virtual_label(pin(second, 1), "@DATA", Point::default())?;
    let board = embedded(sheet.document())?;
    assert_eq!(board.parts.len(), 2);
    assert_eq!(board.nets.len(), 2);
    let data = board
        .nets
        .iter()
        .find(|net| net.name == "DATA")
        .ok_or("Missing DATA")?;
    assert_eq!(data.pads, [pad("U1", "1"), pad("U2", "1")]);
    assert!(
        board
            .nets
            .iter()
            .any(|net| net.pads == [pad("U1", "2"), pad("U2", "2")])
    );
    let reopened = serde_json::from_slice(&serde_json::to_vec(sheet.document())?)?;
    assert_eq!(embedded(&reopened)?, board);
    sheet.set_virtual_label(pin(first, 2), "U2.99")?;
    assert!(embedded(sheet.document()).is_err_and(|why| why.contains("U2.99")));
    Ok(())
}

#[test]
fn stacked_pads_and_hidden_supplies_use_separate_electrical_identities() -> Test {
    let mut sheet = Sheet::default();
    let mut body = drawing();
    let mut alias = terminal("3", "2", 0);
    alias.hidden = true;
    body.pins.push(alias);
    let mut supply = terminal("8", "VCC", 0);
    supply.hidden = true;
    supply.electrical = "power_in".into();
    body.supplies.push(supply);
    place(&mut sheet, 0, body, 1, true, "Gate")?;
    let mut power = drawing();
    power.pins.truncate(1);
    power.pins[0].electrical = "power_in".into();
    power.power = Some(PowerScope::Global);
    place(&mut sheet, 10, power, 1, false, "VCC")?;
    sheet.draw_wire(Point::new(0, 0), Point::new(0, 3), WireKind::Wire);
    sheet.draw_wire(Point::new(5, 0), Point::new(10, 0), WireKind::Wire);
    let result = embedded(sheet.document())?;
    assert_eq!(result.parts.len(), 1);
    assert_eq!(result.nets.len(), 2);
    assert_eq!(result.nets[0].pads, [pad("U1", "1"), pad("U1", "3")]);
    assert_eq!(result.nets[1].name, "VCC");
    assert_eq!(result.nets[1].pads, [pad("U1", "2"), pad("U1", "8")]);
    Ok(())
}

#[test]
fn embedded_package_ownership_merges_unit_pads_but_not_other_instances() -> Test {
    let mut sheet = Sheet::default();
    let mut first = drawing();
    first.package = Some(Package {
        instance: 0,
        bonds: vec![vec![(1, "1".into()), (2, "1".into())]],
    });
    let owner = place(&mut sheet, 0, first.clone(), 1, true, "Dual")?;
    let mut other = first.clone();
    other.package.as_mut().ok_or("Missing package")?.instance = owner.number();
    other.pins[1].number = "3".into();
    place(&mut sheet, 10, other, 2, true, "Dual")?;
    place(&mut sheet, 20, first, 1, true, "Dual")?;
    for x in [0, 10, 20] {
        sheet.draw_wire(Point::new(x, 0), Point::new(x, 3), WireKind::Wire);
    }
    let result = embedded(sheet.document())?;
    assert_eq!(result.parts.len(), 2);
    assert_eq!(result.parts[0].pads, ["1", "2", "3"]);
    assert_eq!(result.nets.len(), 2);
    assert_eq!(result.nets[0].pads, [pad("U1", "1")]);
    assert_eq!(result.nets[1].pads, [pad("U3", "1")]);
    Ok(())
}

#[test]
fn repeated_macro_instances_bind_ports_in_declared_order_and_never_share_local_ids() -> Test {
    let mut inner = Sheet::default();
    place(&mut inner, 2, drawing(), 1, true, "Gate")?;
    let mut ports = Vec::new();
    for (name, x, lead) in [("IN", 0, 2), ("OUT", 9, 7)] {
        let at = Point::new(x, 0);
        ports.push(inner.place_with_pins(
            "BlockPin",
            at,
            Rotation::None,
            false,
            name,
            vec![Pin::new(name, Point::default())],
        ));
        inner.draw_wire(at, Point::new(lead, 0), WireKind::Wire);
    }
    let body = inner.project_document().with_macro_interface(Interface {
        name: "Stage".into(),
        source: Source::Schematic { ports },
        terminals: vec!["IN".into(), "OUT".into()],
        pins: vec![
            PinBinding {
                name: "Q".into(),
                terminal: 1,
            },
            PinBinding {
                name: "D".into(),
                terminal: 0,
            },
        ],
        library: None,
        device: None,
        layout: None,
    })?;
    let mut sheet = Sheet::default();
    for x in [0, 20] {
        let pins = vec![
            Pin::new("Q", Point::new(9, 0)),
            Pin::new("D", Point::default()),
        ];
        sheet.place_macro(body.clone(), pins, Point::new(x, 0))?;
    }
    sheet.draw_wire(Point::new(9, 0), Point::new(20, 0), WireKind::Wire);
    assert!(embedded(sheet.document()).is_err_and(|why| why.contains("Renumber Components")));
    sheet.renumber()?;
    let board = embedded(sheet.document())?;
    assert_eq!(board.parts.len(), 2);
    assert_eq!(board.nets.len(), 3);
    assert!(
        board
            .nets
            .iter()
            .any(|net| net.pads == [pad("U2", "2"), pad("U4", "1")])
    );
    let reopened = serde_json::from_slice(&serde_json::to_vec(sheet.document())?)?;
    assert_eq!(embedded(&reopened)?, board);
    Ok(())
}

#[test]
fn draft_power_markers_connect_pads_without_becoming_components() -> Test {
    let mut sheet = Sheet::default();
    for x in [0, 20] {
        place(&mut sheet, x, drawing(), 1, true, "Gate")?;
    }
    for (x, kind, value, pin) in [
        (0, "PowerRail", "VCC", "1"),
        (20, "PowerPositive", "VCC", "1"),
        (5, "ProtectiveEarth", "PE", "1"),
        (25, "GND", "AGND", "0"),
    ] {
        let at = Point::new(x, 2);
        let id = sheet.place_with_pins(
            kind,
            at,
            Rotation::None,
            false,
            kind,
            vec![Pin::new(pin, Point::default())],
        );
        sheet.set_value(id, value);
        sheet.draw_wire(Point::new(x, 0), at, WireKind::Wire);
        assert!(
            sheet
                .set_footprints(&[FootprintChange {
                    id,
                    previous: String::new(),
                    footprint: "R_0805".into(),
                }])
                .is_err()
        );
    }
    assert_eq!(sheet.document().footprints().count(), 0);
    let board = embedded(sheet.document())?;
    assert_eq!(board.parts.len(), 2);
    assert_eq!(board.nets.len(), 3);
    for (name, pads) in [
        ("VCC", vec![pad("U1", "1"), pad("U2", "1")]),
        ("PE", vec![pad("U1", "2")]),
        ("AGND", vec![pad("U2", "2")]),
    ] {
        let net = board
            .nets
            .iter()
            .find(|net| net.name == name)
            .ok_or("Missing PCB power net")?;
        assert_eq!(net.pads, pads);
    }
    Ok(())
}

#[test]
fn native_part_with_power_marker_caption_is_still_physical() {
    let mut sheet = Sheet::default();
    let id = sheet.place("PowerRail", Point::default());
    sheet.load_native_identity(id, 0x020b, vec![Pin::new("1", Point::default())], true);
    let doc = sheet.document();
    assert!(!super::connections::marker(doc, &doc.parts()[0]));
}

#[test]
fn conflicting_global_supplies_and_wired_no_connect_pins_are_refused() -> Test {
    let mut sheet = Sheet::default();
    let mut symbol = drawing();
    symbol.pins[1].electrical = "no_connect".into();
    place(&mut sheet, 0, symbol, 1, true, "Gate")?;
    let free = embedded(sheet.document())?;
    assert_eq!(free.parts[0].pads, ["1", "2"]);
    assert!(free.nets.is_empty());
    sheet.draw_wire(Point::new(5, 0), Point::new(5, 2), WireKind::Wire);
    assert!(embedded(sheet.document()).is_err_and(|why| why.contains("no-connect pad 2")));
    sheet.undo();
    let mut power = drawing();
    power.pins.truncate(1);
    power.pins[0].electrical = "power_in".into();
    power.power = Some(PowerScope::Global);
    for (x, name) in [(-10, "VCC"), (-20, "GND")] {
        place(&mut sheet, x, power.clone(), 1, false, name)?;
        sheet.draw_wire(Point::new(x, 0), Point::new(x + 10, 0), WireKind::Wire);
    }
    assert!(embedded(sheet.document()).is_err_and(|why| why.contains("shorted")));
    Ok(())
}

fn repeated_power_module(tiara_ground: bool) -> Test<Sheet> {
    let mut inner = Sheet::default();
    let mut body = drawing();
    for (number, name) in [("7", "VDD"), ("8", "VCC"), ("9", "GND")] {
        let mut supply = terminal(number, name, 0);
        supply.electrical = "power_in".into();
        supply.hidden = true;
        body.supplies.push(supply);
    }
    place(&mut inner, 2, body, 1, true, "Gate")?;
    for (x, lead, name) in [(4, 2, "VCC"), (9, 7, "GND")] {
        let mut power = drawing();
        power.pins.truncate(1);
        power.pins[0].electrical = "power_in".into();
        power.power = Some(PowerScope::Global);
        place(&mut inner, x, power, 1, false, name)?;
        inner.draw_wire(Point::new(x, 0), Point::new(lead, 0), WireKind::Wire);
    }
    if tiara_ground {
        inner.place_with_pins(
            "GND",
            Point::new(11, 0),
            Rotation::None,
            false,
            "",
            vec![Pin::new("1", Point::default())],
        );
        inner.draw_wire(Point::new(9, 0), Point::new(11, 0), WireKind::Wire);
    }
    let pin = Pin::new("P", Point::default());
    let port = inner.place_with_pins(
        "BlockPin",
        Point::default(),
        Rotation::None,
        false,
        "P",
        vec![pin.clone()],
    );
    inner.draw_wire(Point::default(), Point::new(2, 0), WireKind::Wire);
    let module = inner.project_document().with_macro_interface(Interface {
        name: "Module".into(),
        source: Source::Schematic { ports: vec![port] },
        terminals: vec!["P".into()],
        pins: vec![PinBinding {
            name: "P".into(),
            terminal: 0,
        }],
        library: None,
        device: None,
        layout: None,
    })?;
    let mut sheet = Sheet::default();
    for x in [0, 20] {
        sheet.place_macro(module.clone(), vec![pin.clone()], Point::new(x, 0))?;
    }
    sheet.renumber()?;
    Ok(sheet)
}

#[test]
fn repeated_kicad_rails_and_hidden_inputs_are_private_until_ports_connect() -> Test {
    let mut sheet = repeated_power_module(false)?;
    let isolated = embedded(sheet.document())?;
    assert_eq!(isolated.nets.len(), 6);
    let names = isolated
        .nets
        .iter()
        .map(|net| net.name.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(names.len(), 6);
    for name in ["GND", "VCC", "VDD"] {
        assert!(names.contains(name));
    }
    for part in &isolated.parts {
        for numbers in [&["1", "8"][..], &["2", "9"], &["7"]] {
            let pads: Vec<_> = numbers.iter().map(|n| pad(&part.reference, n)).collect();
            assert!(isolated.nets.iter().any(|net| net.pads == pads));
        }
    }
    let reopened = serde_json::from_slice(&serde_json::to_vec(sheet.document())?)?;
    assert_eq!(embedded(&reopened)?, isolated);

    sheet.draw_wire(Point::default(), Point::new(20, 0), WireKind::Wire);
    let linked = embedded(sheet.document())?;
    assert_eq!(linked.nets.len(), 5);
    let vcc = linked
        .nets
        .iter()
        .find(|net| net.name == "VCC")
        .ok_or("Missing VCC")?;
    assert_eq!(vcc.pads.len(), 4);
    for part in &linked.parts {
        for pin in ["1", "8"] {
            assert!(vcc.pads.contains(&pad(&part.reference, pin)));
        }
    }
    Ok(())
}

#[test]
fn tiara_ground_still_spans_repeated_modules() -> Test {
    let mut sheet = repeated_power_module(true)?;
    let board = embedded(sheet.document())?;
    assert_eq!(board.nets.len(), 5);
    let ground = board
        .nets
        .iter()
        .find(|net| net.name == "GND")
        .ok_or("Missing GND")?;
    assert_eq!(ground.pads.len(), 4);
    for part in &board.parts {
        for pin in ["2", "9"] {
            assert!(ground.pads.contains(&pad(&part.reference, pin)));
        }
    }
    // A short inside the first module only becomes visible once its
    // external port is connected to the shared TIARA ground.
    let at = Point::new(-4, 0);
    sheet.place_with_pins(
        "GND",
        at,
        Rotation::None,
        false,
        "",
        vec![Pin::new("1", Point::default())],
    );
    sheet.draw_wire(at, Point::default(), WireKind::Wire);
    assert!(embedded(sheet.document()).is_err_and(|why| why.contains("shorted")));
    Ok(())
}

#[test]
fn unsupported_buses_and_missing_assignments_never_produce_a_partial_board() -> Test {
    let mut sheet = Sheet::default();
    place(&mut sheet, 0, drawing(), 1, true, "Gate")?;
    sheet.place("R", Point::new(10, 0));
    assert!(
        embedded(sheet.document())
            .is_err_and(|why| why.contains("R1") && why.contains("Unassigned"))
    );
    sheet.draw_wire(Point::new(0, 0), Point::new(3, 3), WireKind::Bus);
    assert!(embedded(sheet.document()).is_err_and(|why| why.contains("buses")));
    Ok(())
}
