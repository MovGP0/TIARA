use super::{Fixture, files, placement};
use crate::{Edit, Editor};
use serde_json::{Value, json};
use std::{fs, path::Path};
use tiara_circuit::{
    device_catalogue::Entry,
    netlist,
    schematic_document::{Document, Part, Point},
};
use tiara_core::{electrical_rules::ElectricalRulesSettings, macro_file, rules_check};

fn led(name: &str, style: u16) -> Result<Entry, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/LEDs & Displays.kicad_sym");
    let items = files::load(&path, None)?;
    placement(
        items.iter().find(|i| i.name == name).ok_or("LED")?,
        1,
        style,
    )
}

fn pad(part: &Part, number: &str) -> Result<Point, String> {
    part.pin_places()
        .into_iter()
        .find(|(n, _)| *n == number)
        .map(|(_, at)| at)
        .ok_or_else(|| format!("missing pad {number}"))
}

fn save(editor: &mut Editor, path: &Path) -> Result<Document, String> {
    editor.save(path)?;
    Ok(macro_file::read(path)
        .map_err(|why| why.to_string())?
        .circuit)
}

#[test]
fn amplifier_feedback_is_a_single_output_even_when_wired_only_at_fb() -> Result<(), String> {
    use tiara_core::electrical_rules::PinElectricalType;

    let f = Fixture::new()?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries");
    let saved = f.0.join("feedback.tsm");
    for (library, names, output, thermal) in [
        (
            "cern/SchLib/Operational Amplifiers.kicad_sym",
            &["OPA858", "OPA858 [alt]", "OPA859", "OPA859 [alt]"][..],
            "OUT",
            ("9", "EP", "power_in"),
        ),
        (
            "kicad/Amplifier_Operational.kicad_sym",
            &["OPA855xDSG", "OPA858xDSG", "OPA859xDSG"][..],
            "",
            ("9", "V-", "passive"),
        ),
    ] {
        let items = files::load(&root.join(library), None)?;
        for &name in names {
            let item = items.iter().find(|i| i.name == name).ok_or(name)?;
            for style in [1, 2] {
                let mut editor = Editor::default();
                let entry = placement(item, 1, style)?;
                let state = editor.place_model(&entry, Point::new(40, 40))?;
                let part = &state.parts[0];
                let fb = pad(part, "1")?;
                let out = pad(part, "6")?;
                assert_ne!(fb, out);
                let tap = tiara_circuit::library_symbol::embedded(part)
                    .and_then(|drawing| drawing.terminal("1"))
                    .ok_or("lost feedback pin")?;
                let end = match tap.angle {
                    180 => Point::new(fb.x + 4, fb.y),
                    270 => Point::new(fb.x, fb.y - 4),
                    0 => Point::new(fb.x - 4, fb.y),
                    90 => Point::new(fb.x, fb.y + 4),
                    _ => return Err(format!("invalid feedback orientation for {name}")),
                };
                for (from, to) in [(fb, end), (out, Point::new(out.x + 4, out.y))] {
                    editor.edit(Edit::Wire { from, to })?;
                    let doc = save(&mut editor, &saved)?;
                    let net = netlist::net_at(&doc, fb).ok_or("lost feedback")?;
                    assert!(net.holds(out));
                    assert_eq!(net.pins.len(), 2);
                    let nodes = rules_check::schematic_of(&doc).connectivity_source;
                    assert_eq!(nodes.len(), 1);
                    assert_eq!(nodes[0].pins.len(), 1);
                    assert_eq!(nodes[0].pins[0].electrical_type, PinElectricalType::Output);
                    assert!(nodes[0].floating);
                    let body = tiara_circuit::library_symbol::embedded(&doc.parts()[0])
                        .ok_or("lost symbol")?;
                    assert_eq!(body.bonds, [["6", "1"]]);
                    for (pad, label, role) in [
                        ("1", "FB", "input"),
                        ("6", output, "output"),
                        ("8", "~{PD}", "input"),
                        thermal,
                    ] {
                        let pin = body.terminal(pad).ok_or("lost terminal")?;
                        assert_eq!((pin.name.as_str(), pin.electrical.as_str()), (label, role));
                    }
                    let mut reversed = body.clone();
                    reversed.bonds[0].reverse();
                    assert!(!reversed.valid_connections());
                }
            }
        }
    }
    Ok(())
}

