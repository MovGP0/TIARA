use super::{
    Edit, Editor, Fixture, Point, Sheet, at, files, library_symbol, netlist, package, placement,
    rules_check, saved, select_package,
};
use crate::desktop::parts::Asset;
use std::path::Path;

#[test]
fn cern_resistor_dividers_join_only_the_selected_package_and_tap() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("divider.tsm");
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Resistors.kicad_sym");
    let items = files::load(&file, None)?;
    let mut totals = (0, 0);
    for item in items {
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(item.name);
        };
        if symbol.package_bonds.is_empty() || symbol.pins.iter().any(|p| p.unit == 0) {
            continue;
        }
        let expected: &[&str] = match item.name.as_str() {
            "RN_CADDOCK_1776-C6815_a" => &["2", "3", "4", "5"],
            "RN_VISHAY_Y4950V0300BU0L" => &["2", "5"],
            n if n.starts_with("RN Div 12-23")
                || n.contains("M R2=")
                || n.starts_with("RN_EBG")
                || n.starts_with("RN_VISHAY")
                || n.contains("900K") =>
            {
                &["2"]
            }
            _ => &["3"],
        };
        let mut editor = Editor::default();
        let mut probes = Vec::new();
        let units = symbol.pins.iter().map(|p| p.unit).max().ok_or("no units")?;
        for copy in 0..2 {
            let mut instance = None;
            for unit in 1..=units {
                let mut entry = placement(&item, unit, 1)?;
                if let Some(id) = instance {
                    select_package(&mut entry, id)?;
                }
                let state =
                    editor.place_model(&entry, Point::new(i32::from(unit) * 40, 20 + copy * 50))?;
                let part = state.parts.last().ok_or("unit missing")?;
                let id = package(part)?;
                assert_eq!(*instance.get_or_insert(id), id);
                for (n, from) in part.pin_places() {
                    let to = Point::new(from.x, from.y + 3);
                    editor.edit(Edit::Wire { from, to })?;
                    probes.push((id, n.to_owned(), to));
                }
            }
        }
        let doc = saved(&mut editor, &path)?;
        let nets = netlist::nets(&doc);
        assert_eq!(
            nets.len(),
            probes.len() - 2 * expected.len(),
            "{}",
            item.name
        );
        for (id, n, point) in &probes {
            let net = netlist::net_at(&doc, *point).ok_or("missing wired divider")?;
            let count = if expected.contains(&n.as_str()) { 2 } else { 1 };
            assert_eq!(net.pins.len(), count, "{} pad {n}", item.name);
            for (other, pad, site) in &probes {
                assert_eq!(
                    net.holds(*site),
                    id == other && n == pad,
                    "{} pad {n}",
                    item.name
                );
            }
        }
        let nodes = rules_check::schematic_of(&doc).connectivity_source;
        assert_eq!(nodes.len(), nets.len());
        assert!(nodes.iter().all(|node| node.pins.len() == 1));
        totals.0 += 1;
        totals.1 += expected.len();
    }
    assert_eq!(totals, (28, 32));
    Ok(())
}

#[test]
fn cern_resistor_taps_survive_partial_wiring_paste_and_undo() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("chain.tsm");
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Resistors.kicad_sym");
    let items = files::load(&file, None)?;
    let item = items
        .iter()
        .find(|i| i.name == "RN_CADDOCK_1776-C6815_a")
        .ok_or("missing divider")?;
    let mut e = Editor::default();
    let state = e.place_model(&placement(item, 2, 1)?, Point::new(80, 40))?;
    let id = package(&state.parts[0])?;
    let from = at(&state.parts[0], "2")?;
    e.edit(Edit::Wire {
        from,
        to: Point::new(from.x - 3, from.y),
    })?;
    assert_eq!(netlist::nets(&saved(&mut e, &path)?)[0].pins.len(), 1);
    let mut unit = placement(item, 1, 1)?;
    select_package(&mut unit, id)?;
    let state = e.place_model(&unit, Point::new(30, 40))?;
    let tap = at(&state.parts[1], "2")?;
    let doc = saved(&mut e, &path)?;
    assert!(netlist::net_at(&doc, from).ok_or("lost tap")?.holds(tap));
    let bytes = std::fs::read(&path).map_err(|why| why.to_string())?;
    let mut record: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|why| why.to_string())?;
    assert_eq!(record["version"], 42);
    record["version"] = 41.into();
    assert!(tiara_core::macro_file::decode(record.to_string().as_bytes()).is_err());
    let mut sheet = Sheet::holding(doc);
    sheet.select_all();
    sheet.capture_selection().map_err(|why| why.to_string())?;
    sheet.paste_selection_checked(Point::new(0, 100))?;
    let pasted = sheet.document();
    assert!(library_symbol::valid(pasted));
    assert_ne!(package(&pasted.parts()[2])?, id);
    assert_eq!(package(&pasted.parts()[2])?, package(&pasted.parts()[3])?);
    assert_eq!(netlist::nets(pasted).len(), 2);
    sheet.undo();
    assert_eq!(netlist::nets(sheet.document()).len(), 1);
    Ok(())
}

