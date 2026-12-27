use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

// Unknown clauses intentionally exercise the source-preserving writer. Keep
// these separate from the standards-only fixture handed to KiCad below.
const EXTENDED: &str = r#"# Archive heading (symbol "NotAnItem")
(kicad_symbol_lib
  (version 20241209) (generator "Fixture") (generator_version "7.0.1")
  (vendor_header (name "Ω") (flags 1 2))
  (symbol "Channel"
    (property  "Description" # Preserve the field formatting
      "Original" (at -1.27 2.54 90) (future_style "x"))
    (vendor_payload (property "Description" "Original") (data "x ) ( y"))
    (symbol "Channel_1_1" (pin input line (at -5 0 0) (length 2) (name "IN") (number "1")))
  )
  # Keep both the interleaved record and its nested symbol
  (vendor_index (symbol "NotAComponent") (memo "Channel"))
  (symbol "Unused" (property "Description" "retired"))
  # This is library metadata, not part of Unused
  (vendor_footer (opaque "tail") (format 3))
)
# End of library
"#;

const SPARE: &str = r#"(symbol "Spare" (extends "Channel") (vendor_part "008"))"#;
const UPDATED: &str = "Edited jumper Ω";

fn replace_description(store: &Store, library: &str, first: usize) -> Result<usize, String> {
    let mut definition = store.definition(first)?;
    let description = definition
        .fields
        .iter_mut()
        .find(|f| f.name == "Description")
        .ok_or("Missing description")?;
    assert_eq!(description.value, "Original");
    UPDATED.clone_into(&mut description.value);
    let edit = Edit {
        action: "replace".into(),
        id: Some(first),
        text: Some(definition.text),
        fields: Some(definition.fields),
        name: None,
    };
    Ok(store.change(library, first, &edit)?.id)
}

#[test]
fn modern_export_keeps_original_bytes_and_only_changes_the_edited_property() -> TestResult {
    let fixture = Fixture::new()?;
    let database = fixture.0.join("symbols-v1");
    let original = format!("\u{feff}{}", EXTENDED.replace('\n', "\r\n"));
    fixture.write("Signals.kicad_sym", &original)?;
    let file = fixture.0.join("Signals.kicad_sym");
    let id = Store::new(database.clone()).import(&file, None)?;
    fs::remove_file(&file)?;

    let store = Store::new(database.clone());
    let untouched = fixture.0.join("Unedited.kicad_sym");
    store.symbols()?.export("Signals", id, &untouched)?;
    assert_eq!(fs::read(&untouched)?, original.as_bytes());
    assert_eq!(store.find("", 0, false, true, Some("Signals"))?.total, 2);
    let revision = replace_description(&store, "Signals", id)?;
    drop(store);

    let store = Store::new(database);
    let destination = fixture.0.join("Edited.kicad_sym");
    let db = store.symbols()?;
    assert!(db.export("Signals", id, &destination).is_err());
    assert!(!destination.exists());
    db.export("Signals", revision, &destination)?;
    // The identical string in the nested vendor property must not change.
    assert_eq!(
        fs::read_to_string(&destination)?,
        original.replacen("Original", UPDATED, 1)
    );
    let copy = store.import(&destination, None)?;
    assert_eq!(
        store.definition(copy)?.fields,
        store.definition(revision)?.fields
    );
    assert!(!file.exists());
    Ok(())
}

