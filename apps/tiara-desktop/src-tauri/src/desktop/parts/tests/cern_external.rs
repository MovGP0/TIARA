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

#[test]
fn vmo1200_wires_kelvin_source_separately_from_power_source() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("vmo1200.tsm");
    let items = library("Transistors")?;
    for name in ["VMO1200-01F", "VMO1200-01F_FLIP"] {
        let body = verify_wired_styles(find(&items, name)?, 1, &path)?;
        assert_eq!(body.pins.len(), 4);
        for (pad, contact) in [("2", "S"), ("3", "D"), ("4", "G"), ("5", "KS")] {
            check(&body, pad, contact, "passive")?;
        }
    }
    Ok(())
}

#[test]
fn vmo1200_mounting_lands_do_not_replace_external_contacts() -> Result<(), String> {
    let items = library("Transistors")?;
    let device = find(&items, "VMO1200-01F")?;
    let mut lands = vec!["EP", "MECH1", "MECH2", "MECH3", "MECH4"];
    let mounted = compare(device, &lands)?;
    assert_eq!(mounted.external_pins, ["2", "3", "4", "5"]);
    let groups = mounted.mapping.ok_or("Missing mounting lands")?;
    assert_eq!(groups.len(), 5);
    assert!(groups.iter().all(|land| land.reserved));
    lands.push("5");
    assert!(compare(device, &lands)?.mapping.is_none());
    Ok(())
}

#[test]
fn flipped_vmo1200_solders_only_the_power_contacts() -> Result<(), String> {
    let items = library("Transistors")?;
    let device = find(&items, "VMO1200-01F_FLIP")?;
    let mut lands = [["2"; 11], ["3"; 11]].concat();
    let soldered = compare(device, &lands)?;
    assert_eq!(soldered.external_pins, ["4", "5"]);
    let groups = soldered.mapping.ok_or("Missing power contacts")?;
    assert_eq!(groups.len(), 2);
    assert!(
        groups
            .iter()
            .all(|land| !land.reserved && land.indices.len() == 11)
    );
    assert_eq!(compare(device, &["2"; 11])?.missing, ["3"]);
    lands.push("5");
    assert!(compare(device, &lands)?.mapping.is_none());
    Ok(())
}

#[test]
fn mrfx035h_source_flange_stays_external_to_the_copper() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Transistors")?;
    let device = find(&items, "MRFX035H")?;
    let body = verify_wired_styles(device, 1, &f.0.join("mrfx035h.tsm"))?;
    assert_eq!(body.pins.len(), 3);
    for (pad, contact) in [("1", "D"), ("2", "G"), ("S", "S")] {
        check(&body, pad, contact, "passive")?;
    }
    let leads = compare(device, &["1", "2"])?;
    assert_eq!(leads.external_pins, ["S"]);
    assert_eq!(leads.mapping.ok_or("Missing lead mapping")?.len(), 2);
    let incomplete = compare(device, &["2"])?;
    assert_eq!(incomplete.missing, ["1"]);
    assert!(incomplete.mapping.is_none());
    assert!(compare(device, &["1", "2", "S"])?.mapping.is_none());
    Ok(())
}

#[test]
fn rf_gan_source_flanges_stay_external_to_the_copper() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Transistors")?;
    for (name, source) in [("GTVA126001EC", "S"), ("MAPC-A1102", "3"), ("QPD1016", "3")] {
        let device = find(&items, name)?;
        let body = verify_wired_styles(device, 1, &f.0.join(format!("{name}.tsm")))?;
        assert_eq!(body.pins.len(), 3, "{name}");
        for (pad, contact) in [("1", "G"), ("2", "D"), (source, "S")] {
            check(&body, pad, contact, "passive")?;
        }
        let leads = compare(device, &["1", "2"])?;
        assert_eq!(leads.external_pins, [source], "{name}");
        assert_eq!(leads.mapping.ok_or("Missing lead mapping")?.len(), 2);
        let incomplete = compare(device, &["2"])?;
        assert_eq!(incomplete.missing, ["1"], "{name}");
        assert!(incomplete.mapping.is_none(), "{name}");
        assert!(compare(device, &["1", "2", source])?.mapping.is_none());
        let pin = body.terminal(source).ok_or("Missing source")?;
        assert_eq!(pin.position_nm, [7_620_000, -5_080_000], "{name}");
        assert_eq!((pin.angle, pin.length_nm), (90, 3_302_000), "{name}");
        assert!(body.artwork.graphics.iter().any(|g| matches!(&g.geometry,
            Geometry::Polyline { points } if matches!(points.as_slice(),
                [[x, y], [tip, 0], [other, end]] if x == other && tip > x && *y == -*end && *y != 0
            )
        )), "{name} gate arrow");
    }
    Ok(())
}

