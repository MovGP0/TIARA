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
    let layers = load(vec![path])?;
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
    let payload = serde_json::to_value(&layers)?;
    assert_eq!(payload[0]["polarity"], "negative");
    assert_eq!(payload[1]["kind"], "drill");
    assert!(payload[1].get("polarity").is_none());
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
    let layers = load(vec![drill.clone(), copper.clone()])?;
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
