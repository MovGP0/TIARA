use super::cern::{check, find, library};
use super::wiring::{probe_unit, verify_bonded_styles, verify_wired_styles};
use super::{Asset, Fixture, Item, files};
use std::fmt::Write as _;
use tiara_parts::{PadCheck, drawing::Geometry};

// Synthetic copper, deliberately independent of the pins in the imported drawing.
fn compare(item: &Item, pads: &[&str]) -> Result<PadCheck, String> {
    let fixture = Fixture::new()?;
    let mut contents = String::from(r#"(footprint "Probe" (layer "F.Cu")"#);
    for (index, pad) in pads.iter().enumerate() {
        write!(
            contents,
            r#"(pad "{pad}" smd rect (at 0 {index}) (size 1 1) (layers "F.Cu"))"#
        )
        .map_err(|why| why.to_string())?;
    }
    contents.push(')');
    let file = "Sockets.pretty/Probe.kicad_mod";
    fixture.write(file, &contents)?;
    let items = files::load(&fixture.0.join(file), None)?;
    let Asset::Footprint(fp) = &items[0].asset else {
        return Err("Missing test package".into());
    };
    let Asset::Symbol(component) = &item.asset else {
        return Err(item.name.clone());
    };
    Ok(component.check_pads(fp))
}

#[test]
fn reed_contacts_wire_only_on_the_switch_unit() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("reed.tsm");
    let items = library("Relays")?;
    for (name, contact) in [
        ("REL_PICKERING_63-1-A", "NO"),
        ("REL_PICKERING_63-1-B", "NC"),
    ] {
        let item = find(&items, name)?;
        let coil = verify_wired_styles(item, 1, &path)?;
        assert_eq!(coil.pins.len(), 2);
        let polarized = contact == "NC";
        check(
            &coil,
            "1",
            if polarized { "COIL+" } else { "COIL" },
            "passive",
        )?;
        check(
            &coil,
            "2",
            if polarized { "COIL-" } else { "COIL" },
            "passive",
        )?;
        let switch = verify_wired_styles(item, 2, &path)?;
        assert_eq!(switch.pins.len(), 2);
        check(&switch, "4", "C", "passive")?;
        check(&switch, "6", contact, "passive")?;
        let result = compare(item, &["1", "2"])?;
        assert_eq!(result.external_pins, ["4", "6"]);
        assert_eq!(result.mapping.ok_or("Missing coil mapping")?.len(), 2);
        assert!(compare(item, &["1", "2", "4"])?.mapping.is_none());
        assert_eq!(compare(item, &["1"])?.missing, ["2"]);
    }
    let meder = find(&items, "REL_MEDER_MRE05-1A79-BV043")?;
    let coil = verify_wired_styles(meder, 1, &path)?;
    assert_eq!(coil.pins.len(), 2);
    let switch = verify_wired_styles(meder, 2, &path)?;
    check(&switch, "2", "SHIELD", "passive")?;
    check(&switch, "4", "C", "passive")?;
    check(&switch, "6", "NO", "passive")?;
    // The exact BV043 mounting option still lacks a verified pin drawing.
    assert_eq!(compare(meder, &["1", "2", "3"])?.missing, ["4", "6"]);
    Ok(())
}

#[test]
fn finder_socket_rejects_repeated_break_contacts_in_place_of_make_contacts() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("finder.tsm");
    let items = library("Relays")?;
    let relay = find(&items, "REL_FINDER_46.52")?;
    let coil = verify_wired_styles(relay, 1, &path)?;
    for pad in ["A1", "A2"] {
        check(&coil, pad, "COIL", "passive")?;
    }
    for (unit, numbers) in [(2, ["11", "12", "14"]), (3, ["21", "22", "24"])] {
        let switch = verify_wired_styles(relay, unit, &path)?;
        assert_eq!(switch.pins.len(), 3);
        for (number, name) in numbers.into_iter().zip(["C", "NC", "NO"]) {
            check(&switch, number, name, "passive")?;
        }
    }
    let incorrect = compare(relay, &["A2", "11", "12", "12", "A1", "21", "22", "22"])?;
    assert_eq!(incorrect.missing, ["14", "24"]);
    assert!(incorrect.mapping.is_none());
    let corrected = compare(relay, &["A1", "12", "11", "14", "A2", "22", "21", "24"])?;
    assert_eq!(corrected.mapping.ok_or("Missing Finder lands")?.len(), 8);
    Ok(())
}

#[test]
fn isolated_de275_has_four_source_leads_and_a_single_drain() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Transistors")?;
    let device = find(&items, "DE275-102N06A")?;
    let source = &["1", "3", "4", "6"];
    let body = verify_bonded_styles(device, 1, &f.0.join("rf.tsm"), &[source])?;
    assert_eq!(body.pins.len(), 6);
    check(&body, "2", "G", "passive")?;
    check(&body, "5", "D", "passive")?;
    for pad in source {
        check(&body, pad, "S", "passive")?;
    }
    assert!(
        compare(device, &["1", "2", "3", "4", "5", "6"])?
            .mapping
            .is_some()
    );
    Ok(())
}

#[test]
fn sytx1_has_four_signal_terminals_and_two_copper_lands_on_six() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let device = find(&items, "XFMR_MINI-CIRCUITS_SYTX1-52HP-15W")?;
    let (_, body) = probe_unit(device, 1, 1, &[], &f.0.join("transformer.tsm"))?;
    assert_eq!(body.pins.len(), 8);
    for (pad, name) in [
        ("1", "PRI_DOT"),
        ("4", "PRI"),
        ("8", "SEC_DOT"),
        ("5", "SEC"),
    ] {
        check(&body, pad, name, "passive")?;
    }
    for pad in ["2", "3", "6", "7"] {
        check(&body, pad, "GND", "passive")?;
    }
    let dots: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match g.geometry {
            Geometry::Circle { center, .. } => Some(center),
            _ => None,
        })
        .collect();
    assert_eq!(dots.len(), 2);
    for pad in ["1", "8"] {
        let [x, y] = body.terminal(pad).ok_or("Missing dotted end")?.position_nm;
        assert!(
            dots.iter()
                .any(|dot| dot[1].abs_diff(y) < 1_000_000 && dot[0].abs_diff(x) < 6_350_000)
        );
    }
    let result = compare(device, &["1", "2", "3", "4", "5", "6", "6", "7", "8"])?;
    let lands = result.mapping.ok_or("Missing RF transformer pad")?;
    assert_eq!(lands.len(), 8);
    assert_eq!(
        lands
            .iter()
            .find(|p| p.number == "6")
            .ok_or("Missing return")?
            .indices,
        [5, 6]
    );
    Ok(())
}