#[test]
fn cern_resistor_networks_preserve_pads_and_internal_contacts() -> Result<(), String> {
    use super::super::wiring::{probe_groups, verify_wired_styles};
    let f = Fixture::new()?;
    let path = f.0.join("resistor.tsm");
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Resistors.kicad_sym");
    let items = files::load(&file, None)?;
    assert_eq!(items.len(), 100);
    let mut alternatives = 0;
    for item in &items {
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(item.name.clone());
        };
        if symbol.body_styles.len() == 2 {
            verify_wired_styles(item, 1, &path)?;
            alternatives += 1;
            continue;
        }
        let groups: &[&[&str]] = match item.name.as_str() {
            "RN Div CADDOCK_HVD5" => &[&["1", "2", "3"], &["4", "5"]],
            "RN_PANASONIC_EXBE" | "RN_PANASONIC_EXBE_a" => &[&["1", "6"]],
            _ => &[],
        };
        for unit in 1..=symbol.pins.iter().map(|p| p.unit).max().unwrap_or_default() {
            let (_, drawing) = probe_groups(item, unit, 1, &[], &path, groups)
                .map_err(|why| format!("{} section {unit} {why}", item.name))?;
            assert!(
                drawing
                    .pins
                    .iter()
                    .all(|p| p.electrical == "passive" && !p.hidden)
            );
            assert!(drawing.supplies.is_empty());
        }
    }
    assert_eq!(alternatives, 4);
    Ok(())
}

#[test]
fn cern_resistor_shared_bus_reaches_each_section_from_one_wire() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("bus.tsm");
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Resistors.kicad_sym");
    let items = files::load(&file, None)?;
    let mut checked = 0;
    for item in items {
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(item.name);
        };
        let pads: &[&str] = match item.name.as_str() {
            "RN_PANASONIC_EXBE_a" => &["1", "6"],
            "RN DIL16_15xR_Bussed_2%" => &["16"],
            n if n.contains("Bussed") => &["1"],
            n if n.ends_with("+EP") => &["9"],
            _ => continue,
        };
        let units = symbol
            .pins
            .iter()
            .map(|p| p.unit)
            .max()
            .ok_or("no sections")?;
        let mut editor = Editor::default();
        let mut instance = None;
        for unit in (1..=units).rev() {
            let mut entry = placement(&item, unit, 1)?;
            if let Some(id) = instance {
                select_package(&mut entry, id)?;
            }
            let state = editor.place_model(&entry, Point::new(30 * i32::from(unit), 40))?;
            let part = state.parts.last().ok_or("section missing")?;
            if instance.is_none() {
                instance = Some(package(part)?);
                let from = at(part, pads[0])?;
                editor.edit(Edit::Wire {
                    from,
                    to: Point::new(from.x, from.y + 2),
                })?;
            }
        }
        let doc = saved(&mut editor, &path)?;
        let nets = netlist::nets(&doc);
        assert_eq!(nets.len(), 1, "{}", item.name);
        let net = &nets[0];
        assert_eq!(
            net.pins.len(),
            usize::from(units) * pads.len(),
            "{}",
            item.name
        );
        for part in doc.parts() {
            for pad in pads {
                assert!(net.pins.contains(&(part.id, (*pad).to_owned())));
            }
        }
        let nodes = rules_check::schematic_of(&doc).connectivity_source;
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].pins.len(), 1, "{}", item.name);
        checked += 1;
    }
    assert_eq!(checked, 12);
    Ok(())
}
