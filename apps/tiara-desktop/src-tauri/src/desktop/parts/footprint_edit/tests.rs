use super::*;
use std::fs;
use std::process::Command;

mod origin;

pub(super) const BOARD: &str = include_str!(concat!(
    env!("TIARA_TEST_FIXTURES"),
    "/KiCadEdit/Placement.kicad_pcb"
));
pub(super) const SENSOR: &str = include_str!(concat!(
    env!("TIARA_TEST_FIXTURES"),
    "/KiCadEdit/Sensor.kicad_mod"
));
type Test<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

pub(super) fn change(source: &Source, start: &str, before: &str, after: &str) -> Test<Change> {
    let found = edit::records(source.text(), source.board())?
        .into_iter()
        .find(|r| r.text.starts_with(start))
        .ok_or_else(|| format!("Missing record {start}"))?;
    assert!(found.text.contains(before));
    Ok(Change {
        index: Some(found.index),
        text: found.text.replacen(before, after, 1),
    })
}

fn revise(store: &Store, id: usize, revision: usize, changes: &[Change]) -> Test {
    let original = store.get()?.source_for_edit(id)?.clone();
    let (source, parsed, _) = original.replacement(revision, changes, None, &[])?;
    assert_eq!(store.get()?.apply_footprint(id, source, parsed)?, id);
    Ok(())
}

#[test]
fn edits_custom_pads_drills_text_keepouts_and_groups_without_replacing_source() -> Test {
    let dir = tempfile::tempdir()?;
    let folder = dir.path().join("Original.pretty");
    fs::create_dir(&folder)?;
    let path = folder.join("Sensor.kicad_mod");
    fs::write(&path, SENSOR)?;
    let store = Store::new(dir.path().join("db"));
    let id = store.import(&folder.canonicalize()?, None)?;
    let detail = store.detail(id)?;
    assert!(detail.editable_footprint && !detail.board_footprint);
    let source = store.get()?.source_for_edit(id)?.clone();
    let changes = [
        change(&source, "(pad \"1\"", "(xy 1 1)", "(xy 1.4 1)")?,
        change(
            &source,
            "(pad \"\"",
            "(drill oval 0.6 1.2)",
            "(drill oval 0.5 1.1)",
        )?,
        change(&source, "(solder_mask_margin", "0.06", "0.09")?,
        change(&source, "(solder_paste_margin", "-0.02", "-0.04")?,
        change(&source, "(fp_text", "TOP", "PROBE")?,
        change(&source, "(group", "Legend", "Front legend")?,
        change(&source, "(zone", "(xy 4 1.75)", "(xy 5 1.75)")?,
        change(&source, "(descr", "Two-terminal sensor", "Thermocouple")?,
    ];
    let (snapshot, _, geometry) = source.replacement(0, &changes, None, &[])?;
    let preview = serde_json::to_value(geometry)?;
    assert_eq!(preview["groups"][0]["name"], "Front legend");
    assert_eq!(preview["pads"][0]["mask"], 0.1);
    assert_eq!(preview["pads"][1]["mask"], 0.09);
    assert_eq!(store.get()?.source_for_edit(id)?.text(), SENSOR);
    revise(&store, id, 0, &changes)?;
    assert!(store.get()?.snapshot(id, 0).is_err());
    assert_eq!(store.get()?.footprint("Original:Sensor")?, id);
    assert_eq!(store.find("thermocouple", 0, true, false, None)?.total, 1);
    let detail = store.detail(id)?;
    assert_eq!(serde_json::to_value(detail.geometry)?, preview);
    let Asset::Footprint(part) = detail.asset else {
        return Err("Expected footprint".into());
    };
    assert!(matches!(part.pads[2].drill_mm, Some([0.5, 1.1])));
    let output = dir.path().join("Output.pretty");
    fs::create_dir(&output)?;
    let copy = output.join("Sensor.kicad_mod");
    let applied = store.get()?.snapshot(id, 1)?;
    assert!(save(&applied, &path).is_err());
    assert!(save(&applied, &copy.with_extension("kicad_pcb")).is_err());
    save(&applied, &copy)?;
    assert_eq!(fs::read_to_string(&path)?, SENSOR);
    assert_eq!(fs::read_to_string(&copy)?, snapshot.text());
    let other = store.import(&copy, None)?;
    assert_eq!(
        serde_json::to_value(store.detail(other)?.geometry)?,
        preview
    );
    if let Some(cli) = std::env::var_os("TIARA_TEST_KICAD_CLI") {
        let svg = dir.path().join("plots");
        fs::create_dir(&svg)?;
        let result = Command::new(cli)
            .args([
                "fp",
                "export",
                "svg",
                "--layers",
                "F.Cu,F.SilkS",
                "--footprint",
                "Sensor",
                "-o",
            ])
            .arg(&svg)
            .arg(&output)
            .output()?;
        assert!(result.status.success(), "{result:?}");
        assert!(fs::read_to_string(svg.join("Sensor.svg"))?.contains("<path"));
    }
    Ok(())
}