#[test]
fn bonded_passive_stacks_keep_one_erc_contact_and_every_land() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write(
        "drain.kicad_sym",
        r#"(kicad_symbol_lib(version 20260101)
        (symbol "Drain" (property "TIARA_Bonds" "1,2,3,4") (symbol "Drain_1_1"
            (pin passive line(at -5.08 0 0)(length 2.54)(name "D")(number "1"))
            (pin passive line(at -5.08 0 0)(length 2.54)(name "D")(number "2"))
            (pin passive line(at 5.08 0 180)(length 2.54)(name "D")(number "3"))
            (pin passive line(at 5.08 0 180)(length 2.54)(name "D")(number "4")))))"#,
    )?;
    let item = placement(&files::load(&f.0.join("drain.kicad_sym"), None)?[0], 1, 1)?;
    for (number, dx) in [("1", -2), ("3", 2)] {
        let mut editor = Editor::default();
        let state = editor.place_model(&item, Point::new(40, 40))?;
        let part = &state.parts[0];
        let from = pad(part, number)?;
        editor.edit(Edit::Wire {
            from,
            to: Point::new(from.x + dx, from.y),
        })?;
        let doc = save(&mut editor, &f.0.join("drain.tsm"))?;
        let net = netlist::net_at(&doc, from).ok_or("lost drain")?;
        assert_eq!(net.pins.len(), 4);
        for n in ["1", "2", "3", "4"] {
            assert!(net.pins.contains(&(part.id, n.into())));
        }
        let nodes = rules_check::schematic_of(&doc).connectivity_source;
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].pins.len(), 1);
        let body = tiara_circuit::library_symbol::embedded(&doc.parts()[0]).ok_or("symbol")?;
        for index in 0..4 {
            let mut partial = body.clone();
            partial.bonds[0].remove(index);
            assert!(!partial.valid_connections());
        }
        let mut invalid = body.clone();
        invalid.bonds[0].swap(0, 1);
        assert!(!invalid.valid_connections());
        let mut invalid = body.clone();
        invalid.pins[3].hidden = true;
        assert!(!invalid.valid_connections());
        let mut invalid = body.clone();
        invalid.pins[3].electrical = "input".into();
        assert!(!invalid.valid_connections());
        let mut invalid = body.clone();
        invalid.bonds[0].push("1".into());
        assert!(!invalid.valid_connections());
    }
    Ok(())
}

#[test]
fn feedback_reaches_every_stacked_output_pad_from_either_side() -> Result<(), String> {
    use tiara_core::electrical_rules::PinElectricalType;

    let f = Fixture::new()?;
    f.write(
        "stack.kicad_sym",
        r#"(kicad_symbol_lib(version 20260101)
        (symbol "Amp" (property "TIARA_Bonds" "2,1") (symbol "Amp_1_1"
            (pin bidirectional line(at -5.08 0 0)(length 2.54)(name "FB")(number "1"))
            (pin passive line(at 5.08 0 180)(length 2.54)(hide yes)(name "OUT")(number "3"))
            (pin output line(at 5.08 0 180)(length 2.54)(name "OUT")(number "2"))
            (pin passive line(at 5.08 0 180)(length 2.54)(hide yes)(name "OUT")(number "4"))
            (pin passive line(at 5.08 0 180)(length 2.54)(hide yes)(name "OUT")(number "5")))))"#,
    )?;
    let item = placement(&files::load(&f.0.join("stack.kicad_sym"), None)?[0], 1, 1)?;
    for (number, dx) in [("1", -2), ("2", 2)] {
        let mut editor = Editor::default();
        let state = editor.place_model(&item, Point::new(40, 40))?;
        let part = &state.parts[0];
        let from = pad(part, number)?;
        editor.edit(Edit::Wire {
            from,
            to: Point::new(from.x + dx, from.y),
        })?;
        let doc = save(&mut editor, &f.0.join("stack.tsm"))?;
        let groups = netlist::internal_bonds(&doc);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0][0], (part.id, "2"));
        let net = netlist::net_at(&doc, from).ok_or("lost output")?;
        assert_eq!(net.pins.len(), 5);
        for n in ["1", "2", "3", "4", "5"] {
            assert!(groups[0].contains(&(part.id, n)));
            assert!(net.pins.contains(&(part.id, n.into())));
        }
        let nodes = rules_check::schematic_of(&doc).connectivity_source;
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].pins.len(), 1);
        assert_eq!(nodes[0].pins[0].electrical_type, PinElectricalType::Output);
        let body = tiara_circuit::library_symbol::embedded(&doc.parts()[0]).ok_or("symbol")?;
        let mut invalid = body.clone();
        invalid.bonds[0][0] = "3".into();
        assert!(!invalid.valid_connections());
        let mut invalid = body.clone();
        let alias = invalid
            .pins
            .iter_mut()
            .find(|p| p.number == "3")
            .ok_or("alias")?;
        alias.electrical = "output".into();
        assert!(!invalid.valid_connections());
    }
    Ok(())
}