#[test]
fn push_pull_rf_sources_wire_through_the_flange_only() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Transistors")?;
    for (name, terminals) in [
        ("BLF574", ["D1", "D2", "G1", "G2"]),
        ("MAPC-A1103", ["G1", "D1", "G2", "D2"]),
    ] {
        let device = find(&items, name)?;
        let body = verify_wired_styles(device, 1, &f.0.join(format!("{name}.tsm")))?;
        assert_eq!(body.pins.len(), 5);
        for (number, label) in ["1", "2", "3", "4"].into_iter().zip(terminals) {
            check(&body, number, label, "passive")?;
        }
        check(&body, "5", "S", "passive")?;
        let leads = compare(device, &["1", "2", "3", "4"])?;
        assert_eq!(leads.external_pins, ["5"]);
        assert_eq!(leads.mapping.ok_or("Missing gate/drain mapping")?.len(), 4);
        assert!(
            compare(device, &["1", "2", "3", "4", "5"])?
                .mapping
                .is_none()
        );
        assert_eq!(compare(device, &["1", "2", "4"])?.missing, ["3"]);
    }
    Ok(())
}

#[test]
fn vcm_terminals_distinguish_mounting_lands_from_external_tabs() -> Result<(), String> {
    let items = library("Inductors & Transformers")?;
    let tabs = find(&items, "Transformer 1xPrim 1xSec NO PIN")?;
    let check = compare(tabs, &[])?;
    assert_eq!(check.external_pins, ["P1", "P2", "S1", "S2"]);
    assert!(check.missing.is_empty() && check.mapping.is_none());
    assert!(compare(tabs, &["P1"])?.external_pin_error.is_some());
    let mounted = find(&items, "Transformer 1xPrim 1xSec VCM36")?;
    let lands = ["1", "2", "3", "4", "MECH", "MECH", "MECH", "MECH"];
    let groups = compare(mounted, &lands)?
        .mapping
        .ok_or("missing mounting lands")?;
    assert_eq!(groups.len(), 5);
    let mech = groups
        .iter()
        .find(|g| g.reserved)
        .ok_or("missing reserved group")?;
    assert_eq!(mech.number, "MECH");
    assert_eq!(mech.indices, [4, 5, 6, 7]);
    let plain = find(&items, "Transformer 1xPrim 1xSec Type1")?;
    assert!(compare(plain, &lands)?.mapping.is_none());
    Ok(())
}

#[test]
fn mounting_pads_are_reserved_only_on_matching_inductor_variants() -> Result<(), String> {
    let items = library("Inductors & Transformers")?;
    let plain = find(&items, "Inductor With Magnetic core")?;
    let terminals = ["1", "2"];
    let pair = ["1", "2", "3", "4"];
    let centre = ["1", "2", "3"];
    let supports = ["1", "2", "MECH", "MECH", "MECH", "MECH"];
    assert!(compare(plain, &terminals)?.mapping.is_some());
    for (name, pads, unused) in [
        ("Inductor With Magnetic core SRU", pair.as_slice(), 2),
        ("Inductor With Magnetic core WE-TPC", pair.as_slice(), 2),
        ("Inductor With Magnetic core 11x0", centre.as_slice(), 1),
        (
            "Inductor With Magnetic core AGP2923",
            supports.as_slice(),
            1,
        ),
    ] {
        let variant = find(&items, name)?;
        assert!(compare(variant, &terminals)?.mapping.is_none());
        assert!(compare(plain, pads)?.mapping.is_none());
        let mapping = compare(variant, pads)?
            .mapping
            .ok_or("lost mounting site")?;
        assert_eq!(mapping.len(), 2 + unused);
        assert_eq!(mapping.iter().filter(|g| g.reserved).count(), unused);
        for (index, pad) in pads.iter().enumerate() {
            let group = mapping
                .iter()
                .find(|g| g.indices.contains(&index))
                .ok_or("lost copper")?;
            assert_eq!(group.number, *pad);
            assert_eq!(group.reserved, index >= 2);
        }
    }
    Ok(())
}

