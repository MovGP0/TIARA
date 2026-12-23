use super::*;
use tiara_circuit::device_catalogue::Entry;
use tiara_circuit::{
    netlist,
    schematic_document::{Document, Point, Sheet, WireKind},
    spice_netlist,
};

fn entry(file: &str, name: &str, unit: u16) -> Result<Entry, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries")
        .join(file);
    let list = files::load(&path, None)?;
    let item = list
        .iter()
        .find(|item| item.name == name)
        .ok_or("missing symbol")?;
    placement(item, unit, 1)
}

fn power(name: &str) -> Result<Entry, String> {
    entry("kicad/power.kicad_sym", name, 1)
}

fn load(editor: &mut crate::Editor, path: &Path) -> Result<Document, String> {
    editor.save(path)?;
    Ok(tiara_core::macro_file::read(path)
        .map_err(|why| why.to_string())?
        .circuit)
}

#[test]
fn matching_values_join_only_scalar_power_wires() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("rails.tsm");
    let mut editor = crate::Editor::default();
    let vcc = power("VCC")?;
    let flag = power("PWR_FLAG")?;
    let mut points = vec![];
    let mut ids = vec![];
    for (i, symbol) in [&vcc, &vcc, &vcc, &flag, &flag].into_iter().enumerate() {
        let at = Point::new(
            10 + i32::try_from(i).map_err(|why| why.to_string())? * 10,
            10,
        );
        let state = editor.place_model(symbol, at)?;
        ids.push(state.parts[i].id);
        let to = Point::new(at.x, at.y + 3);
        editor.edit(if i == 2 {
            crate::Edit::Bus { from: at, to }
        } else {
            crate::Edit::Wire { from: at, to }
        })?;
        points.push(at);
    }
    let doc = load(&mut editor, &path)?;
    assert_eq!(netlist::nets(&doc).len(), 4);
    assert_eq!(netlist::connected_wires(&doc).len(), 4);
    assert_eq!(
        netlist::net_at(&doc, points[0]).ok_or("lost VCC")?.parts,
        ids[..2]
    );
    assert!(netlist::net_at(&doc, points[2]).ok_or("lost bus")?.is_a_bus);
    assert!(
        spice_netlist::of(&doc, "rails")
            .wanting
            .iter()
            .any(|e| e.contains("scalar wire"))
    );
    editor.edit(crate::Edit::Value {
        id: ids[1].number(),
        value: "Vcc".into(),
    })?;
    assert_eq!(netlist::nets(&load(&mut editor, &path)?).len(), 5);
    editor.edit(crate::Edit::Undo {})?;
    assert_eq!(netlist::nets(&load(&mut editor, &path)?).len(), 4);
    Ok(())
}

#[test]
fn cern_7420_supply_is_independent_of_coincident_inputs() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("gate.tsm");
    for (unit, input) in [(1, "5"), (2, "13")] {
        let gate = entry("cern/SchLib/Standard Logic.kicad_sym", "7420", unit)?;
        let mut editor = crate::Editor::default();
        let state = editor.place_model(&gate, Point::new(40, 40))?;
        let chip = &state.parts[0];
        let id = chip.id;
        assert_eq!(chip.pins.len(), 5);
        assert!(chip.pins.iter().all(|p| p.name != "14" && p.name != "7"));
        assert_eq!(
            chip.catalogue.as_ref().ok_or("identity")?.model_pins.len(),
            7
        );
        let from = chip
            .pin_places()
            .into_iter()
            .find(|(n, _)| *n == input)
            .ok_or("input")?
            .1;
        editor.edit(crate::Edit::Wire {
            from,
            to: Point::new(from.x - 3, from.y),
        })?;
        let doc = load(&mut editor, &path)?;
        assert_eq!(
            netlist::net_at(&doc, from).ok_or("missing input")?.pins,
            [(id, input.to_string())]
        );
        assert!(netlist::loose_pins(&doc).contains(&(id, "14".into())));
        assert!(
            spice_netlist::of(&doc, "unpowered")
                .wanting
                .iter()
                .any(|e| e.contains("14 has no wired VCC"))
        );
        assert!(
            tiara_core::rules_check::loose_pins(&doc)
                .iter()
                .any(|e| e.contains("VCC"))
        );
        let at = Point::new(10, 10);
        editor.place_model(&power("VCC")?, at)?;
        editor.edit(crate::Edit::Wire {
            from: at,
            to: Point::new(10, 15),
        })?;
        let gnd = Point::new(20, 10);
        editor.place_model(&power("GND")?, gnd)?;
        let wired = editor.edit(crate::Edit::Wire {
            from: gnd,
            to: Point::new(20, 15),
        })?;
        let doc = load(&mut editor, &path)?;
        assert_eq!(
            netlist::net_at(&doc, from).ok_or("lost input")?.pins,
            [(id, input.to_string())]
        );
        for (place, pad) in [(at, "14"), (gnd, "7")] {
            assert!(
                netlist::net_at(&doc, place)
                    .ok_or("supply")?
                    .pins
                    .contains(&(id, pad.into()))
            );
            assert!(!netlist::loose_pins(&doc).contains(&(id, pad.into())));
        }
        let reopened = crate::Editor::default().open(&path)?;
        assert_eq!(wired.parts, reopened.parts);
        assert_eq!(wired.symbols, reopened.symbols);
        assert!(netlist::missing_supplies(&doc, &netlist::nets(&doc)).is_empty());
        assert!(
            spice_netlist::of(&doc, "powered")
                .wanting
                .iter()
                .any(|e| e.contains("no verified SPICE binding"))
        );
        let nodes = tiara_core::rules_check::schematic_of(&doc).connectivity_source;
        assert!(
            nodes
                .iter()
                .any(|n| n.grounded && n.pins.iter().any(|p| p.name.ends_with(".7")))
        );
        assert!(nodes.iter().any(|n| !n.grounded
            && n.pins.iter().any(|p| p.name.ends_with(".14")
                && p.electrical_type == tiara_core::electrical_rules::PinElectricalType::Power)));
    }
    Ok(())
}