#[test]
fn amplifier_tabs_only_join_the_supply_when_internally_bonded() -> Result<(), String> {
    use tiara_core::electrical_rules::PinElectricalType;

    let f = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Operational Amplifiers.kicad_sym");
    let items = files::load(&path, None)?;
    for base in [
        "OPA544",
        "THS4631DGN",
        "OPA659IDRB",
        "Operational Amplifier Type1 + Exposed Pad",
    ] {
        let bonded = base == "OPA544";
        let (supply, tab) = if bonded { ("3", "6") } else { ("4", "9") };
        for suffix in ["", " [alt]"] {
            let name = format!("{base}{suffix}");
            let item = items.iter().find(|i| i.name == name).ok_or(&name)?;
            for style in [1, 2] {
                let mut editor = Editor::default();
                let entry = placement(item, 1, style)?;
                let state = editor.place_model(&entry, Point::new(40, 40))?;
                let rail = pad(&state.parts[0], supply)?;
                let exposed = pad(&state.parts[0], tab)?;
                assert_ne!(rail.x, exposed.x);
                for from in [rail, exposed] {
                    editor.edit(Edit::Wire {
                        from,
                        to: Point::new(from.x, from.y + 3),
                    })?;
                }
                let doc = save(&mut editor, &f.0.join("tab.tsm"))?;
                let net = netlist::net_at(&doc, rail).ok_or("lost negative rail")?;
                assert_eq!(net.holds(exposed), bonded, "{name} style {style}");
                let nodes = rules_check::schematic_of(&doc).connectivity_source;
                assert_eq!(nodes.len(), if bonded { 1 } else { 2 });
                assert!(nodes.iter().all(|n| n.pins.len() == 1 && n.floating));
                let passive = nodes
                    .iter()
                    .filter(|n| n.pins[0].electrical_type == PinElectricalType::Passive)
                    .count();
                assert_eq!(passive, usize::from(base == "THS4631DGN"));
                assert!(nodes.iter().all(|n| matches!(
                    n.pins[0].electrical_type,
                    PinElectricalType::Power | PinElectricalType::Passive
                )));
            }
        }
    }
    Ok(())
}

#[test]
fn slug_shares_only_its_own_anode_even_after_rotation_and_reload() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("bond.tsm");
    for style in [1, 2] {
        let mut editor = Editor::default();
        let entry = led("LED_AVAGO_ASMT-MYB9", style)?;
        let id = editor.place_model(&entry, Point::new(40, 40))?.parts[0].id;
        editor.edit(Edit::Select {
            id: Some(id.number()),
        })?;
        editor.edit(Edit::Mirror {})?;
        let state = editor.edit(Edit::Rotate {})?;
        let slug = pad(&state.parts[0], "3")?;
        let anode = pad(&state.parts[0], "1")?;
        assert_ne!(slug, anode);
        assert_ne!(slug.x, anode.x);
        let second = editor.place_model(&entry, Point::new(90, 40))?.parts[1].id;
        let loose = save(&mut editor, &path)?;
        assert!(netlist::nets(&loose).is_empty());
        assert_eq!(netlist::loose_pins(&loose).len(), 6);
        editor.edit(Edit::Wire {
            from: slug,
            to: Point::new(slug.x, slug.y + 3),
        })?;
        let doc = save(&mut editor, &path)?;
        let net = netlist::net_at(&doc, anode).ok_or("unwired anode")?;
        assert!(net.holds(slug));
        assert_eq!(net.parts, [id]);
        assert_eq!(net.pins.len(), 2);
        let loose = netlist::loose_pins(&doc);
        assert_eq!(loose.len(), 4);
        assert!(loose.contains(&(id, "2".into())));
        assert_eq!(loose.iter().filter(|(p, _)| *p == second).count(), 3);
        let erc = rules_check::schematic_of(&doc);
        assert_eq!(erc.connectivity_source[0].pins.len(), 1);
        assert!(erc.connectivity_source[0].floating);
    }
    Ok(())
}

#[test]
fn unwired_slug_cannot_pick_up_an_overlapping_foreign_pin() -> Result<(), String> {
    use tiara_circuit::schematic_document::{Sheet, WireKind};
    let f = Fixture::new()?;
    // Imported sheets can contain overlaps that interactive placement rejects.
    let mut sheet = Sheet::default();
    let entry = led("LED_AVAGO_ASMT-MYB9", 1)?;
    let pins = Editor::default().preview_model(&entry)?.part.pins;
    let at = Point::new(30, 30);
    let first = sheet.place_catalogue(entry.identity(), at, pins.clone());
    let anode = pad(&sheet.document().parts()[0], "1")?;
    let slug = pad(&sheet.document().parts()[0], "3")?;
    let other = sheet.place_catalogue(
        entry.identity(),
        Point::new(at.x, at.y + slug.y - anode.y),
        pins,
    );
    sheet
        .draw_wire(anode, Point::new(anode.x - 4, anode.y), WireKind::Wire)
        .ok_or("missing anode wire")?;
    let path = f.0.join("overlap.tsm");
    macro_file::write(
        &path,
        &macro_file::Macro {
            circuit: sheet.project_document(),
            ..macro_file::Macro::default()
        },
    )
    .map_err(|why| why.to_string())?;
    let doc = macro_file::read(&path)
        .map_err(|why| why.to_string())?
        .circuit;
    assert_eq!(pad(&doc.parts()[1], "1")?, slug);
    let net = netlist::net_at(&doc, slug).ok_or("lost slug")?;
    assert_eq!(net.parts, [first]);
    assert!(netlist::loose_pins(&doc).contains(&(other, "1".into())));
    Ok(())
}