#[test]
fn cable_transformer_free_leads_never_claim_board_copper() -> Result<(), String> {
    let items = library("Inductors & Transformers")?;
    let wired = find(&items, "XFMR_EDA-03141-V2-0_misc1_a")?;
    let seated = find(&items, "XFMR_EDA-03141-V2-0_misc1")?;
    let primary = ["1", "2"];
    let all = ["1", "2", "3", "4"];
    let check = compare(wired, &primary)?;
    assert_eq!(check.external_pins, ["S1", "S2"]);
    assert_eq!(check.mapping.ok_or("lost primary pads")?.len(), 2);
    assert!(
        compare(wired, &["1", "2", "S1"])?
            .external_pin_error
            .is_some()
    );
    assert!(compare(wired, &all)?.mapping.is_none());
    assert_eq!(compare(seated, &primary)?.missing, ["3", "4"]);
    assert_eq!(
        compare(seated, &all)?
            .mapping
            .ok_or("lost cable pads")?
            .len(),
        4
    );
    Ok(())
}

#[test]
fn winding_leads_are_not_bobbin_or_mounting_sites() -> Result<(), String> {
    let items = library("Inductors & Transformers")?;
    for (name, expected) in [
        (
            "XFMR_TALEMA_308-752",
            &["P1", "P2", "S1", "S2", "S3", "S4", "S5", "S6"][..],
        ),
        (
            "XFMR_TALEMA_308863",
            &["P1", "P2", "S1", "S2", "S3", "S4"][..],
        ),
        (
            "XFMR_COMATEC_TTR/0041.385/CRN/01",
            &["P1", "P2", "S1", "S2", "S3", "S4", "S5", "S6"][..],
        ),
        ("IND_EDA-01905-V1-0_misc3", &["L1", "L2"][..]),
        ("XFMR_EDA-01905-V1-0_misc4", &["P1", "P2", "S1", "S2"][..]),
        (
            "XFMR_EDA-02116_misc1",
            &["BLUE", "CATHODE", "GATE", "SCREEN", "WHITE"][..],
        ),
    ] {
        let item = find(&items, name)?;
        let result = compare(item, &["1"])?;
        assert_eq!(result.external_pins, expected);
        assert!(result.external_pin_error.is_none());
        assert!(compare(item, &[expected[0]])?.external_pin_error.is_some());
    }
    Ok(())
}

#[test]
fn guenther_top_contacts_have_wires_but_no_board_lands() -> Result<(), String> {
    let items = library("Relays")?;
    let item = find(&items, "REL_GUENTHER_3390.1272.126")?;
    let result = compare(item, &["1", "2", "3", "4"])?;
    assert_eq!(result.external_pins, ["5", "6"]);
    assert_eq!(result.mapping.ok_or("missing board contacts")?.len(), 4);
    assert_eq!(compare(item, &["1", "2", "3"])?.missing, ["4"]);
    for extra in ["5", "6"] {
        assert!(
            compare(item, &["1", "2", "3", "4", extra])?
                .mapping
                .is_none()
        );
    }
    let celduc = find(&items, "REL_CELDUC_D31Ax100")?;
    assert_eq!(
        compare(celduc, &["1", "2", "6", "7", "8", "9", "13", "14"])?
            .mapping
            .ok_or("missing DIP sites")?
            .len(),
        8
    );
    Ok(())
}

#[test]
fn meder_axial_contacts_and_support_sites_map_to_different_domains() -> Result<(), String> {
    let items = library("Relays")?;
    for name in ["REL_MEDER_HI05-1A66", "REL_MEDER_HI05-1A75"] {
        let item = find(&items, name)?;
        let result = compare(item, &["3", "4", "5", "6"])?;
        assert_eq!(result.external_pins, ["1", "2"]);
        assert_eq!(result.mapping.ok_or("missing HI sites")?.len(), 4);
        assert_eq!(compare(item, &["3", "5"])?.missing, ["4", "6"]);
        for extra in ["1", "2"] {
            assert!(
                compare(item, &["3", "4", "5", "6", extra])?
                    .mapping
                    .is_none()
            );
        }
    }
    for name in ["CRF-1A", "CRR3-1AS", "CRR03-1AS", "CRR05-1AS"] {
        let item = find(&items, &format!("REL_MEDER_{name}"))?;
        let mapping = compare(item, &["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"])?;
        assert_eq!(mapping.mapping.ok_or("missing CRF or CRR sites")?.len(), 10);
        assert!(mapping.external_pins.is_empty());
    }
    Ok(())
}

#[test]
fn az2150_form_a_needs_a_four_site_footprint() -> Result<(), String> {
    let items = library("Relays")?;
    let item = find(&items, "REL_ZETTLER_AZ2150-1A")?;
    let sites = compare(item, &["1", "2", "4", "5"])?;
    assert_eq!(sites.mapping.ok_or("missing Form A sites")?.len(), 4);
    // Pad 3 belongs to the break contact on the changeover version only.
    let shared = compare(item, &["1", "2", "3", "4", "5"])?;
    assert_eq!(shared.extra, ["3"]);
    assert!(shared.mapping.is_none());
    Ok(())
}
