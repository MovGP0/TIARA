use super::*;
use std::fmt::Write as _;

#[test]
fn filters_resolve_session_and_saved_symbols_without_changing_assignments() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write(
        "filters.kicad_sym",
        r#"(kicad_symbol_lib(version 20241209)
        (symbol "Filtered" (property "Footprint" "Sockets:DIP")
         (property "ki_fp_filters" "Sockets:SOT?23 SOIC-*"))
        (symbol "Any"))"#,
    )?;
    let path = f.0.join("filters.kicad_sym");
    let store = Store::new(f.0.join("symbols-v1"));
    let session = store.get()?.add(files::load(&path, None)?)?;
    store.import(&path, Some(("Saved", Kind::Symbol)))?;
    let saved = store.find("Filtered", 0, false, true, Some("Saved"))?.rows[0].id;
    let folder = f.0.join("Sockets.pretty");
    for (file, name) in [
        ("SOT-23", "Alias"),
        ("Internal", "SOT23"),
        ("SOIC-8", "SOIC-8"),
    ] {
        f.write(
            &format!("Sockets.pretty/{file}.kicad_mod"),
            &format!(r#"(footprint "{name}" (layer "F.Cu"))"#),
        )?;
    }
    store.import(&folder, None)?;
    fs::create_dir(f.0.join("Other.pretty")).map_err(|why| why.to_string())?;
    f.write(
        "Other.pretty/SOT-23.kicad_mod",
        r#"(footprint "SOT-23" (layer "F.Cu"))"#,
    )?;
    store.import(&f.0.join("Other.pretty"), None)?;
    for id in [session, saved] {
        let linked = store.detail(id)?.footprint_id.ok_or("Missing assignment")?;
        let results = store.filtered_footprints("", 0, id)?;
        assert_eq!(results.total, 3);
        assert!(
            results
                .rows
                .iter()
                .all(|r| r.library == "Sockets" && r.id != linked)
        );
        assert_eq!(store.filtered_footprints("sockets sot", 0, id)?.total, 2);
        let alias = store.filtered_footprints("internal", 0, id)?;
        assert_eq!(alias.total, 1);
        assert_eq!(store.compare(id, alias.rows[0].id)?.name, "Internal");
        assert_eq!(store.detail(id)?.footprint_id, Some(linked));
        assert!(store.filtered_footprints("", 0, linked).is_err());
    }
    assert_eq!(store.filtered_footprints("", 0, session + 1)?.total, 5);
    assert_eq!(store.find("", 0, true, false, None)?.total, 5);
    assert!(store.filtered_footprints("", 0, usize::MAX).is_err());
    Ok(())
}

#[test]
fn candidate_totals_and_offsets_exclude_nonmatches_and_unavailable_records() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write(
        "bank.kicad_sym",
        r#"(kicad_symbol_lib(version 20241209)
        (symbol "Bank" (property "ki_fp_filters" "SW?DIP?SPSTx01?*?P2.54mm*")))"#,
    )?;
    let store = Store::new(f.0.join("symbols-v1"));
    let symbol = store.import(&f.0.join("bank.kicad_sym"), None)?;
    let templates = files::load(&f.0.join("Sockets.pretty"), None)?;
    let mut items = Vec::new();
    for index in 0..=PAGE_SIZE {
        for size in ["10", "01"] {
            let mut item = templates[0].clone();
            item.name = format!("SW_DIP_SPSTx{size}_{index}_P2.54mm");
            item.search = item.name.to_lowercase();
            items.push(item);
        }
    }
    let mut missing = items[1].clone();
    missing.record = Some(42);
    missing.asset = Asset::UnavailableFootprint(UnavailableFootprint {
        name: missing.name.clone(),
        description: String::new(),
        tags: String::new(),
        pad_count: 2,
        reason: "Catalogue only".into(),
    });
    items.insert(0, missing);
    store.get()?.add(items)?;
    let first = store.filtered_footprints("dip", 0, symbol)?;
    assert_eq!(first.total, PAGE_SIZE + 1);
    assert_eq!(first.rows.len(), PAGE_SIZE);
    assert!(
        first
            .rows
            .iter()
            .all(|row| row.name.contains("SPSTx01_") && !row.unavailable)
    );
    let next = store.filtered_footprints("dip", PAGE_SIZE, symbol)?;
    assert_eq!(next.total, first.total);
    assert_eq!(next.rows.len(), 1);
    assert_eq!(
        next.rows[0].name,
        format!("SW_DIP_SPSTx01_{PAGE_SIZE}_P2.54mm")
    );
    assert_eq!(store.filtered_footprints("x10", 0, symbol)?.total, 0);
    Ok(())
}

#[test]
fn matching_relay_names_still_require_a_complete_pad_mapping() -> Result<(), String> {
    let f = Fixture::new()?;
    let store = Store::new(f.0.join("symbols-v1"));
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Relay.kicad_sym");
    let items = files::load(&file, None)?;
    let single = cern::find(&items, "Relay_DPST_Latching_1coil")?;
    let double = cern::find(&items, "Relay_DPST_Latching_2coil")?;
    let id = store.get()?.add(vec![single.clone(), double.clone()])?;
    let mut pads = String::new();
    for (i, number) in ["13", "14", "23", "24", "A1", "A2"].into_iter().enumerate() {
        write!(
            pads,
            r#"(pad "{number}" smd rect (at {i} 0) (size 1 1) (layers "F.Cu"))"#
        )
        .map_err(|why| why.to_string())?;
    }
    for name in ["Relay_DPST_Demo", "Relay_DPDT_Other"] {
        f.write(
            &format!("Sockets.pretty/{name}.kicad_mod"),
            &format!(r#"(footprint "{name}" (layer "F.Cu") {pads})"#),
        )?;
    }
    store.import(&f.0.join("Sockets.pretty"), None)?;
    let hits = store.filtered_footprints("", 0, id + 1)?;
    assert_eq!(hits.total, 1);
    let package = &hits.rows[0];
    assert_eq!(package.name, "Relay_DPST_Demo");
    assert!(store.compare(id, package.id)?.check.mapping.is_some());
    let check = store.compare(id + 1, package.id)?.check;
    assert!(check.mapping.is_none());
    assert_eq!(check.missing, ["B1", "B2"]);
    Ok(())
}
