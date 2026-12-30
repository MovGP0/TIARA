use super::files::{job_file, read};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Folder(PathBuf);
impl Folder {
    fn new() -> std::io::Result<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "tiara-fabrication-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path)?;
        Ok(Self(path.canonicalize()?))
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn job_only_reads_bounded_regular_files_beneath_its_folder()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = Folder::new()?;
    let root = dir.0.join("job");
    fs::create_dir_all(root.join("inner"))?;
    fs::write(root.join("inner/top.gbr"), b"abcd")?;
    fs::write(dir.0.join("outside.gbr"), b"external")?;
    let layer = job_file(&root, "inner/top.gbr")?;
    assert_eq!(read(&layer, 4)?, b"abcd");
    assert!(read(&layer, 3).is_err());
    assert!(read(&root, 4).is_err());
    for name in [
        "../outside.gbr",
        "inner/../../outside.gbr",
        "inner/no.gbr",
        "/top.gbr",
        r"\\server\top.gbr",
        "D:top.gbr",
        "inner/top.gbr:stream",
        "",
    ] {
        assert!(job_file(&root, name).is_err(), "{name}");
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&dir.0, root.join("link"))?;
        assert!(job_file(&root, "link/outside.gbr").is_err());
    }
    #[cfg(windows)]
    if std::os::windows::fs::symlink_dir(&dir.0, root.join("link")).is_ok() {
        assert!(job_file(&root, "link/outside.gbr").is_err());
    }
    Ok(())
}

use super::{MAX_LAYERS, load};
use tiara_artwork::{LayerKind, LayerPolarity, Primitive};

const COPPER: &[u8] = b"%FSLAX24Y24*%\n%MOMM*%\n%ADD10C,1.0*%\nD10*\nX10000Y20000D03*\nM02*";
const HOLES: &[u8] = b"M48\nMETRIC\nT01C0.60\n%\nG05\nT01\nX1.000Y2.000\nM30\n";

#[test]
fn job_preserves_relative_paths_order_and_drill_registration()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = Folder::new()?;
    fs::create_dir(dir.0.join("layers"))?;
    fs::write(dir.0.join("layers/front.gbr"), COPPER)?;
    fs::write(dir.0.join("holes.dat"), HOLES)?;
    let path = dir.0.join("board.GBRJOB");
    fs::write(
        &path,
        br#"{
        "FilesAttributes":[
            {"Path":"layers/front.gbr","FileFunction":"Soldermask,Top","FilePolarity":"Negative"},
            {"Path":"holes.dat","FileFunction":"Plated,1,2,PTH","FileFormat":"XNC"}
        ]
    }"#,
    )?;
    let job = load(vec![path.clone()])?;
    let layers = &job.layers;
    let [mask, drill] = layers.as_slice() else {
        return Err("Expected two layers".into());
    };
    assert_eq!(mask.name, "layers/front.gbr");
    assert_eq!(mask.function.as_deref(), Some("Soldermask,Top"));
    assert_eq!(mask.polarity, Some(LayerPolarity::Negative));
    assert_eq!(drill.kind, LayerKind::Drill);
    let [Primitive::Flash { position: hole, .. }] = drill.geometry.primitives.as_slice() else {
        return Err("Expected a single drilled hole".into());
    };
    let [
        Primitive::Flash {
            position: opening, ..
        },
    ] = mask.geometry.primitives.as_slice()
    else {
        return Err("Expected a single mask opening".into());
    };
    assert!((hole.x - opening.x).abs() < 1e-8 && (hole.y - opening.y).abs() < 1e-8);
    let payload = serde_json::to_value(layers)?;
    assert_eq!(payload[0]["polarity"], "negative");
    assert_eq!(payload[1]["kind"], "drill");
    assert!(payload[1].get("polarity").is_none());
    let store = super::Store::default();
    let preview = store.open(job)?;
    assert_eq!(
        serde_json::to_value(&preview)?["jobText"],
        fs::read_to_string(&path)?
    );
    let alias = dir.0.join("alias.gbr");
    fs::hard_link(&path, &alias)?;
    assert!(
        store
            .reserve(&preview.session, 0)?
            .write_source(&alias)
            .is_err()
    );
    assert_eq!(store.read(&preview.session, 1)?.text.as_bytes(), HOLES);
    Ok(())
}

