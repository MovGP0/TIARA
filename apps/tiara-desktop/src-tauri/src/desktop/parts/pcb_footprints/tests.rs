use super::*;
use crate::desktop::parts::tests::fpl::example;
use std::fs;

type Test = Result<(), Box<dyn std::error::Error>>;

#[test]
fn selected_module_retains_only_fabrication_and_silk_and_clears_on_fpl_switch() -> Test {
    let temp = tempfile::tempdir()?;
    let store = Store::new(temp.path().join("db"));
    // Match the native picker, including the verbatim path prefix on Windows.
    let folder = temp.path().canonicalize()?.join("Sockets.pretty");
    fs::create_dir(&folder)?;
    let path = folder.join("Pair.kicad_mod");
    let module = br#"(footprint "Pair" (layer "F.Cu")
        (fp_circle (center 0 0) (end 1 0) (width 0.1) (layer "B.Fab"))
        (fp_line (start 0 -2) (end 0 2) (width 0.3) (layer "B.SilkS"))
        (fp_rect (start -2 -1) (end 2 1) (width 0.2) (layer "B.CrtYd"))
        (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu"))
        (pad "2" smd rect (at 2 0) (size 1 1) (layers "F.Cu")))"#;
    fs::write(&path, module)?;
    store.import(&folder, None)?;
    let file = temp.path().join("Parts.FpL");
    example(&file)?;
    store.import(&file, None)?;
    let mut rows = resolve(
        &board(&["Sockets:Pair", "Pair"]),
        std::iter::empty(),
        &store,
    )?;
    let ink = rows["Sockets:Pair"].graphics().to_vec();
    assert_eq!(ink.len(), 2);
    assert_eq!(
        (ink[0].layer.as_str(), ink[1].layer.as_str()),
        ("B.Fab", "B.SilkS")
    );
    let pair = rows.get_mut("Pair").ok_or("no assignment")?;
    assert!(pair.source().is_some() && pair.graphics().is_empty());
    pair.use_module(Module::read(module)?, &path);
    assert_eq!(pair.graphics(), ink);
    assert!(pair.source().is_none());
    pair.select(0)?;
    assert!(pair.source().is_some() && pair.graphics().is_empty());
    Ok(())
}

fn board(names: &[&str]) -> Board {
    let parts = names
        .iter()
        .enumerate()
        .map(|(i, name)| Component {
            reference: format!("R{i}"),
            value: "1k".into(),
            footprint: (*name).into(),
            pads: vec!["1".into(), "2".into()],
        })
        .collect();
    Board {
        parts,
        nets: Vec::new(),
    }
}

#[test]
fn session_records_do_not_shadow_kicad_or_resolve_ambiguous_names() -> Test {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("Parts.FpL");
    example(&file)?;
    let store = Store::new(dir.path().join("db"));
    store.import(&file, None)?;
    let mut board = board(&[
        "DIP",
        "Pair",
        "Broken",
        "Logo",
        "Parts:Pair",
        "parts.fpl:pair",
        "Missing.fpl:Pair",
    ]);
    let mut rows = resolve(&board, std::iter::empty(), &store)?;
    let dip = rows.get_mut("DIP").ok_or("missing DIP")?;
    assert!(dip.issue().is_some_and(|s| s.contains("Multiple")));
    assert!(dip.footprint().is_err());
    assert!(dip.select(1).is_err()); // unsupported back-only land
    dip.select(0)?;
    assert_eq!(dip.source().ok_or("missing identity")?.record, 0);
    for name in ["Broken", "Logo", "Parts:Pair", "Missing.fpl:Pair"] {
        assert!(rows[name].footprint().is_err());
        assert!(rows[name].choices().is_empty());
    }
    for name in ["Pair", "parts.fpl:pair"] {
        let source = rows[name].source().ok_or("missing session record")?;
        assert_eq!(label(source), "Session · Parts.FpL · record 10");
    }
    board.parts[1].pads[1] = "3".into();
    let rows = resolve(&board, std::iter::once(("catalog", dir.path())), &store)?;
    assert!(rows["Pair"].footprint().is_err());
    assert!(rows["Pair"].choices().is_empty());
    assert!(rows["parts.fpl:pair"].choices().is_empty());
    assert_eq!(
        rows["parts.fpl:pair"]
            .source()
            .ok_or("missing catalog")?
            .origin,
        "catalog"
    );
    Ok(())
}

#[test]
fn failed_installation_scan_requires_an_explicit_choice_without_hiding_other_libraries() -> Test {
    let temp = tempfile::tempdir()?;
    let (home, catalog) = (temp.path().join("home"), temp.path().join("catalog"));
    fs::create_dir(&home)?;
    fs::create_dir(&catalog)?;
    fs::write(home.join("Invalid.FPL"), b"invalid")?;
    example(&catalog.join("Custom.fpl"))?;
    let store = Store::new(temp.path().join("db"));
    let roots = [
        ("installation", home.as_path()),
        ("catalog", catalog.as_path()),
    ];
    let mut rows = resolve(
        &board(&["Pair", "Custom.fpl:Pair"]),
        roots.into_iter(),
        &store,
    )?;
    assert!(rows["Custom.fpl:Pair"].footprint().is_ok());
    let pair = rows.get_mut("Pair").ok_or("missing Pair")?;
    assert!(pair.issue().is_some_and(|s| s.contains("Invalid.FPL")));
    assert!(pair.footprint().is_err());
    pair.select(0)?;
    assert!(pair.footprint().is_ok());
    assert!(pair.select(999).is_err());
    assert!(pair.footprint().is_ok());
    Ok(())
}
