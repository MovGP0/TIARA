use super::*;
use crate::desktop::parts::tests::fpl::example;
use std::fs;

type Test = Result<(), Box<dyn std::error::Error>>;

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
