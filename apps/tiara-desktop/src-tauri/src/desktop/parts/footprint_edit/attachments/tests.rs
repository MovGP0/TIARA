use super::super::{
    save,
    tests::{BOARD, SENSOR},
};
use super::*;
use std::fs;
use tiara_format_skp::{Container, Shell};

type Test<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

const STEP: &[u8] = include_bytes!(concat!(env!("TIARA_TEST_FIXTURES"), "/PCB/key.step"));
const VRML: &[u8] = include_bytes!(concat!(env!("TIARA_TEST_FIXTURES"), "/PCB/key.wrl"));
const STL: &[u8] = b"solid prism
 facet normal 0 0 1
 outer loop
 vertex 0 0 0
 vertex 1 0 0
 vertex 0 2 0
 endloop
 endfacet
endsolid prism
";

fn import(store: &Store, root: &Path, name: &str) -> Test<usize> {
    let path = root.join(format!("{name}.kicad_mod"));
    fs::write(&path, SENSOR)?;
    Ok(store.import(&path.canonicalize()?, None)?)
}

fn add(selection: &Selection) -> Change {
    Change {
        index: None,
        text: format!(
            r#"(model "{}" (offset (xyz 5 6 7)) (scale (xyz 2 3 1)) (rotate (xyz 0 0 90)))"#,
            selection.path
        ),
    }
}

#[test]
fn attachments_reopen_after_moving_only_the_footprint() -> Test {
    let root = tempfile::tempdir()?;
    let store = Store::new(root.path().join("db"));
    let id = import(&store, root.path(), "Sensor")?;
    let skp = Shell {
        container: Container::Modern,
        faces: vec![vec![[0., 0., 0.], [1., 0., 0.], [0., 2., 0.]]],
    }
    .build()?;
    let cases = [
        ("step", STEP),
        ("stp", STEP),
        ("wrl", VRML),
        ("vrml", VRML),
        ("stl", STL),
        ("skp", skp.bytes()),
    ];
    let mut changes = Vec::new();
    let mut tokens = Vec::new();
    for (ext, data) in cases {
        let path = root.path().join(format!("Component body.{ext}"));
        fs::write(&path, data)?;
        let selection = choose(&store, id, 0, &path)?;
        assert_eq!(selection.bytes, data.len());
        fs::remove_file(path)?;
        tokens.push(selection.token);
        changes.push(add(&selection));
    }
    let (source, parsed, _) = draft(&store, id, 0, &changes, Some([2., -3.]), &tokens)?;
    let previews = (0..cases.len())
        .map(|index| alignment(&store, id, &parsed, index))
        .collect::<Result<Vec<_>>>()?;
    assert_eq!(previews[0], previews[1]);
    assert_eq!(previews[2], previews[3]);
    // Scale, then -90° about Z, then offset (3,3,7). STL is mm; SKP is inches.
    for (preview, unit) in [(&previews[4], 1.), (&previews[5], 25.4)] {
        let points: Vec<_> = preview.surfaces.iter().flat_map(|s| &s.positions).collect();
        for [x, y, z] in [
            [3., 3., 7.],
            [3., 2.0_f64.mul_add(-unit, 3.), 7.],
            [6.0_f64.mul_add(unit, 3.), 3., 7.],
        ] {
            assert!(points.iter().any(|p| (p[0] - x).abs() < 1e-6
                && (p[1] - y).abs() < 1e-6
                && (p[2] - z).abs() < 1e-6));
        }
    }
    let expected = parsed.footprint.clone();
    store.get()?.apply_footprint(id, source, parsed)?;
    assert!(store.get()?.pending_models.choices.is_empty());
    let out = tempfile::tempdir()?;
    let copy = out.path().join("Portable.kicad_mod");
    save(&store.get()?.snapshot(id, 1)?, &copy)?;
    assert_eq!(
        fs::read_to_string(root.path().join("Sensor.kicad_mod"))?,
        SENSOR
    );
    drop(store);
    root.close()?;
    let fresh = Store::new(out.path().join("db"));
    let reopened = fresh.import(&copy, None)?;
    let (_, parsed, _) = draft(&fresh, reopened, 0, &[], None, &[])?;
    assert_eq!(parsed.footprint, expected);
    for (index, (_, data)) in cases.into_iter().enumerate() {
        let path = fresh.get()?.model_path(reopened, index)?;
        assert_eq!(models::inspect(&path)?.bytes, data.len());
        let file = resources::find(&parsed.attachments, &expected.models[index].path, "model")?;
        assert_eq!(parsed.attachments[file].decode()?, data);
        assert_eq!(
            alignment(&fresh, reopened, &parsed, index)?,
            previews[index]
        );
    }
    Ok(())
}

