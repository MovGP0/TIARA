use super::{Spec, Store, create, preview};
use crate::desktop::parts::{
    Asset,
    footprint_edit::{edit, save},
};
use serde_json::{Value, json};
use std::fs;

type Test<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn request() -> Value {
    json!({
        "name":"DIP-8", "unit":"mil", "family":"DIP", "height":140.0,
        "bodyWidth":250, "bodyLength":400, "mark":40, "columns":2, "rows":4,
        "pitchX":300, "pitchY":100, "spanX":0, "spanY":0, "padWidth":60, "padLength":60,
        "shape":"octagon", "drillWidth":30, "drillLength":40, "numbering":"numeric", "clockwise":false
    })
}

#[test]
fn preview_create_edit_and_reopen_use_the_same_geometry() -> Test {
    let dir = tempfile::tempdir()?;
    let folder = dir.path().join("Custom.pretty");
    fs::create_dir(&folder)?;
    let spec: Spec = serde_json::from_value(request())?;
    let draft = preview(&spec)?;
    assert_eq!(draft.footprint.pads.len(), 8);
    let first = &draft.footprint.pads[0];
    assert_eq!(first.number, "1");
    assert_eq!(first.position_mm, [-3.81, -3.81]);
    assert_eq!(first.drill_mm, Some([0.762, 1.016]));
    assert!(first.has_shape_overrides);
    let store = Store::new(dir.path().join("db"));
    let path = folder.join("DIP-8.kicad_mod");
    let created = create(&store, &folder.join("DIP-8"), &spec)?;
    assert_eq!(created.path, path.display().to_string());
    let id = created.id;
    assert_eq!(store.get()?.footprint("Custom:DIP-8")?, id);
    let detail = store.detail(id)?;
    assert!(detail.editable_footprint && !detail.board_footprint);
    assert_eq!(
        serde_json::to_value(detail.geometry)?,
        serde_json::to_value(draft.geometry)?
    );
    let Asset::Footprint(part) = detail.asset else {
        return Err("Missing generated footprint".into());
    };
    assert_eq!(part.pads, draft.footprint.pads);

    let original = fs::read_to_string(&path)?;
    let source = store.get()?.source_for_edit(id)?.clone();
    assert_eq!(original, source.text());
    let mut records = edit::records(&original, false)?;
    let first_pad = records
        .iter_mut()
        .find(|r| r.tag == "pad")
        .ok_or("Missing editable pad")?;
    let change = edit::Change {
        index: Some(first_pad.index),
        text: first_pad
            .text
            .replace("(drill oval 0.762 1.016)", "(drill 0.7)"),
    };
    let (source, parsed, _) = source.replacement(0, &[change], None, &[])?;
    store.get()?.apply_footprint(id, source, parsed)?;
    let edited = folder.join("Revised.kicad_mod");
    save(&store.get()?.snapshot(id, 1)?, &edited)?;
    assert_eq!(fs::read_to_string(&path)?, original);

    let fresh = Store::new(dir.path().join("reloaded"));
    for (file, drill) in [(&path, first.drill_mm), (&edited, Some([0.7, 0.7]))] {
        let saved = fresh.import(file, None)?;
        let Asset::Footprint(reopened) = fresh.item(saved)?.asset else {
            return Err("Expected a saved footprint".into());
        };
        let mut expected = part.pads.clone();
        expected[0].drill_mm = drill;
        assert_eq!(reopened.pads, expected);
    }
    Ok(())
}

#[test]
fn failed_creation_does_not_publish_a_file_or_catalogue_entry() -> Test {
    let dir = tempfile::tempdir()?;
    let store = Store::new(dir.path().join("db"));
    let path = dir.path().join("DIP-8.kicad_mod");
    let mut spec: Spec = serde_json::from_value(request())?;
    assert!(create(&store, &path.with_extension("kicad_pcb"), &spec).is_err());
    spec.pitch_y = 40.0;
    assert!(preview(&spec).is_err());
    assert!(create(&store, &path, &spec).is_err());
    assert!(!path.exists());
    spec.pitch_y = 100.0;
    fs::write(&path, b"existing")?;
    assert!(create(&store, &path, &spec).is_err());
    assert_eq!(fs::read(&path)?, b"existing");
    assert!(store.get()?.items.is_empty());
    let unique = dir.path().join("Other.kicad_mod");
    create(&store, &unique, &spec)?;
    // The session still owns this library identity even after a file move.
    fs::rename(&unique, dir.path().join("Moved.kicad_mod"))?;
    assert!(create(&store, &unique, &spec).is_err());
    assert!(!unique.exists());
    assert_eq!(store.get()?.items.len(), 1);
    assert_eq!(fs::read_dir(dir.path())?.count(), 2);
    Ok(())
}

#[test]
fn wizard_only_accepts_typed_dimensions_and_never_takes_a_path_from_the_ui() {
    for (key, value) in [
        ("rows", json!(-1)),
        ("columns", json!(1.5)),
        ("family", json!("TO")),
        ("unit", json!("inch")),
        ("path", json!("a.kicad_mod")),
        ("text", json!("(pad)")),
    ] {
        let mut request = request();
        request[key] = value;
        assert!(serde_json::from_value::<Spec>(request).is_err());
    }
}