#[test]
fn individual_layers_are_detected_and_invalid_sets_are_rejected()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = Folder::new()?;
    let copper = dir.0.join("top.gtl");
    let drill = dir.0.join("holes.DRL");
    let job = dir.0.join("board.gbrjob");
    fs::write(&copper, COPPER)?;
    fs::write(&drill, HOLES)?;
    let layers = load(vec![drill.clone(), copper.clone()])?.layers;
    assert_eq!(layers[0].kind, LayerKind::Drill);
    assert_eq!(layers[1].kind, LayerKind::Artwork);
    assert!(load(vec![copper.clone(), copper.clone()]).is_err());
    assert!(load(vec![job.clone(), copper.clone()]).is_err());
    assert!(load(vec![copper.clone(); MAX_LAYERS + 1]).is_err());
    for name in ["board.gbrjob", "missing.gbr", "../top.gtl"] {
        let manifest = serde_json::json!({"FilesAttributes": [{"Path":"top.gtl"}, {"Path":name}]});
        fs::write(&job, serde_json::to_vec(&manifest)?)?;
        let error = load(vec![job.clone()])
            .err()
            .ok_or("Bad job returned partial results")?;
        assert!(!error.is_empty());
    }
    fs::write(&drill, b"broken drill data")?;
    assert!(matches!(load(vec![copper, drill]),Err(message) if message.contains("holes.DRL")));
    Ok(())
}

#[test]
fn export_is_owned_by_the_open_preview_and_uses_its_original_geometry()
-> Result<(), Box<dyn std::error::Error>> {
    use super::{Gerber, Import, Store};
    let dir = Folder::new()?;
    let copper = dir.0.join("front.gbr");
    let source = dir.0.join("pins.drl");
    fs::write(&copper, COPPER)?;
    fs::write(&source, HOLES)?;
    let store = Store::default();
    let preview = store.open(load(vec![copper.clone(), source.clone()])?)?;
    let payload = serde_json::to_value(&preview)?;
    assert_eq!(payload["session"], preview.session);
    assert_eq!(payload["layers"][1]["name"], "pins.drl");
    assert!(payload["layers"][1].get("source").is_none());
    assert!(payload["layers"][1].get("text").is_none());
    assert!(payload.get("jobText").is_none());
    assert!(store.reserve("different", 1).is_err());
    assert!(store.reserve(&preview.session, 2).is_err());
    let cancelled = store.reserve(&preview.session, 0)?;
    assert_eq!(cancelled.suggested_name(), "front-geometry.gbr");
    assert!(store.reserve(&preview.session, 1).is_err());
    drop(cancelled);
    let save = store.reserve(&preview.session, 1)?;
    assert_eq!(save.suggested_name(), "pins-geometry.gbr");

    // A changed file on disk must not alter what the user saw.
    fs::write(&source, b"changed")?;
    let output = dir.0.join("copy.GBR");
    assert_eq!(save.write(&output)?, "copy.GBR");
    assert_eq!(
        Gerber.import(&fs::read(&output)?)?,
        super::Excellon.import(HOLES)?
    );
    let alias = dir.0.join("alias.gbr");
    fs::hard_link(&copper, &alias)?;
    assert!(save.write(&copper).is_err());
    assert!(save.write(&alias).is_err());
    assert!(save.write(&source).is_err());
    assert_eq!(fs::read(&copper)?, COPPER);
    assert_eq!(fs::read(&source)?, b"changed");
    Ok(())
}

#[test]
fn reopening_or_closing_invalidates_an_outstanding_save() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = Folder::new()?;
    let source = dir.0.join("board.gbr");
    let target = dir.0.join("previous.gbr");
    fs::write(&source, COPPER)?;
    fs::write(&target, b"previous")?;
    let store = super::Store::default();
    let first = store.open(load(vec![source.clone()])?)?;
    let old = store.reserve(&first.session, 0)?;
    let second = store.open(load(vec![source])?)?;
    store.close(&first.session)?;
    assert!(old.write(&target).is_err());
    let active = store.reserve(&second.session, 0)?;
    drop(old);
    assert!(store.reserve(&second.session, 0).is_err());

    // Force staging to fail before the destination is replaced.
    fs::write(dir.0.join(".temp"), b"occupied")?;
    assert!(active.write(&target).is_err());
    fs::remove_file(dir.0.join(".temp"))?;
    store.close(&second.session)?;
    assert!(active.write(&target).is_err());
    assert!(store.reserve(&second.session, 0).is_err());
    assert_eq!(fs::read(&target)?, b"previous");
    Ok(())
}

fn archive(files: &[(&str, &[u8])]) -> Result<super::Loaded, String> {
    use tiara_artwork::{FabricationBundle, FabricationFile};
    let files = files
        .iter()
        .map(|(path, bytes)| FabricationFile {
            path: (*path).into(),
            bytes: bytes.to_vec(),
        })
        .collect();
    super::bundle::layers(
        std::path::Path::new("panel.zip"),
        &FabricationBundle { files },
    )
}