#[test]
fn replacing_a_model_preserves_placement_and_fails_closed_on_cancel_or_stale_revision() -> Test {
    let root = tempfile::tempdir()?;
    let store = Store::new(root.path().join("db"));
    let id = import(&store, root.path(), "First")?;
    let other = import(&store, root.path(), "Other")?;
    let path = root.path().join("body.stl");
    fs::write(&path, STL)?;
    let first = choose(&store, id, 0, &path)?;
    let change = add(&first);
    let tokens = [first.token];
    assert!(
        draft(
            &store,
            other,
            0,
            std::slice::from_ref(&change),
            None,
            &tokens
        )
        .is_err()
    );
    assert!(draft(&store, id, 0, &[], None, &tokens).is_err());
    assert!(draft(&store, id, 0, std::slice::from_ref(&change), None, &[]).is_err());
    let (source, parsed, _) = draft(&store, id, 0, &[change], None, &tokens)?;
    let original = parsed.footprint.clone();
    store.get()?.apply_footprint(id, source, parsed)?;
    assert!(choose(&store, id, 0, &path).is_err());
    let cancelled = choose(&store, id, 1, &path)?;
    store.get()?.pending_models.choices.remove(&cancelled.token);
    assert!(draft(&store, id, 1, &[add(&cancelled)], None, &[cancelled.token]).is_err());
    let update = std::str::from_utf8(STL)?.replace("vertex 1", "vertex 3");
    fs::write(&path, &update)?;
    let new = choose(&store, id, 1, &path)?;
    assert_ne!(first.path, new.path);
    let current = store.get()?.source_for_edit(id)?.clone();
    let edit = super::super::tests::change(&current, "(model ", &first.path, &new.path)?;
    let (source, parsed, _) = draft(&store, id, 1, &[edit], None, &[new.token])?;
    let mut expected = original;
    expected.models[0].path.clone_from(&new.path);
    assert_eq!(parsed.footprint, expected);
    store.get()?.apply_footprint(id, source, parsed)?;
    assert!(store.get()?.snapshot(id, 1).is_err());
    let item = store.item(id)?;
    assert_eq!(item.resources.len(), 1);
    let file = resources::find(&item.resources, &new.path, "model")?;
    assert_eq!(item.resources[file].decode()?, update.as_bytes());
    Ok(())
}

#[test]
fn broken_or_oversized_models_and_board_edits_leave_no_staged_file() -> Test {
    let root = tempfile::tempdir()?;
    let store = Store::new(root.path().join("db"));
    let id = import(&store, root.path(), "Sensor")?;
    for ext in models::EXTENSIONS.iter().chain(std::iter::once(&"zip")) {
        let path = root.path().join(format!("bad.{ext}"));
        fs::write(&path, b"broken")?;
        assert!(choose(&store, id, 0, &path).is_err());
    }
    let large = root.path().join("large.stl");
    fs::File::create(&large)?.set_len(u64::try_from(models::MAX_BYTES)? + 1)?;
    assert!(choose(&store, id, 0, &large).is_err());
    let board = root.path().join("board.kicad_pcb");
    fs::write(&board, BOARD)?;
    let board_id = store.import(&board, None)?;
    fs::write(&large, STL)?;
    assert!(choose(&store, board_id, 0, &large).is_err());
    let db = store.get()?;
    assert!(db.pending_models.choices.is_empty());
    assert_eq!(db.source_for_edit(id)?.text(), SENSOR);
    Ok(())
}
