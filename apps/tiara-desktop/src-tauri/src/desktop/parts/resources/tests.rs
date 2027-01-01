use super::*;
use std::fs;

type TestResult = Result<(), Box<dyn std::error::Error>>;

// Short synthetic byte strings. Verification never opens a viewer or installs a font.
const SYMBOLS: &str = r#"(kicad_symbol_lib (version 20241209)
 (symbol "Base" (property "Reference" "U") (property "Value" "Base")
  (property "Datasheet" "kicad-embed://Demo.pdf")
  (symbol "Base_1_1" (pin input line (at 0 0 0)(length 2.54)(name "A")(number "1")))
  (embedded_files
   (file (name "Demo.pdf") (type datasheet) (data |KLUv/SAPeQAAJVBERi0xLjQKJSVFT0YK|) (checksum "F06A941638FECE3C849D7E2A34BE19A8"))
   (file (name "Demo.ttf") (type font) (data |KLUv/SAMYQAAZm9udCBmaXh0dXJl|) (checksum "3541F9B10ED8F9005E837B4390C4AE5F"))))
 (symbol "Derived" (extends "Base") (property "Value" "Derived")))"#;

#[test]
fn embedded_files_survive_database_restart_export_and_inheritance() -> TestResult {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("Demo.kicad_sym");
    let db = dir.path().join("db");
    fs::write(&path, SYMBOLS)?;
    let store = Store::new(db.clone());
    store.import(&path, None)?;
    drop(store);
    fs::remove_file(&path)?;
    let store = Store::new(db);
    let list = store.find("Derived", 0, false, true, Some("Demo"))?;
    let id = list.rows[0].id;
    assert!(store.item(id)?.resources.is_empty());
    let detail = store.detail(id)?;
    assert_eq!(detail.resources.len(), 2);
    assert_eq!(detail.links[0].status, "Embedded");
    let wire = serde_json::to_string(&detail)?;
    assert!(wire.contains("Demo.ttf"));
    assert!(!wire.contains("KLUv/"));
    let files = selected(&store, id, 0)?;
    let pdf = find(&files, "kicad-embed://Demo.pdf", "datasheet")?;
    let font = find(&files, "kicad-embed://Demo.ttf", "font")?;
    assert_eq!(files[font].decode()?, b"font fixture");
    assert!(find(&files, "kicad-embed://Demo.ttf", "model").is_err());
    assert!(find(&files, "kicad-embed://../Demo.pdf", "datasheet").is_err());
    assert!(selected(&store, id, 2).is_err());
    assert!(!dir.path().join("Demo.pdf").exists());
    let copy = dir.path().join("Copy.pdf");
    save(&files[pdf], &copy)?;
    assert_eq!(fs::read(&copy)?, b"%PDF-1.4\n%%EOF\n");
    fs::write(&copy, "existing")?;
    assert!(save(&files[pdf], &copy).is_err());
    assert_eq!(fs::read(&copy)?, b"existing");
    assert!(save(&files[pdf], &copy.with_extension("exe")).is_err());
    let catalogue = store.symbols()?;
    let export = dir.path().join("Export.kicad_sym");
    let revision = catalogue.libraries()?[0].revision;
    for format in ["schlib", "ddb"] {
        let report = catalogue.preview(
            "Demo",
            revision,
            crate::desktop::parts::LibraryFormat::parse(format)?,
        )?;
        assert!(
            report
                .warnings
                .iter()
                .any(|message| message.starts_with("Embedded KiCad"))
        );
    }
    catalogue.export("Demo", revision, &export)?;
    let fresh = store.import(&export, None)?;
    let restored = selected(&store, fresh, 0)?;
    assert_eq!(restored, files);
    Ok(())
}

#[test]
fn failed_verification_never_writes_or_hides_other_attachments() -> TestResult {
    let dir = tempfile::tempdir()?;
    let source = SYMBOLS.replace("F06A9416", "006A9416");
    let tree = tiara_kicad_sexpr::parse(source.as_bytes(), "kicad_symbol_lib")?;
    let files = resources(tree.need("symbol")?)?;
    let pdf = find(&files, "kicad-embed://Demo.pdf", "datasheet")?;
    let font = find(&files, "kicad-embed://Demo.ttf", "font")?;
    assert!(save(&files[pdf], &dir.path().join("failed.pdf")).is_err());
    assert_eq!(fs::read_dir(dir.path())?.count(), 0);
    assert_eq!(files[font].decode()?, b"font fixture");
    Ok(())
}