#[test]
fn loose_zip_keeps_member_order_and_ignores_unrelated_files() -> Result<(), String> {
    let layers = archive(&[
        ("README.txt", b"notes"),
        ("out/vias.DRL", HOLES),
        ("copper.GtL", COPPER),
    ])?;
    let [drill, copper] = layers.layers.as_slice() else {
        return Err("Expected two layers".into());
    };
    assert_eq!(drill.kind, LayerKind::Drill);
    assert_eq!(drill.name, "out/vias.DRL");
    assert_eq!(copper.kind, LayerKind::Artwork);
    assert_eq!(copper.source, PathBuf::from("panel.zip"));
    assert_eq!(drill.source, copper.source);
    Ok(())
}

#[test]
fn zip_job_controls_layer_order_names_and_formats_within_its_folder() -> Result<(), String> {
    let job = br#"{"FilesAttributes":[
        {"Path":"art/top.gbr","FileFunction":"Soldermask,Top","FilePolarity":"Negative"},
        {"Path":"vias.dat","FileFormat":"XNC","FileFunction":"Plated,1,2,PTH"}
    ]}"#;
    let layers = archive(&[
        ("art/top.gbr", b"unrelated"),
        ("out/vias.dat", HOLES),
        ("out/demo.GBRJOB", job),
        ("out/art/top.gbr", COPPER),
    ])?;
    let [mask, drill] = layers.layers.as_slice() else {
        return Err("Expected mask and drill".into());
    };
    assert_eq!(mask.name, "art/top.gbr");
    assert_eq!(mask.polarity, Some(LayerPolarity::Negative));
    assert_eq!(mask.function.as_deref(), Some("Soldermask,Top"));
    assert_eq!(drill.kind, LayerKind::Drill);
    let store = super::Store::default();
    let preview = store.open(layers)?;
    assert_eq!(
        serde_json::to_value(&preview).map_err(|e| e.to_string())?["jobText"],
        std::str::from_utf8(job).map_err(|e| e.to_string())?
    );
    assert_eq!(store.read(&preview.session, 0)?.text.as_bytes(), COPPER);
    assert_eq!(store.read(&preview.session, 1)?.text.as_bytes(), HOLES);
    Ok(())
}

#[test]
fn archive_requires_one_unambiguous_bounded_layer_set() {
    let missing = br#"{"FilesAttributes":[{"Path":"top.gbr"}]}"#;
    let traversal = br#"{"FilesAttributes":[{"Path":"../top.gbr"}]}"#;
    assert!(
        matches!(archive(&[("sub/a.gbrjob", missing), ("top.gbr", COPPER)]),
        Err(message) if message.contains("missing from the ZIP: sub/top.gbr"))
    );
    assert!(archive(&[("sub/a.gbrjob", traversal), ("top.gbr", COPPER)]).is_err());
    assert!(
        archive(&[
            ("a.gbrjob", missing),
            ("b.gbrjob", missing),
            ("top.gbr", COPPER)
        ])
        .is_err()
    );
    assert!(archive(&[("notes.txt", b"notes")]).is_err());
    assert!(archive(&[("a.gbr", COPPER); MAX_LAYERS + 1]).is_err());
    assert!(matches!(load(vec!["panel.ZIP".into(), "front.gbr".into()]),
        Err(message) if message.contains("on its own")));
}

#[test]
fn accepted_edits_are_lossless_and_stale_saves_cannot_replace_files()
-> Result<(), Box<dyn std::error::Error>> {
    use super::{Gerber, Import, Store};
    let dir = Folder::new()?;
    let input = dir.0.join("front.gtl");
    let output = dir.0.join("drawing.gbr");
    let original = format!(
        "G04 design*\r\n{}\r\n",
        std::str::from_utf8(COPPER)?.replace('\n', "\r\n")
    );
    fs::write(&input, &original)?;
    fs::write(&output, "preserve")?;
    let store = Store::default();
    let id = store.open(load(vec![input.clone()])?)?.session;
    assert_eq!(&*store.read(&id, 0)?.text, original);
    let pending = store.reserve(&id, 0)?;
    let edited = original.replace("X10000", "X34000");
    let drawing = store.update(&id, 0, 0, edited.clone())?;
    assert_eq!(drawing.revision, 1);
    assert!(pending.write(&output).is_err());
    assert!(pending.write_source(&output).is_err());
    assert_eq!(fs::read_to_string(&output)?, "preserve");
    drop(pending);

    assert!(store.update(&id, 0, 0, original.clone()).is_err());
    assert!(store.update(&id, 0, 1, "G04 unfinished*".into()).is_err());
    assert!(
        store
            .update(&id, 0, 1, "x".repeat(super::MAX_BYTES + 1))
            .is_err()
    );
    let snapshot = store.read(&id, 0)?;
    assert_eq!(snapshot.revision, 1);
    assert_eq!(&*snapshot.text, edited);
    let save = store.reserve(&id, 0)?;
    assert_eq!(save.source_name(), "front-edited.gtl");
    assert!(save.source_format(0).is_err());
    assert!(save.write_source(&input).is_err());
    assert!(save.write_source(&dir.0.join("wrong.drl")).is_err());
    assert_eq!(save.write_source(&output)?, "drawing.gbr");
    assert_eq!(fs::read(&output)?, edited.as_bytes());
    assert_eq!(fs::read(&input)?, original.as_bytes());
    save.write(&output)?;
    assert_eq!(Gerber.import(&fs::read(&output)?)?, *drawing.geometry);
    assert_ne!(*drawing.geometry, Gerber.import(original.as_bytes())?);
    Ok(())
}