#[test]
fn add_delete_and_rename_retain_root_extensions_after_restart() -> TestResult {
    let fixture = Fixture::new()?;
    let database = fixture.0.join("symbols-v1");
    let original = EXTENDED.replace('\n', "\r\n");
    fixture.write("Signals.kicad_sym", &original)?;
    let file = fixture.0.join("Signals.kicad_sym");
    let store = Store::new(database.clone());
    let id = store.import(&file, None)?;
    fs::remove_file(&file)?;
    let revision = replace_description(&store, "Signals", id)?;
    let add = Edit {
        action: "add".into(),
        id: None,
        text: Some(SPARE.into()),
        fields: None,
        name: None,
    };
    let added = store.change("Signals", revision, &add)?;
    assert_eq!(store.definition(added.id)?.text, SPARE);
    let db = store.symbols()?;
    let delete = Edit {
        action: "delete".into(),
        id: Some(
            db.lookup("Signals", "Unused")?
                .ok_or("Missing old symbol")?,
        ),
        text: None,
        fields: None,
        name: None,
    };
    let first = db
        .lookup("Signals", "Channel")?
        .ok_or("Missing first symbol")?;
    let deleted = store.change("Signals", first, &delete)?;
    let rename = Edit {
        action: "rename".into(),
        id: None,
        text: None,
        fields: None,
        name: Some("Renamed".into()),
    };
    let renamed = store.change("Signals", deleted.id, &rename)?;
    drop(db);
    drop(store);

    let store = Store::new(database);
    assert_eq!(renamed.name, "Renamed");
    let destination = fixture.0.join("Exported.kicad_sym");
    store
        .symbols()?
        .export("Renamed", renamed.id, &destination)?;
    let edited = fs::read_to_string(&destination)?;
    assert_eq!(edited.matches(SPARE).count(), 1);
    // Allow whitespace at the insertion and deletion sites. Every other
    // line, including embedded whitespace and comments, stays verbatim.
    let expected = original.replacen("Original", UPDATED, 1).replace(
        r#"(symbol "Unused" (property "Description" "retired"))"#,
        "",
    );
    let lines = |text: &str| {
        text.lines()
            .filter(|line| !line.trim().is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(lines(&edited.replace(SPARE, "")), lines(&expected));
    assert!(
        edited.contains(
            "# Keep both the interleaved record and its nested symbol\r\n  (vendor_index"
        )
    );
    assert!(edited.contains("# This is library metadata, not part of Unused\r\n  (vendor_footer"));
    let copy = store.import(&destination, None)?;
    let db = store.symbols()?;
    assert_eq!(db.lookup("Exported", "Channel")?, Some(copy));
    assert_eq!(db.lookup("Exported", "Unused")?, None);
    let spare = db
        .lookup("Exported", "Spare")?
        .ok_or("Missing new symbol")?;
    assert_eq!(placement(&store.item(spare)?, 1, 1)?.pins, ["1"]);
    assert_eq!(
        store
            .find("Edited jumper", 0, false, true, Some("Exported"))?
            .total,
        2
    );
    Ok(())
}

const STANDARD: &str = r#"(kicad_symbol_lib
  (version 20241209)
  (generator "TIARA")
  (symbol "JumperPair"
    (pin_names (offset 0.254)) (exclude_from_sim no) (in_bom yes) (on_board yes)
    (property "Reference" "J" (at 0 3.81 0) (effects (font (size 1.27 1.27))))
    (property "Value" "JumperPair" (at 0 -3.81 0) (effects (font (size 1.27 1.27))))
    (property "Description" "Original" (at 0 0 0) (effects (font (size 1.27 1.27)) (hide yes)))
    (symbol "JumperPair_0_1"
      (rectangle (start -2.54 1.27) (end 2.54 -1.27) (stroke (width 0.254) (type default)) (fill (type none))))
    (symbol "JumperPair_1_1"
      (pin passive line (at -5.08 0 0) (length 2.54)
        (name "A" (effects (font (size 1 1)))) (number "1" (effects (font (size 1 1)))))
      (pin passive line (at 5.08 0 180) (length 2.54)
        (name "B" (effects (font (size 1 1)))) (number "2" (effects (font (size 1 1)))))
    )
  )
)
"#;

#[test]
fn synthetic_edited_library_survives_kicad_upgrade() -> TestResult {
    let Some(cli) = std::env::var_os("TIARA_TEST_KICAD_CLI") else {
        return Ok(());
    };
    let fixture = Fixture::new()?;
    fixture.write("Connectors.kicad_sym", STANDARD)?;
    let source = fixture.0.join("Connectors.kicad_sym");
    let store = Store::new(fixture.0.join("symbols-v1"));
    let first = store.import(&source, None)?;
    fs::remove_file(source)?;
    let revision = replace_description(&store, "Connectors", first)?;
    let exported = fixture.0.join("Exported.kicad_sym");
    store.symbols()?.export("Connectors", revision, &exported)?;
    let upgraded = fixture.0.join("Upgraded.kicad_sym");
    let output = std::process::Command::new(cli)
        .args(["sym", "upgrade", "--force", "--output"])
        .arg(&upgraded)
        .arg(&exported)
        .output()?;
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let verified = store.import(&upgraded, None)?;
    assert!(
        store
            .definition(verified)?
            .fields
            .iter()
            .any(|field| field.name == "Description" && field.value == UPDATED)
    );
    assert_eq!(placement(&store.item(verified)?, 1, 1)?.pins, ["1", "2"]);
    Ok(())
}