#[test]
fn isolated_thermal_pad_stays_independent() -> Result<(), String> {
    let f = Fixture::new()?;
    let mut editor = Editor::default();
    let state = editor.place_model(&led("LED_LUMILEDS_L1CU", 2)?, Point::new(30, 30))?;
    let slug = pad(&state.parts[0], "2")?;
    editor.edit(Edit::Wire {
        from: slug,
        to: Point::new(slug.x, slug.y + 2),
    })?;
    let path = f.0.join("isolated.tsm");
    let doc = save(&mut editor, &path)?;
    assert_eq!(
        netlist::nets(&doc)[0].pins,
        [(state.parts[0].id, "2".into())]
    );
    let raw: Value = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(raw["version"], 27);
    Ok(())
}

#[test]
fn bonded_pad_joins_scalar_wires_and_reports_driver_conflicts_or_buses() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write("driver.kicad_sym",r#"(kicad_symbol_lib(version 20260101)
        (symbol "Supply"(symbol "Supply_1_1"(pin power_out line(at 0 0 0)(length 1)(name "V")(number "1")))))"#)?;
    let driver = placement(&files::load(&f.0.join("driver.kicad_sym"), None)?[0], 1, 1)?;
    let entry = led("LED_AVAGO_ASMT-MYB9", 1)?;
    for bus in [true, false] {
        let mut editor = Editor::default();
        let state = editor.place_model(&entry, Point::new(40, 40))?;
        for number in ["1", "3"] {
            let from = pad(&state.parts[0], number)?;
            let to = Point::new(from.x - 4, from.y);
            editor.place_model(&driver, to)?;
            editor.edit(if bus && number == "3" {
                Edit::Bus { from, to }
            } else {
                Edit::Wire { from, to }
            })?;
        }
        let doc = save(&mut editor, &f.0.join("outputs.tsm"))?;
        assert_eq!(netlist::wire_nets(doc.wires()).len(), 2);
        let count = if bus { 2 } else { 1 };
        assert_eq!(netlist::connected_wires(&doc).len(), count);
        let nets = netlist::nets(&doc);
        assert_eq!(nets.len(), count);
        let report = rules_check::check(&doc, &ElectricalRulesSettings::built_in_defaults());
        let has = |s: &str| {
            report
                .rows
                .iter()
                .any(|r| r.message.contains(s) && r.metadata.as_deref() == Some("error"))
        };
        assert_eq!(has("requires a scalar wire"), bus);
        assert_eq!(has("conflicting power outputs"), !bus);
        if !bus {
            assert_eq!(nets[0].parts.len(), 3);
            assert_eq!(nets[0].pins.len(), 4);
            assert!(!rules_check::schematic_of(&doc).connectivity_source[0].floating);
        }
    }
    Ok(())
}

#[test]
fn saved_bonds_require_valid_members_and_a_capable_reader() -> Result<(), String> {
    let f = Fixture::new()?;
    let mut editor = Editor::default();
    editor.place_model(&led("LED_AVAGO_ASMT-MYB9", 1)?, Point::new(30, 30))?;
    let path = f.0.join("bond.tsm");
    editor.save(&path)?;
    let mut record: Value = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(record["version"], 31);
    let ptr = "/circuit/parts/0/catalogue/symbol/Library/drawing/bonds";
    assert_eq!(record.pointer(ptr), Some(&json!([["1", "3"]])));
    for value in [
        json!([]),
        json!([["1"]]),
        json!([["1", "9"]]),
        json!([["3", "3"]]),
        json!([["1", "3"], ["2", "3"]]),
    ] {
        let mut bad = record.clone();
        *bad.pointer_mut(ptr).ok_or("missing bonds")? = value;
        assert!(macro_file::decode(bad.to_string().as_bytes()).is_err());
    }
    record["version"] = json!(30);
    assert!(macro_file::decode(record.to_string().as_bytes()).is_err());
    Ok(())
}