#[test]
fn drill_source_is_edited_independently_of_artwork_in_an_archive()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = Folder::new()?;
    let store = super::Store::default();
    let id = store
        .open(archive(&[("a.gbr", COPPER), ("out/pins.xnc", HOLES)])?)?
        .session;
    let source = std::str::from_utf8(HOLES)?
        .replace("X1.000", "X3.000")
        .replace('\n', "\r\n");
    assert!(
        store
            .update(&id, 1, 0, std::str::from_utf8(COPPER)?.into())
            .is_err()
    );
    let drill = store.update(&id, 1, 0, source.clone())?;
    assert_eq!(drill.revision, 1);
    assert_eq!(store.read(&id, 0)?.revision, 0);
    let save = store.reserve(&id, 1)?;
    assert_eq!(save.source_name(), "pins-edited.xnc");
    assert!(save.write_source(&dir.0.join("wrong.gbr")).is_err());
    let output = dir.0.join("vias.DRL");
    assert_eq!(save.write_source(&output)?, "vias.DRL");
    assert_eq!(fs::read(&output)?, source.as_bytes());
    store.close(&id)?;
    assert!(save.write_source(&output).is_err());
    assert!(store.update(&id, 1, 1, source).is_err());
    Ok(())
}

#[cfg(feature = "ipc-tests")]
#[test]
fn gerber_ipc_validates_sessions_revisions_and_unsaved_drafts()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::desktop::ExitPending;
    use serde_json::{Value, json};
    use tauri::{
        Manager, WebviewWindowBuilder,
        ipc::{CallbackFn, InvokeBody},
        test,
        webview::InvokeRequest,
    };
    let store = super::Store::default();
    let id = store.open(archive(&[("vias.drl", HOLES)])?)?.session;
    let app = test::mock_builder()
        .manage(store.clone())
        .manage(ExitPending::default())
        .invoke_handler(tauri::generate_handler![
            super::read_gerber_source,
            super::update_gerber_source,
            super::save_gerber_source,
            super::set_gerber_dirty,
            super::close_gerber_layers,
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |cmd: &str, body: Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(body),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize::<Value>()
        .map_err(|why| why.to_string())
    };
    let read = "read_gerber_source";
    let update = "update_gerber_source";
    let dirty = "set_gerber_dirty";
    let original = std::str::from_utf8(HOLES)?;
    assert!(invoke(read, json!({"session":"stale","index":0})).is_err());
    assert!(invoke(read, json!({"session":id,"index":1})).is_err());
    assert_eq!(
        invoke(read, json!({"session":id,"index":0}))?,
        json!({"revision":0,"text":original})
    );
    invoke(dirty, json!({"session":id,"dirty":true}))?;
    assert!(invoke(dirty, json!({"session":"old","dirty":false})).is_err());
    assert!(store.try_exit_lock().is_some_and(|guard| guard.dirty));
    let mut edit = json!({"session":id,"index":0,"revision":0,"text":"invalid"});
    assert!(invoke(update, edit.clone()).is_err_and(|e| e.contains("vias.drl")));
    edit["text"] = json!(original.replace("X1.000", "X3.000"));
    let result = invoke(update, edit.clone())?;
    assert_eq!(result["revision"], 1);
    assert_eq!(result["geometry"]["primitives"][0]["position"]["x"], 3.0);
    assert!(invoke(update, edit).is_err());
    assert!(
        invoke(
            "save_gerber_source",
            json!({"session":id,"index":0,"revision":0})
        )
        .is_err()
    );
    invoke(dirty, json!({"session":id,"dirty":false}))?;
    app.state::<ExitPending>().0.store(true, Ordering::Release);
    assert!(invoke(dirty, json!({"session":id,"dirty":true})).is_err());
    assert!(store.try_exit_lock().is_some_and(|guard| !guard.dirty));
    invoke("close_gerber_layers", json!({"session":id}))?;
    assert!(invoke(read, json!({"session":id,"index":0})).is_err());
    Ok(())
}
