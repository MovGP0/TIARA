use super::{Store, author, create, preview};
use crate::desktop::parts::{
    Asset,
    footprint_edit::{edit, save},
};
use serde_json::json;
use std::fs;

type Test<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub(in crate::desktop::parts::footprint_edit) fn axial() -> Test<author::Spec> {
    let pad = |number: &str, x: f64| {
        json!({"kind":"pad","number":number,"mount":"throughHole",
        "shape":"circle","at":[x,0],"size":[1.4732,1.4732],"rotation":0,"drill":[0.9398,0.9398],
        "innerSize":[1.9812,1.9812],"mask":true,"paste":false})
    };
    let lead = |side: f64| {
        json!({"kind":"line","start":[side*10.668,0],"end":[side*11.684,0],
        "width":0.127,"layers":["F.SilkS"]})
    };
    Ok(serde_json::from_value(
        json!({"name":"R_Axial_P25.4mm","origin":[0,0],
        "items":[pad("1",-12.7),pad("2",12.7),
        {"kind":"rect","start":[-10.668,-3.81],"end":[10.668,3.81],"width":0.127,"layers":["F.SilkS","F.Fab"]},
        lead(-1.),lead(1.)]}),
    )?)
}

#[test]
fn axial_preview_matches_created_and_reopened_land_pattern() -> Test {
    let dir = tempfile::tempdir()?;
    let folder = dir.path().join("Custom.pretty");
    fs::create_dir(&folder)?;
    let spec = axial()?;
    let draft = preview(&spec)?;
    assert_eq!(draft.footprint.pads.len(), 2);
    for (pad, (number, x)) in draft.footprint.pads.iter().zip([("1", -12.7), ("2", 12.7)]) {
        assert_eq!(pad.number, number);
        assert_eq!(pad.position_mm, [x, 0.]);
        assert_eq!(pad.drill_mm, Some([0.9398; 2]));
        assert_eq!(pad.copper_faces.len(), 3);
        for (face, (layer, d)) in
            pad.copper_faces
                .iter()
                .zip([("F.Cu", 1.4732), ("Inner.Cu", 1.9812), ("B.Cu", 1.4732)])
        {
            assert_eq!(face.layer, layer);
            assert_eq!(face.size_mm, [d; 2]);
        }
    }
    let store = Store::new(dir.path().join("db"));
    let path = folder.join(spec.filename()?);
    let id = create(&store, &path, &spec)?.id;
    assert_eq!(store.get()?.footprint("Custom:R_Axial_P25.4mm")?, id);
    let detail = store.detail(id)?;
    assert!(detail.editable_footprint && !detail.board_footprint);
    assert_eq!(
        serde_json::to_value(detail.geometry)?,
        serde_json::to_value(draft.geometry)?
    );
    let other = folder.join("Other.kicad_mod");
    assert!(create(&store, &other, &spec).is_err());
    assert!(!other.exists());
    save(&store.get()?.snapshot(id, 0)?, &other)?;
    assert_eq!(fs::read(&path)?, fs::read(&other)?);
    let fresh = Store::new(dir.path().join("fresh"));
    let loaded = fresh.import(&other, None)?;
    let Asset::Footprint(reopened) = fresh.item(loaded)?.asset else {
        return Err("Expected a saved footprint".into());
    };
    assert_eq!(reopened.pads, draft.footprint.pads);
    let original = fs::read_to_string(path)?;
    let pad = edit::records(&original, false)?
        .into_iter()
        .find(|r| r.tag == "pad")
        .ok_or("Missing terminal")?;
    for (index, text) in [
        (Some(pad.index), pad.text.replace("\"1\"", "\"3\"")),
        (Some(pad.index), String::new()),
        (None, pad.text),
    ] {
        assert!(edit::apply(&original, false, &[edit::Change { index, text }]).is_err());
    }
    Ok(())
}

#[test]
fn a_blank_design_can_be_previewed_but_not_saved() -> Test {
    let dir = tempfile::tempdir()?;
    let store = Store::new(dir.path().join("db"));
    let mut spec = axial()?;
    spec.items.clear();
    assert!(preview(&spec)?.footprint.pads.is_empty());
    let path = dir.path().join(spec.filename()?);
    assert!(create(&store, &path, &spec).is_err());
    assert!(!path.exists());
    assert!(store.get()?.items.is_empty());
    Ok(())
}
