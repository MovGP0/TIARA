use super::*;

#[test]
fn filenames_win_over_unique_and_colliding_embedded_names() -> Result<(), String> {
    let f = Fixture::new()?;
    let mut db = Catalogue::default();
    for (stem, name) in [
        ("DMS-1_2", "DMS-1/2"),
        ("Alt", "DMS-1/2"),
        ("DMS-1", "DMS-1_2"),
    ] {
        f.write(
            &format!("Sockets.pretty/{stem}.kicad_mod"),
            &format!(r#"(footprint "{name}" (layer "F.Cu"))"#),
        )?;
    }
    let path = f.0.join("Sockets.pretty");
    let load = |stem: &str| files::load(&path.join(format!("{stem}.kicad_mod")), None);
    db.add(load("DMS-1")?)?;
    assert_eq!(db.footprint("Sockets:DMS-1_2")?, 0);
    db.add(load("DMS-1_2")?)?;
    assert_eq!(db.footprint("Sockets:DMS-1_2")?, 1);
    assert_eq!(db.footprint("Sockets:DMS-1/2")?, 1);
    let mut bad = load("Alt")?;
    bad.extend(load("DMS-1_2")?);
    assert!(db.add(bad).is_err());
    assert_eq!(db.footprint("Sockets:DMS-1/2")?, 1);
    db.add(load("Alt")?)?;
    assert!(db.footprint("Sockets:DMS-1/2").is_err());
    assert_eq!(db.footprint("Sockets:Alt")?, 2);
    assert_eq!(db.find("dms-1/2", 1, true).rows[0].name, "Alt");
    for invalid in [
        "sockets:Alt",
        "Sockets:alt",
        "Lib:Alt",
        ":Alt",
        "Sockets:",
        "Sockets:Alt:1",
    ] {
        assert!(db.footprint(invalid).is_err());
    }
    Ok(())
}

#[test]
fn compare_whole_package_and_reserve_no_connects() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write(
        "Sockets.pretty/DIP.kicad_mod",
        r#"(footprint "Internal" (layer "F.Cu")
        (pad "1" thru_hole circle (at 0 0) (size 2 2) (drill 1) (layers "*.Cu"))
        (pad "3" np_thru_hole circle (at 0 2) (size 2 2) (drill 2) (layers "*.Cu"))
        (pad "1" smd rect (at 0 0) (size 1 1) (layers "B.Cu"))
        (pad "2" smd rect (at 0 1) (size 1 1) (layers "F.Cu"))
        (pad "4" smd rect (at 0 3) (size 1 1) (layers "F.Paste"))
        (pad "" smd rect (at 0 4) (size 1 1) (layers "F.Cu")))"#,
    )?;
    let mut db = Catalogue::default();
    let symbol = db.add(files::load(&f.0.join("chips.kicad_sym"), None)?)?;
    assert!(db.detail(symbol)?.footprint_issue.is_some());
    let package = db.add(files::load(&f.0.join("Sockets.pretty"), None)?)?;
    assert_eq!(db.find("", 0, true).total, 1);
    assert_eq!(db.find("", 0, true).rows[0].id, package);
    assert!(db.compare(package, symbol).is_err());
    assert!(db.compare(symbol, symbol).is_err());
    assert!(db.compare(symbol, 999).is_err());
    let linked = db
        .detail(symbol)?
        .footprint_check
        .ok_or("No linked footprint")?;
    assert_eq!(linked.name, "DIP");
    assert_eq!(linked.check, db.compare(symbol, package)?.check);
    let Asset::Symbol(mut c) = db.detail(symbol)?.asset else {
        return Err("Expected symbol".into());
    };
    let Asset::Footprint(mut fp) = db.detail(package)?.asset else {
        return Err("Expected footprint".into());
    };
    c.pins[1].unit = 2;
    c.pins[1].hidden = true;
    c.pins[1].electrical = "no_connect".into();
    let mut alt = c.pins[0].clone();
    alt.style = 2;
    c.pins.push(alt.clone());
    alt.unit = 2;
    c.pins.push(alt);
    let check = c.check_pads(&fp);
    assert_eq!(check.pin_numbers, 2);
    assert_eq!(check.unnumbered_copper, 1);
    assert_eq!(check.non_copper, BTreeSet::from(["3".into(), "4".into()]));
    let mapping = check.mapping.ok_or("Missing complete pairing")?;
    assert_eq!(mapping[0].indices, [0, 2]);
    assert!(!mapping[0].reserved);
    assert!(mapping[1].reserved);
    c.pins[1].electrical = "free".into();
    let free = c.check_pads(&fp).mapping.ok_or("Lost free pad")?;
    assert_eq!(free[1].indices, mapping[1].indices);
    assert!(!free[1].reserved);
    c.pins[1].electrical = "no_connect".into();
    c.pins[2].style = 0;
    assert_eq!(c.check_pads(&fp).ambiguous, ["1"]);
    c.pins[2].style = 2;
    c.pins[2].unit = 0;
    assert_eq!(c.check_pads(&fp).ambiguous, ["1"]);
    c.pins.truncate(2);
    fp.pads[3].number = "02".into();
    let check = c.check_pads(&fp);
    assert_eq!(check.missing, ["2"]);
    assert_eq!(check.extra, ["02"]);
    assert!(check.mapping.is_none());
    c.pins[1].number.clear();
    fp.pads[3].number.clear();
    assert_eq!(c.check_pads(&fp).unnumbered_pins, 1);
    assert!(c.check_pads(&fp).mapping.is_none());
    Ok(())
}

