mod combo;
mod dividers;
mod dsub;
mod edge;
mod modular;
mod phone;
mod switches_and_semiconductors;
mod usb;
mod valves;
mod xlr;
use super::{Fixture, files, placement, select_package};
use crate::{Edit, Editor};
use serde_json::{Value, json};
use std::path::Path;
use tiara_circuit::{
    device_catalogue::Entry,
    library_symbol, netlist,
    schematic_document::{Document, Part, Point, Sheet},
};
use tiara_core::{
    electrical_rules::{ElectricalRulesSettings, PinElectricalType},
    macro_file, rules_check,
};

fn unit(number: u16, style: u16, instance: Option<u32>) -> Result<Entry, String> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/4xxx.kicad_sym");
    let items = files::load(&path, None)?;
    let mut entry = placement(
        items.iter().find(|i| i.name == "14538").ok_or("14538")?,
        number,
        style,
    )?;
    if let Some(id) = instance {
        select_package(&mut entry, id)?;
    }
    Ok(entry)
}
fn package(p: &Part) -> Result<u32, String> {
    library_symbol::embedded(p)
        .and_then(|b| b.package.as_ref())
        .map(|g| g.instance)
        .ok_or_else(|| "lost package".into())
}
fn at(p: &Part, pad: &str) -> Result<Point, String> {
    p.pin_places()
        .into_iter()
        .find(|(n, _)| *n == pad)
        .map(|(_, point)| point)
        .ok_or_else(|| "missing pad".into())
}
fn saved(e: &mut Editor, path: &Path) -> Result<Document, String> {
    e.save(path)?;
    macro_file::read(path)
        .map(|m| m.circuit)
        .map_err(|why| why.to_string())
}

#[test]
fn package_units_inherit_the_first_footprint_without_mutating_the_library() -> Result<(), String> {
    use tiara_circuit::device_catalogue::Symbol;
    let mut editor = Editor::default();
    let mut first = unit(1, 1, None)?;
    let Symbol::Library { fields, .. } = &mut first.symbol else {
        return Err("library".into());
    };
    fields.retain(|(k, _)| !k.eq_ignore_ascii_case("Footprint"));
    fields.push(("Footprint".into(), "Example:Variant".into()));
    let state = editor.place_model(&first, Point::new(30, 40))?;
    let instance = package(&state.parts[0])?;
    let mut second = unit(2, 2, Some(instance))?;
    assert!(
        editor
            .inherit_footprint(&mut second, instance, true)
            .is_err()
    );
    editor.inherit_footprint(&mut second, instance, false)?;
    let state = editor.place_model(&second, Point::new(80, 40))?;
    for part in &state.parts {
        let Some(Symbol::Library { fields, .. }) = part.catalogue.as_ref().map(|c| &c.symbol)
        else {
            return Err("library".into());
        };
        assert!(
            fields
                .iter()
                .any(|(k, v)| k == "Footprint" && v == "Example:Variant")
        );
    }
    let fresh = unit(2, 2, None)?;
    let Symbol::Library { fields, .. } = fresh.symbol else {
        return Err("library".into());
    };
    assert!(!fields.iter().any(|(_, v)| v == "Example:Variant"));
    Ok(())
}