#[test]
fn board_instances_share_revision_and_only_the_selected_board_changes() -> Test {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("Placement.kicad_pcb");
    let other = dir.path().join("Other.kicad_pcb");
    fs::write(&path, BOARD)?;
    fs::write(&other, BOARD)?;
    let store = Store::new(dir.path().join("db"));
    let first = store.import(&path, None)?;
    let second = first + 1;
    let unrelated = store.import(&other, None)?;
    assert!(store.detail(first)?.board_footprint);
    let one = store.get()?.source_for_edit(first)?.clone();
    let two = store.get()?.source_for_edit(second)?.clone();
    assert!(
        store
            .get()?
            .footprint("Placement.kicad_pcb:Through")
            .is_err()
    );
    assert!(store.item(first)?.name.contains("R1"));
    assert!(store.item(second)?.name.contains("R2"));
    let bad = change(&one, "(pad \"1\"", "(net 1 \"OUT\")", "(net 2 \"0\")")?;
    assert!(revise(&store, first, 0, &[bad]).is_err());
    let back = change(&two, "(at ", "62 30 -90", "63 31 -90")?;
    let (stale, stale_parsed, _) = two.replacement(0, std::slice::from_ref(&back), None, &[])?;
    let front = change(&one, "(at ", "42 21 90", "44 25 180")?;
    revise(&store, first, 0, &[front])?;
    assert!(
        store
            .get()?
            .apply_footprint(second, stale, stale_parsed)
            .is_err()
    );
    assert!(store.get()?.snapshot(second, 0).is_err());
    revise(&store, second, 1, &[back])?;
    let copy = dir.path().join("New.kicad_pcb");
    save(&store.get()?.snapshot(first, 2)?, &copy)?;
    let original = dir.path().join("Unchanged.kicad_pcb");
    save(&store.get()?.snapshot(unrelated, 0)?, &original)?;
    assert_eq!(fs::read_to_string(original)?, BOARD);
    assert_eq!(fs::read_to_string(path)?, BOARD);
    let after = fs::read_to_string(&copy)?;
    let expected = BOARD
        .replace("(at 42 21 90)", "(at 44 25 180)")
        .replace("(at 62 30 -90)", "(at 63 31 -90)")
        .replace(" 90)", " 180)");
    assert_eq!(after, expected);
    let reopened = store.import(&copy, None)?;
    assert_eq!(
        serde_json::to_value(store.detail(reopened)?.geometry)?["rotate"],
        180.0
    );
    if let Some(cli) = std::env::var_os("TIARA_TEST_KICAD_CLI") {
        let pos = dir.path().join("placed.csv");
        let result = Command::new(cli)
            .args([
                "pcb", "export", "pos", "--format", "csv", "--units", "mm", "-o",
            ])
            .arg(&pos)
            .arg(&copy)
            .output()?;
        assert!(result.status.success(), "{result:?}");
        let csv = fs::read_to_string(pos)?;
        assert!(
            csv.contains(r#""R1","2k2","Through",44.000000,-25.000000,180.000000,top"#),
            "{csv}"
        );
        assert!(
            csv.contains(r#""R2","1k","Through",63.000000,-31.000000,-90.000000,bottom"#),
            "{csv}"
        );
    }
    Ok(())
}

#[test]
fn locked_board_group_blocks_nested_placement_changes() -> Test {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("Locked.kicad_pcb");
    let locked = BOARD.replace(
        "(gr_rect",
        r#"(group "Outer" (locked yes) (members "child"))
        (group "Child" (uuid "child") (members "00000000-0000-4000-8000-000000000001"))
        (gr_rect"#,
    );
    fs::write(&path, locked)?;
    let store = Store::new(dir.path().join("db"));
    let id = store.import(&path, None)?;
    let source = store.get()?.source_for_edit(id)?.clone();
    let movement = change(&source, "(at ", "42 21 90", "44 25 180")?;
    assert!(
        revise(&store, id, 0, &[movement])
            .is_err_and(|e| e.to_string().contains("locked board group"))
    );
    assert_eq!(store.get()?.source_for_edit(id)?.revision, 0);
    Ok(())
}