#[test]
fn external_contacts_must_be_explicit_and_unambiguous() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write(
        "Sockets.pretty/Two.kicad_mod",
        r#"(footprint "Two" (layer "F.Cu")
        (pad "1" thru_hole circle (at 0 0) (size 2 2) (drill 1) (layers "*.Cu")))"#,
    )?;
    let mut db = Catalogue::default();
    let symbol = db.add(files::load(&f.0.join("chips.kicad_sym"), None)?)?;
    let package = db.add(files::load(
        &f.0.join("Sockets.pretty/Two.kicad_mod"),
        None,
    )?)?;
    let Asset::Symbol(mut c) = db.detail(symbol)?.asset else {
        return Err("Expected symbol".into());
    };
    let Asset::Footprint(mut fp) = db.detail(package)?.asset else {
        return Err("Expected footprint".into());
    };
    c.pins[1].electrical = "passive".into();
    c.pins[1].hidden = false;
    assert_eq!(c.check_pads(&fp).missing, ["2"]);
    let declare = |value: &str| tiara_parts::Field {
        name: "TIARA_ExternalPins".into(),
        value: value.into(),
    };
    for value in ["", "2,", "2,2", "2,3", "02", "1,2"] {
        c.fields.push(declare(value));
        let check = c.check_pads(&fp);
        assert!(check.external_pin_error.is_some() && check.mapping.is_none());
        assert_eq!(check.missing, ["2"]);
        c.fields.pop();
    }
    c.fields.push(declare("2"));
    let check = c.check_pads(&fp);
    assert_eq!(check.external_pins, ["2"]);
    assert_eq!(check.mapping.ok_or("Missing coil land")?[0].number, "1");
    c.fields.push(declare("2"));
    assert!(c.check_pads(&fp).mapping.is_none());
    c.fields.pop();
    c.pins[1].hidden = true;
    assert!(c.check_pads(&fp).mapping.is_none());
    c.pins[1].hidden = false;
    c.pins[1].electrical = "no_connect".into();
    assert!(c.check_pads(&fp).mapping.is_none());
    c.pins[1].electrical = "passive".into();
    let mut conflict = fp.pads[0].clone();
    conflict.number = "2".into();
    fp.pads.push(conflict);
    let check = c.check_pads(&fp);
    assert!(check.mapping.is_none() && check.external_pin_error.is_some());
    Ok(())
}