#[test]
fn timer_supplies_are_scoped_and_unwired_pads_remain_reported() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("timer.tsm");
    let mut editor = crate::Editor::default();
    for unit in 1..=2 {
        let timer = entry("cern/SchLib/Analog & Interface.kicad_sym", "NE556", unit)?;
        editor.place_model(&timer, Point::new(10, 30 * i32::from(unit)))?;
    }
    let doc = load(&mut editor, &path)?;
    let logical = netlist::nets(&doc);
    assert_eq!(logical.len(), 2);
    assert!(
        logical
            .iter()
            .all(|n| n.places.is_empty() && n.pins.len() == 2)
    );
    assert_eq!(netlist::missing_supplies(&doc, &logical).len(), 4);
    assert!(netlist::connected_wires(&doc).is_empty());
    let mut outer = Sheet::default();
    let at = Point::new(10, 10);
    let entry = power("VCC")?;
    let id = outer.place_catalogue(
        entry.identity(),
        at,
        vec![tiara_circuit::schematic_document::Pin::new(
            "1",
            Point::default(),
        )],
    );
    outer.draw_wire(at, Point::new(10, 15), WireKind::Wire);
    let block = outer.place_pinned("Macro", Point::new(30, 10), vec![]);
    assert!(outer.set_macro_body(block, doc));
    let outer = outer.document();
    let body = outer.macro_body(block).ok_or("missing child")?;
    assert_eq!(netlist::nets(body), logical);
    assert_eq!(netlist::net_at(outer, at).ok_or("parent")?.parts, [id]);
    Ok(())
}

#[test]
fn implicit_supply_tampering_is_rejected() -> Result<(), String> {
    let f = Fixture::new()?;
    let mut editor = crate::Editor::default();
    let timer = entry("cern/SchLib/Analog & Interface.kicad_sym", "NE556", 1)?;
    editor.place_model(&timer, Point::new(40, 40))?;
    let path = f.0.join("timer.tsm");
    editor.save(&path)?;
    let record: serde_json::Value =
        serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    assert_eq!(record["version"], 30);
    let base = "/circuit/parts/0/catalogue/symbol/Library/drawing/supplies/0/";
    for (field, val) in [
        ("hidden", serde_json::json!(false)),
        ("name", serde_json::json!("VDD")),
        ("number", serde_json::json!("1")),
        ("electrical", serde_json::json!("input")),
    ] {
        let mut bad = record.clone();
        *bad.pointer_mut(&format!("{base}{field}"))
            .ok_or("missing hidden pin")? = val;
        assert!(tiara_core::macro_file::decode(bad.to_string().as_bytes()).is_err());
    }
    let mut old = record;
    old["version"] = serde_json::json!(29);
    assert!(tiara_core::macro_file::decode(old.to_string().as_bytes()).is_err());
    Ok(())
}

#[test]
fn generated_numbers_and_local_labels_do_not_bind_global_inputs() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write(
        "scope.kicad_sym",
        r#"(kicad_symbol_lib(version 20251024)
        (symbol "Gate"(symbol "Gate_1_1"
            (pin input line(at 0 0 0)(length 2.54)(name "A")(number "1"))
            (pin power_in line(at 0 0 0)(length 0)(hide yes)(name "N1")(number "2"))))
        (symbol "Local"(power local)(property "Value" "N1")(symbol "Local_1_1"
            (pin power_in line(at 0 0 0)(length 0)(name "")(number "1"))))
        (symbol "Global"(power)(property "Value" "N1")(symbol "Global_1_1"
            (pin power_in line(at 0 0 0)(length 0)(hide yes)(name "N1")(number "1")))))"#,
    )?;
    let items = files::load(&f.0.join("scope.kicad_sym"), None)?;
    let symbol = |name: &str| {
        placement(
            items
                .iter()
                .find(|p| p.name == name)
                .ok_or("missing symbol")?,
            1,
            1,
        )
    };
    let mut editor = crate::Editor::default();
    let at = Point::new(10, 10);
    let gate = editor.place_model(&symbol("Gate")?, at)?.parts[0].id;
    editor.place_model(&symbol("Local")?, at)?;
    editor.edit(crate::Edit::Wire {
        from: at,
        to: Point::new(10, 12),
    })?;
    let path = f.0.join("scope.tsm");
    let doc = load(&mut editor, &path)?;
    assert_eq!(netlist::nets(&doc)[0].name(), "N1");
    assert_eq!(netlist::loose_pins(&doc), [(gate, "2".to_owned())]);
    let remote = Point::new(20, 10);
    editor.place_model(&symbol("Global")?, remote)?;
    editor.edit(crate::Edit::Wire {
        from: remote,
        to: Point::new(20, 12),
    })?;
    let doc = load(&mut editor, &path)?;
    assert_eq!(netlist::nets(&doc).len(), 2);
    assert!(
        netlist::net_at(&doc, remote)
            .ok_or("global net")?
            .pins
            .contains(&(gate, "2".into()))
    );
    assert!(netlist::loose_pins(&doc).is_empty());
    Ok(())
}
