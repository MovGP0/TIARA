use super::{MAX_DECODED, MAX_FILES, MAX_FOOTPRINT, PreparedModel};
use crate::resources;
use std::{
    fs,
    io::{self, Result},
    process::Command,
};
use tiara_kicad_sexpr::parse;

const BOX: &[u8] = b"#VRML V2.0 utf8\nShape { geometry Box { size 1 1 1 } }\n";
const PLATE: &[u8] = b"solid Plate\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 1 1 0\nendloop\nendfacet\nendsolid Plate\n";
const FOOTPRINT: &str = r#"(footprint "Example"
  (version 20240108) (generator "TIARA") (layer "F.Cu")
  (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu" "F.Mask"))
  (model "kicad-embed://Box.wrl" (offset (xyz 1 2 3)))
  (model "kicad-embed://Plate.stl" (scale (xyz 1 1 2)))
)"#;

fn two_models() -> Result<String> {
    let source = PreparedModel::new("Box.wrl", BOX)?.embed(FOOTPRINT)?;
    PreparedModel::new("Plate.stl", PLATE)?.embed(&source)
}

fn check_models(source: &str) -> Result<()> {
    let root = parse(source.as_bytes(), "footprint")?;
    let list = resources(&root)?;
    assert_eq!(list.len(), 2);
    assert_eq!(root.children("embedded_files").count(), 1);
    for (name, data) in [("Box.wrl", BOX), ("Plate.stl", PLATE)] {
        let uri = format!("kicad-embed://{name}");
        let record = list
            .iter()
            .find(|r| r.name == name)
            .ok_or_else(|| io::Error::other("Missing model resource"))?;
        assert_eq!(record.kind, "model");
        assert_eq!(record.decode()?, data);
        assert!(
            root.children("model")
                .any(|n| n.at(1) == Some(uri.as_str()))
        );
    }
    Ok(())
}

#[test]
fn attaches_once_and_reuses_all_identical_references() -> Result<()> {
    let source = two_models()?;
    check_models(&source)?;
    assert!(source.contains("b06eb69af003e2a1cc0e70e8833473a5dff8f0a4487d65fb96a5e79cc6e1b179"));
    let repeated = source.replace("(pad ", "(model \"kicad-embed://Box.wrl\") (pad ");
    assert_eq!(
        PreparedModel::new("Box.wrl", BOX)?.embed(&repeated)?,
        repeated
    );
    Ok(())
}

#[test]
fn existing_resources_comments_and_unrelated_paths_are_byte_preserved() -> Result<()> {
    let original = "(file (name \"notes.pdf\") (type datasheet) (data |?==|))";
    let header = format!("\u{feff}; μ )\r\n(footprint Ω (embedded_files # )\r\n  {original}");
    let tail = ") (model \"kicad-embed://Box.wrl\") (model \"local.stp\")) ; end )";
    let source = format!("{header}{tail}");
    let written = PreparedModel::new("Box.wrl", BOX)?.embed(&source)?;
    assert!(written.starts_with(&header));
    assert!(written.ends_with(tail));
    assert!(!written.replace("\r\n", "").contains('\n'));
    let root = parse(written.as_bytes(), "footprint")?;
    let list = resources(&root)?;
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].name, "notes.pdf");
    assert_eq!(list[1].decode()?, BOX);
    Ok(())
}

#[test]
fn rejects_collisions_with_wrong_case_kind_or_corrupt_data() -> Result<()> {
    let model = PreparedModel::new("Box.wrl", BOX)?;
    let saved = model.embed(FOOTPRINT)?;
    let different = PreparedModel::new("Box.wrl", PLATE)?;
    assert!(different.embed(&saved).is_err());
    for bad in [
        saved.replace("(name \"Box.wrl", "(name \"BOX.WRL"),
        saved.replace("(type model)", "(type font)"),
        saved.replace("(data |", "(data |?"),
        saved.replace("(embedded_files", "(embedded_files) (embedded_files"),
    ] {
        assert!(model.embed(&bad).is_err());
    }
    Ok(())
}

#[test]
fn rejects_paths_mismatched_references_and_non_library_roots() -> Result<()> {
    for name in [
        "",
        "../box.wrl",
        "dir\\box.wrl",
        "CON.stp",
        "Q?.stl",
        "${ROOT}.wrl",
        "$(ROOT).step",
        "x\") (model x",
        "trailing.",
    ] {
        assert!(PreparedModel::new(name, BOX).is_err());
    }
    let model = PreparedModel::new("Box.wrl", BOX)?;
    for invalid in [
        FOOTPRINT.replace("Box.wrl", "box.wrl"),
        FOOTPRINT.replace("kicad-embed://Box.wrl", "Box.wrl"),
        FOOTPRINT.replace("(footprint", "(kicad_pcb"),
        FOOTPRINT.replace("(version", "(at 2 3) (version"),
        FOOTPRINT.replace("(version", "(transform (rotate 45)) (version"),
        "(footprint X (other (model \"kicad-embed://Box.wrl\")))".into(),
    ] {
        assert!(model.embed(&invalid).is_err());
    }
    Ok(())
}

#[test]
fn writer_obeys_resource_and_document_budgets() -> Result<()> {
    assert!(PreparedModel::new("Box.wrl", &[]).is_err());
    assert!(PreparedModel::new("Box.wrl", &vec![0; MAX_DECODED + 1]).is_err());
    let model = PreparedModel::new("Box.wrl", BOX)?;
    let padded = format!("{FOOTPRINT}{}", " ".repeat(MAX_FOOTPRINT - FOOTPRINT.len()));
    assert!(model.embed(&padded).is_err());
    let files = (0..MAX_FILES)
        .map(|i| format!("(file (name x{i}))"))
        .collect::<Vec<_>>()
        .join(" ");
    let full = FOOTPRINT.replace("(layer", &format!("(embedded_files {files}) (layer"));
    assert!(model.embed(&full).is_err());
    // Two single-segment frame headers advertising 32 MiB each exhaust
    // the total budget. Save-time checks should not inflate unrelated data.
    let advertised = "(embedded_files (file (name a) (data |KLUv/aAAAAAC|)) (file (name b) (data |KLUv/aAAAAAC|)))";
    let exhausted = FOOTPRINT.replace("(layer", &format!("{advertised} (layer"));
    let parsed = parse(exhausted.as_bytes(), "footprint")?;
    assert_eq!(resources(&parsed)?.len(), 2);
    assert!(model.embed(&exhausted).is_err());
    Ok(())
}

#[test]
fn kicad_library_upgrade_retains_both_model_payloads() -> Result<()> {
    let Some(cli) = std::env::var_os("TIARA_TEST_KICAD_CLI") else {
        return Ok(());
    };
    let folder = tempfile::tempdir()?;
    let input = folder.path().join("Input.pretty");
    let output = folder.path().join("Output.pretty");
    fs::create_dir(&input)?;
    fs::write(input.join("Example.kicad_mod"), two_models()?)?;
    let command = Command::new(cli)
        .args(["fp", "upgrade", "--force", "-o"])
        .arg(&output)
        .arg(&input)
        .output()?;
    assert!(command.status.success(), "{command:?}");
    let saved = fs::read_to_string(output.join("Example.kicad_mod"))?;
    check_models(&saved)?;
    assert_eq!(
        PreparedModel::new("Plate.stl", PLATE)?.embed(&saved)?,
        saved
    );
    Ok(())
}