#[test]
fn distar_corner_holes_cannot_map_the_display_header() -> Result<(), String> {
    use std::fmt::Write as _;
    let f = Fixture::new()?;
    let mut pads = String::new();
    for (id, x, y) in [
        (1, -46.5, -27.5),
        (2, 46.5, -27.5),
        (3, 46.5, 27.5),
        (4, -46.5, 27.5),
    ] {
        write!(
            pads,
            r#"(pad "{id}" thru_hole circle (at {x} {y}) (size 5 5) (drill 3.4) (layers "*.Cu"))"#
        )
        .map_err(|why| why.to_string())?;
    }
    f.write(
        "Sockets.pretty/Corners.kicad_mod",
        &format!(r#"(footprint "Corners" (layer "F.Cu"){pads})"#),
    )?;
    let mut db = Catalogue::default();
    let library = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/LEDs & Displays.kicad_sym");
    db.add(files::load(&library, None)?)?;
    let symbol = db.find("DS_DISTAR_DS-C2004A2-YFSDYE-NAA", 0, false).rows[0].id;
    assert!(db.detail(symbol)?.footprint_id.is_none());
    let package = db.add(files::load(
        &f.0.join("Sockets.pretty/Corners.kicad_mod"),
        None,
    )?)?;
    let check = db.compare(symbol, package)?.check;
    assert_eq!((check.pin_numbers, check.copper_numbers), (16, 4));
    assert_eq!(
        check.missing,
        (5..=16).map(|i| i.to_string()).collect::<Vec<_>>()
    );
    assert!(check.mapping.is_none());
    assert!(db.detail(symbol)?.footprint_id.is_none());
    Ok(())
}

/// The first drain land precedes the other pads, the rest follow them.
fn drain_footprint(lands: usize) -> Result<tiara_parts::Footprint, String> {
    use std::fmt::Write as _;
    let f = Fixture::new()?;
    let mut pads = String::new();
    let numbers = ["D", "1", "2", "3", "4"]
        .into_iter()
        .chain(std::iter::repeat_n("D", lands - 1));
    for (x, number) in numbers.enumerate() {
        write!(
            pads,
            r#"(pad "{number}" smd rect (at {x} 0) (size 0.5 0.5) (layers "F.Cu"))"#
        )
        .map_err(|why| why.to_string())?;
    }
    f.write(
        "Sockets.pretty/Drain.kicad_mod",
        &format!(r#"(footprint "Drain" (layer "F.Cu"){pads})"#),
    )?;
    let mut db = Catalogue::default();
    let package = db.add(files::load(
        &f.0.join("Sockets.pretty/Drain.kicad_mod"),
        None,
    )?)?;
    let Asset::Footprint(fp) = db.detail(package)?.asset else {
        return Err("Missing synthetic drain footprint".into());
    };
    Ok(fp)
}

#[test]
fn cern_power_mosfets_map_every_drain_land() -> Result<(), String> {
    let items = super::cern::library("Transistors")?;
    for (name, count) in [
        ("BSC014N03", 5),
        ("BSC032NE2LS", 5),
        ("BSC123N08", 5),
        ("BSZ105N04NS G", 5),
        ("SI7898DP", 5),
        ("SIRC16DP", 5),
        ("SQS481ENW", 7),
        ("Si7120ADN", 7),
    ] {
        let Asset::Symbol(c) = &super::cern::find(&items, name)?.asset else {
            return Err(name.into());
        };
        let fp = drain_footprint(count)?;
        assert_eq!(c.pins.iter().filter(|p| p.number == "D").count(), 4);
        let mapping = c.check_pads(&fp).mapping.ok_or(name)?;
        assert_eq!(mapping.len(), 5);
        let drain = mapping.iter().find(|g| g.number == "D").ok_or(name)?;
        assert_eq!(
            drain.indices,
            std::iter::once(0).chain(5..count + 4).collect::<Vec<_>>(),
            "{name}"
        );
        assert!(!drain.reserved);
    }
    Ok(())
}

#[test]
fn ambiguous_drain_sites_prevent_pairing() -> Result<(), String> {
    let items = super::cern::library("Transistors")?;
    let Asset::Symbol(original) = &super::cern::find(&items, "SIRC16DP")?.asset else {
        return Err("Missing transistor".into());
    };
    let fp = drain_footprint(5)?;
    let mut original = original.clone();
    original.pins.sort_by_key(|pin| pin.number != "D");
    let changes: [fn(&mut tiara_parts::Component); 15] = [
        |c| c.pins[4].hidden = true,
        |c| c.pins[4].position_nm = c.pins[1].position_nm,
        |c| c.artwork.graphics[0].unit = 2,
        |c| c.pins[1].hidden = true,
        |c| c.pins[1].position_nm = c.pins[3].position_nm,
        |c| c.pins[1].name = "S".into(),
        |c| c.pins[1].shape = "inverted".into(),
        |c| c.pins[1].electrical = "output".into(),
        |c| c.pins[4].unit = 2,
        |c| c.pins[1].style = 1,
        |c| {
            c.pins[1].functions.push(tiara_parts::PinFunction {
                name: "D".into(),
                electrical: "passive".into(),
                shape: "line".into(),
            });
        },
        |c| c.power = Some(tiara_parts::drawing::PowerScope::Global),
        |c| c.bonds.push(vec!["D".into(), "4".into()]),
        |c| c.package_bonds = vec![vec![(1, "D".into()), (2, "D".into())]],
        |c| {
            c.fields.push(tiara_parts::Field {
                name: "TIARA_ExternalPins".into(),
                value: "D".into(),
            });
        },
    ];
    for (index, change) in changes.iter().enumerate() {
        let mut c = original.clone();
        change(&mut c);
        let check = c.check_pads(&fp);
        assert!(check.mapping.is_none(), "case {index}");
        assert_eq!(check.ambiguous, ["D"], "case {index}");
    }
    let mut external = original;
    external.fields.push(tiara_parts::Field {
        name: "TIARA_ExternalPins".into(),
        value: "D".into(),
    });
    let mut no_drain = fp;
    no_drain.pads.retain(|p| p.number != "D");
    let check = external.check_pads(&no_drain);
    assert!(check.external_pin_error.is_none());
    assert_eq!(check.ambiguous, ["D"]);
    assert!(check.mapping.is_none());
    Ok(())
}
