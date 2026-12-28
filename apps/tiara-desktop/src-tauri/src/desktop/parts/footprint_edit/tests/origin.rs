use super::*;

const ORIGIN: [f64; 2] = [2., 3.];

fn with_model() -> String {
    format!(
        "{}\n  (model \"${{KIPRJMOD}}/key.step\" (offset (xyz 1 2 0)) \
         (scale (xyz 1 1 1)) (rotate (xyz 0 0 0))))",
        SENSOR.trim_end().strip_suffix(')').unwrap_or(SENSOR)
    )
}

#[test]
fn preview_then_reopen_preserves_positions_relative_to_the_rotated_pad() -> Test {
    let dir = tempfile::tempdir()?;
    let folder = dir.path().join("Source.pretty");
    fs::create_dir(&folder)?;
    let path = folder.join("Sensor.kicad_mod");
    let input = with_model();
    fs::write(&path, &input)?;
    let store = Store::new(dir.path().join("db"));
    let id = store.import(&folder.canonicalize()?, None)?;
    let source = store.get()?.source_for_edit(id)?.clone();
    let changes = [change(&source, "(fp_text", "TOP", "FRONT")?];
    let (shifted, parsed, geometry) = source.clone().replacement(0, &changes, Some(ORIGIN), &[])?;
    assert_eq!(store.get()?.source_for_edit(id)?.text(), input);
    let preview = serde_json::to_value(geometry)?;
    let original = store.detail(id)?;
    let Asset::Footprint(mut expected) = original.asset else {
        return Err("Missing library footprint".into());
    };
    for pad in &mut expected.pads {
        pad.position_mm[0] -= ORIGIN[0];
        pad.position_mm[1] -= ORIGIN[1];
    }
    // Local Y grows down in a footprint but up in model space.
    expected.models[0].offset_mm[0] -= ORIGIN[0];
    expected.models[0].offset_mm[1] += ORIGIN[1];
    assert_eq!(parsed.footprint, expected);
    assert!(shifted.text().contains("\"FRONT\" (at -2 -8 0)"));
    assert!(shifted.text().contains("(xy -6 -1.75)"));
    assert!(shifted.text().contains("(at 0 -3 90)"));
    let (reset, _, _) = source.clone().replacement(0, &changes, None, &[])?;
    assert_eq!(reset.text(), input.replace("TOP", "FRONT"));
    let (stale, old, _) = source.replacement(0, &[], Some(ORIGIN), &[])?;
    store.get()?.apply_footprint(id, shifted, parsed)?;
    assert!(store.get()?.apply_footprint(id, stale, old).is_err());
    let out = dir.path().join("Edited.pretty");
    fs::create_dir(&out)?;
    let copy = out.join("Sensor.kicad_mod");
    save(&store.get()?.snapshot(id, 1)?, &copy)?;
    assert_eq!(fs::read_to_string(path)?, input);
    let reopened = store.import(&copy, None)?;
    let detail = store.detail(reopened)?;
    assert_eq!(serde_json::to_value(detail.geometry)?, preview);
    let Asset::Footprint(actual) = detail.asset else {
        return Err("Missing exported footprint".into());
    };
    assert_eq!(actual, expected);
    Ok(())
}

#[test]
fn board_placement_is_never_an_editable_origin() -> Test {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("Board.kicad_pcb");
    fs::write(&path, BOARD)?;
    let store = Store::new(dir.path().join("db"));
    let id = store.import(&path, None)?;
    let source = store.get()?.source_for_edit(id)?.clone();
    let changes = [change(&source, "(at ", "42 21 90", "44 25 180")?];
    let Err(why) = source.replacement(0, &changes, Some(ORIGIN), &[]) else {
        return Err("Unexpected board origin edit".into());
    };
    assert!(why.contains("library footprints"));
    let copy = dir.path().join("Untouched.kicad_pcb");
    save(&store.get()?.snapshot(id, 0)?, &copy)?;
    assert_eq!(fs::read_to_string(copy)?, BOARD);
    Ok(())
}

fn export_placement(
    cli: &std::ffi::OsStr,
    dir: &Path,
    name: &str,
    part: &str,
    at: &str,
) -> Test<Vec<String>> {
    // At 90 degrees a local (dx, dy) maps to (dy, -dx) on the board.
    let model = edit::records(part, false)?
        .into_iter()
        .find(|r| r.tag == "model")
        .ok_or("Missing 3D model")?;
    let board = BOARD.replace("(at 42 21 90)", &format!("(at {at} 90) {}", model.text));
    let input = dir.join(format!("{name}.kicad_pcb"));
    let step = input.with_extension("step");
    fs::write(&input, board)?;
    let result = Command::new(cli)
        .args(["pcb", "export", "step", "--no-board-body", "-o"])
        .arg(&step)
        .arg(input)
        .output()?;
    assert!(result.status.success(), "{result:?}");
    let file = fs::read_to_string(step)?;
    let geometry = file
        .lines()
        .filter(|s| s.contains("CARTESIAN_POINT(") || s.contains("DIRECTION("))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert!(geometry.len() > 10, "No model in {name} STEP export");
    Ok(geometry)
}

#[test]
fn installed_kicad_keeps_model_in_place_on_a_rotated_board() -> Test {
    let Some(cli) = std::env::var_os("TIARA_TEST_KICAD_CLI") else {
        return Ok(());
    };
    let dir = tempfile::tempdir()?;
    let folder = dir.path();
    fs::write(
        folder.join("key.step"),
        include_bytes!(concat!(env!("TIARA_TEST_FIXTURES"), "/PCB/key.step")),
    )?;
    let part = with_model();
    let [x, y] = ORIGIN;
    let shifted = edit::recenter(&part, x, y)?;
    let expected = export_placement(&cli, folder, "baseline", &part, "42 21")?;
    let actual = export_placement(&cli, folder, "moved", &shifted, "45 19")?;
    assert_eq!(actual, expected);
    Ok(())
}