#[test]
fn package_bonds_follow_only_selected_units_and_survive_paste() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("package.tsm");
    for style in [1, 2] {
        let mut e = Editor::default();
        let first = unit(1, style, None)?;
        let state = e.place_model(&first, Point::new(30, 40))?;
        let id = package(&state.parts[0])?;
        let cx = at(&state.parts[0], "1")?;
        e.edit(Edit::Wire {
            from: cx,
            to: Point::new(cx.x, cx.y - 4),
        })?;
        let doc = saved(&mut e, &path)?;
        assert_eq!(netlist::nets(&doc)[0].pins.len(), 1);
        let state = e.place_model(&unit(2, 3 - style, Some(id))?, Point::new(80, 40))?;
        let other = at(&state.parts[1], "15")?;
        let doc = saved(&mut e, &path)?;
        let partial = netlist::net_at(&doc, cx).ok_or("first gate")?;
        assert!(partial.holds(other));
        assert_eq!(partial.parts.len(), 2);
        assert_eq!(partial.pins.len(), 2);
        assert_eq!(
            rules_check::schematic_of(&doc).connectivity_source[0]
                .pins
                .len(),
            1
        );
        let mut e = Editor::default();
        e.open(&path)?;
        assert!(
            e.place_model(&unit(1, style, Some(id))?, Point::new(20, 40))
                .is_err()
        );
        assert!(
            e.place_model(&unit(3, style, Some(999))?, Point::new(20, 40))
                .is_err()
        );
        let state = e.place_model(&unit(3, style, Some(id))?, Point::new(130, 40))?;
        let vss = at(&state.parts[2], "8")?;
        e.edit(Edit::Wire {
            from: vss,
            to: Point::new(vss.x, vss.y + 4),
        })?;
        let state = e.place_model(&first, Point::new(180, 40))?;
        assert_ne!(package(&state.parts[3])?, id);
        let second = at(&state.parts[3], "1")?;
        e.edit(Edit::Wire {
            from: second,
            to: Point::new(second.x, second.y - 4),
        })?;
        let doc = saved(&mut e, &path)?;
        assert_eq!(netlist::connected_wires(&doc).len(), 2);
        let net = netlist::net_at(&doc, cx).ok_or("missing supply")?;
        assert_eq!(net.pins.len(), 3);
        assert!(net.holds(vss) && net.holds(other) && !net.holds(second));
        let nodes = rules_check::schematic_of(&doc).connectivity_source;
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].pins.len(), 1);
        assert!(nodes[0].floating);
        assert_eq!(nodes[0].pins[0].electrical_type, PinElectricalType::Power);
        let mut sheet = Sheet::holding(doc);
        sheet.select_all();
        sheet.capture_selection().map_err(|why| why.to_string())?;
        sheet.paste_selection_checked(Point::new(0, 100))?;
        let pasted = sheet.document();
        assert!(library_symbol::valid(pasted));
        assert_eq!(netlist::nets(pasted).len(), 4);
        assert_ne!(package(&pasted.parts()[4])?, id);
        assert_eq!(package(&pasted.parts()[4])?, package(&pasted.parts()[6])?);
        sheet.undo();
        assert_eq!(netlist::nets(sheet.document()).len(), 2);
        sheet.select(sheet.document().parts()[0].id, false);
        sheet.delete_selection();
        assert!(library_symbol::valid(sheet.document()));
        assert_eq!(
            netlist::net_at(sheet.document(), vss)
                .ok_or("remaining units")?
                .pins
                .len(),
            2
        );
    }
    Ok(())
}

#[test]
fn package_bonds_reject_bus_shorts_and_mismatched_saved_units() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("bus.tsm");
    let mut e = Editor::default();
    let state = e.place_model(&unit(1, 1, None)?, Point::new(30, 40))?;
    let id = package(&state.parts[0])?;
    let state = e.place_model(&unit(2, 1, Some(id))?, Point::new(80, 40))?;
    let a = at(&state.parts[0], "1")?;
    let b = at(&state.parts[1], "15")?;
    e.edit(Edit::Wire {
        from: a,
        to: Point::new(a.x, a.y - 4),
    })?;
    e.edit(Edit::Bus {
        from: b,
        to: Point::new(b.x, b.y - 4),
    })?;
    let doc = saved(&mut e, &path)?;
    assert_eq!(netlist::nets(&doc).len(), 2);
    assert!(
        rules_check::check(&doc, &ElectricalRulesSettings::built_in_defaults())
            .rows
            .iter()
            .any(|r| r.message.contains("requires a scalar wire"))
    );
    let raw: Value = serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(raw["version"], 38);
    for (ptr, value) in [
        ("/version", json!(37)),
        ("/circuit/parts/1/catalogue/name", json!("other")),
        (
            "/circuit/parts/1/catalogue/symbol/Library/drawing/package/instance",
            json!(0),
        ),
        (
            "/circuit/parts/1/catalogue/symbol/Library/drawing/package/bonds/0/0/1",
            json!("16"),
        ),
        (
            "/circuit/parts/0/catalogue/symbol/Library/drawing/package/bonds/0/1/1",
            json!("8"),
        ),
    ] {
        let mut bad = raw.clone();
        *bad.pointer_mut(ptr).ok_or(ptr)? = value;
        assert!(
            macro_file::decode(bad.to_string().as_bytes()).is_err(),
            "{ptr}"
        );
    }
    Ok(())
}
