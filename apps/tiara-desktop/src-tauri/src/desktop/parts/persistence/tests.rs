use super::super::Asset;
use super::*;
use tiara_format_kicad_symbol::Symbols;
use tiara_format_ports::Import;

fn gate() -> Result<Component> {
    let source = br#"(kicad_symbol_lib(version 20241209)(symbol "Gate"
        (property "Footprint" "Sockets:DIP")(property "MPN" "ABC")
        (property "Sim.Library" "test.lib")(property "Sim.Pins" "1=in 2=out")
        (symbol "Gate_1_1" (pin input line (at -5 0 0) (length 2) (name "In") (number "1"))
            (pin output line (at 5 0 180) (length 2) (name "Out") (number "2")))))"#;
    Symbols
        .import(source)
        .map_err(error)?
        .pop()
        .ok_or_else(|| "Missing gate".into())
}

#[test]
fn persisted_symbol_search_reads_pages_and_only_decodes_requested_bodies() -> Result<()> {
    let temp = tempfile::tempdir().map_err(error)?;
    let path = temp.path().join("symbols with spaces");
    let source = temp.path().join("logic.kicad_sym");
    let gate = gate()?;
    let db = SymbolStore::open(&path)?;
    let first = db.import("Logic", &source, temp.path(), |emit| {
        for i in 0..235 {
            let mut symbol = gate.clone();
            symbol.name = format!("Gate-{i:03}");
            emit(symbol, "(symbol \"Gate\")", 20_241_209)?;
        }
        Ok(())
    })?;
    let other = db.import("Second", &source, temp.path(), |emit| {
        emit(gate.clone(), "(symbol \"Gate\")", 20_241_209)
    })?;
    drop(db);
    let db = SymbolStore::open(&path)?;
    let all = db.search("", None, 0, 500)?;
    assert_eq!(all.total, 236);
    assert_eq!(all.rows.len(), 100);
    assert_eq!(db.search("gate", None, 0, 0)?.total, 236);
    let page = db.search(" aBc   dip ", Some("Logic"), 200, 100)?;
    assert_eq!(page.total, 235);
    assert_eq!(page.rows.len(), 35);
    assert_eq!(page.rows[0].id, first + 200);
    assert_eq!(page.rows[34].name, "Gate-234");
    assert_eq!(db.lookup("Logic", "Gate-234")?, Some(first + 234));
    assert_eq!(db.offset(other)?, 235);
    assert_eq!(db.search("'; DELETE part_head; --", None, 0, 100)?.total, 0);
    assert_eq!(db.search("Second", None, 0, 100)?.total, 1);
    let item = db.item(other)?;
    let Asset::Symbol(actual) = item.asset else {
        return Err("Expected loaded component.".into());
    };
    assert_eq!(actual, gate);
    assert_eq!(item.root, temp.path());
    Ok(())
}

#[test]
fn failed_stream_keeps_original_and_successful_replacement_invalidates_saved_ids() -> Result<()> {
    let temp = tempfile::tempdir().map_err(error)?;
    let path = temp.path().join("cache");
    let source = temp.path().join("source");
    let db = SymbolStore::open(&path)?;
    let symbol = gate()?;
    let original = db.import("Gates", &source, temp.path(), |emit| {
        emit(symbol.clone(), "(symbol \"Gate\")", 20_241_209)
    })?;
    let staged = db.import("Gates", &source, temp.path(), |emit| {
        for i in 0..140 {
            let mut part = symbol.clone();
            part.name = format!("Staged-{i}");
            emit(part, "(symbol \"Gate\")", 20_241_209)?;
        }
        assert_eq!(db.search("Staged", None, 0, 100)?.total, 0);
        assert_eq!(db.search("", None, 0, 100)?.total, 1);
        Err("parser failed".into())
    });
    assert_eq!(staged, Err("parser failed".into()));
    assert!(
        db.import("Gates", &path, temp.path(), |emit| emit(
            symbol.clone(),
            "(symbol \"Gate\")",
            20_241_209
        ))
        .is_err()
    );
    assert!(
        db.import("Gates", &source, temp.path(), |emit| {
            emit(symbol.clone(), "(symbol \"Gate\")", 20_241_209)?;
            emit(symbol.clone(), "(symbol \"Gate\")", 20_241_209)
        })
        .is_err()
    );
    assert_eq!(db.lookup("Gates", "Gate")?, Some(original));
    let replacement = db.import("Gates", &source, temp.path(), |emit| {
        emit(symbol.clone(), "(symbol \"Gate\")", 20_241_209)
    })?;
    assert!(replacement > original);
    assert!(db.item(original).is_err());
    assert_eq!(db.offset(replacement)?, 0);
    db.remove("Gates", replacement)?;
    drop(db);
    let db = SymbolStore::open(&path)?;
    assert!(db.libraries()?.is_empty());
    assert!(db.item(replacement).is_err());
    let last = db.import("Gates", &source, temp.path(), |emit| {
        emit(symbol, "(symbol \"Gate\")", 20_241_209)
    })?;
    assert!(last > replacement);
    Ok(())
}

/// Exercise a real collection without distributing fixtures or modifying the
/// user's saved libraries. Set `TIARA_TEST_SYMBOL_FILE` to a `.kicad_sym` file.
#[test]
fn import_external_library_and_reopen_from_disk() -> Result<()> {
    let Some(source) = std::env::var_os("TIARA_TEST_SYMBOL_FILE").map(PathBuf::from) else {
        return Ok(());
    };
    let temp = tempfile::tempdir().map_err(error)?;
    let path = temp.path().join("symbols");
    let root = source.parent().ok_or("Missing source directory")?;
    let db = SymbolStore::open(&path)?;
    let start = std::time::Instant::now();
    let mut count = 0;
    let first = db.import("Example", &source, root, |emit| {
        Symbols::visit_definitions(&source, &mut |component, raw, version| {
            count += 1;
            emit(component, raw, version)
        })
    })?;
    eprintln!("Imported {count} symbols in {:?}", start.elapsed());
    drop(db);
    let db = SymbolStore::open(&path)?;
    let last = db.search("", None, count - 1, 100)?;
    assert_eq!(last.total, count);
    assert_eq!(last.rows.len(), 1);
    let row = &last.rows[0];
    assert_eq!(row.id, first + count - 1);
    let query = row
        .name
        .split_whitespace()
        .next()
        .ok_or("Empty symbol name")?;
    let start = std::time::Instant::now();
    let hits = db.search(query, Some("Example"), 0, 100)?;
    eprintln!("Filtered {count} symbols in {:?}", start.elapsed());
    assert!(hits.total > 0);
    assert_eq!(db.lookup("Example", &row.name)?, Some(row.id));
    assert_eq!(db.item(row.id)?.name, row.name);
    Ok(())
}

#[test]
fn edits_preserve_aliases_and_export_reopens_without_the_input() -> Result<()> {
    use super::super::Edit;
    let temp = tempfile::tempdir().map_err(error)?;
    let source = temp.path().join("original.kicad_sym");
    let dest = temp.path().join("export.kicad_sym");
    let base = r#"(symbol "Base" (property "Description" "original")
        (symbol "Base_1_1" (pin input line (at 0 0 0) (length 1) (name "In") (number "1"))))"#;
    let alias = r#"(symbol "Alias" (extends "Base"))"#;
    std::fs::write(
        &source,
        format!("(kicad_symbol_lib (version 20241209) {alias} {base})"),
    )
    .map_err(error)?;
    let path = temp.path().join("db");
    let db = SymbolStore::open(&path)?;
    let import = |db: &SymbolStore| {
        db.import("Original", &source, temp.path(), |emit| {
            Symbols::visit_definitions(&source, emit)
        })
    };
    let first = import(&db)?;
    let change =
        |db: &SymbolStore, name: &str, rev, action: &str, id: Option<usize>, text: Option<&str>| {
            db.change(
                name,
                rev,
                &Edit {
                    action: action.into(),
                    id,
                    text: text.map(str::to_owned),
                    fields: None,
                    name: Some("Copy".into()),
                },
                &mut |_, _| Ok(()),
            )
        };
    assert!(change(&db, "Original", first, "delete", Some(first + 1), None).is_err());
    assert_eq!(db.definition(first)?, alias);
    assert_eq!(db.definition(first + 1)?, base);
    let revised = base.replace("original", "updated");
    let (_, selected) = change(
        &db,
        "Original",
        first,
        "replace",
        Some(first + 1),
        Some(&revised),
    )?;
    let revision = selected - 1;
    assert!(db.definition(first).is_err());
    assert_eq!(db.search("updated", None, 0, 100)?.total, 2);
    assert!(db.remove("Original", first).is_err());
    assert!(db.export("Original", first, &dest).is_err());
    assert!(import(&db).is_err());
    std::fs::remove_file(&source).map_err(error)?;
    drop(db);
    let db = SymbolStore::open(&path)?;
    assert!(db.libraries()?[0].edited);
    assert!(db.export("Original", revision, &source).is_err());
    let (_, added) = change(
        &db,
        "Original",
        revision,
        "add",
        None,
        Some(r#"(symbol "Spare")"#),
    )?;
    assert_eq!(db.lookup("Original", "Spare")?, Some(added));
    let (_, old) = change(&db, "Original", added - 2, "delete", Some(added), None)?;
    let (name, rev) = change(&db, "Original", old, "rename", None, None)?;
    assert_eq!(name, "Copy");
    assert_eq!(db.lookup("Original", "Base")?, None);
    db.export("Copy", rev, &dest)?;
    assert!(db.export("Copy", rev, &dest).is_err());
    let bytes = std::fs::read(dest).map_err(error)?;
    let parts = Symbols.import(&bytes).map_err(error)?;
    assert_eq!(parts.len(), 2);
    for part in parts {
        assert_eq!(part.field("Description"), "updated");
        assert_eq!(part.pins.len(), 1);
    }
    Ok(())
}

#[test]
fn desktop_can_release_the_last_reference_on_an_async_worker() -> Result<()> {
    let temp = tempfile::tempdir().map_err(error)?;
    let store = SymbolStore::open(temp.path())?;
    tauri::async_runtime::block_on(async move { drop(store) });
    drop(SymbolStore::open(temp.path())?);
    Ok(())
}

/// Exercise a third-party reader when the caller provides `KiCad` CLI.
#[test]
fn kicad_can_render_an_edited_database_export() -> Result<()> {
    let Some(cli) = std::env::var_os("TIARA_TEST_KICAD_CLI") else {
        return Ok(());
    };
    let temp = tempfile::tempdir().map_err(error)?;
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Device.kicad_sym");
    let db = SymbolStore::open(&temp.path().join("db"))?;
    let revision = db.import("Device", &source, temp.path(), |emit| {
        Symbols::visit_definitions(&source, emit)
    })?;
    let id = db.lookup("Device", "R")?.ok_or("Missing resistor")?;
    let text = db.definition(id)?;
    let mut fields = Symbols::definition_fields(&text)?;
    fields.push(tiara_parts::Field {
        name: "TIARA test".into(),
        value: "1 kΩ \"local\"".into(),
    });
    let edit = super::super::Edit {
        action: "replace".into(),
        id: Some(id),
        text: Some(text),
        fields: Some(fields),
        name: None,
    };
    db.change("Device", revision, &edit, &mut |_, _| Ok(()))?;
    let dest = temp.path().join("Edited.kicad_sym");
    db.export("Device", db.libraries()?[0].revision, &dest)?;
    let output = std::process::Command::new(cli)
        .args(["sym", "export", "svg", "--symbol", "R", "--output"])
        .arg(temp.path())
        .arg(&dest)
        .output()
        .map_err(error)?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        std::fs::read_dir(temp.path())
            .map_err(error)?
            .flatten()
            .any(|f| f.path().extension().is_some_and(|ext| ext == "svg"))
    );
    Ok(())
}

/// Optional end-to-end folder benchmark. Keep the desktop's real app data
/// separate even when testing an entire user-provided library collection.
#[test]
fn import_external_collection_and_query_after_restart() -> Result<()> {
    let Some(source) = std::env::var_os("TIARA_TEST_SYMBOL_FOLDER").map(PathBuf::from) else {
        return Ok(());
    };
    let temp = tempfile::tempdir().map_err(error)?;
    let path = temp.path().join("symbols");
    let store = super::super::Store::new(path.clone());
    let start = std::time::Instant::now();
    let first = store.import(&source.canonicalize().map_err(error)?, None)?;
    let count = store
        .symbols()?
        .libraries()?
        .iter()
        .map(|g| g.count)
        .sum::<usize>();
    assert!(store.get()?.items.is_empty());
    eprintln!("Imported {count} symbols in {:?}", start.elapsed());
    drop(store);
    let store = super::super::Store::new(path);
    let detail = store.item(first)?;
    let page = store.find("", count - 1, false, true, None)?;
    assert_eq!(page.total, count);
    assert_eq!(page.rows.len(), 1);
    let start = std::time::Instant::now();
    let filtered = store.find(&detail.name, 0, false, true, None)?;
    eprintln!("Filtered {count} symbols in {:?}", start.elapsed());
    assert_eq!(filtered.rows[0].id, first);
    Ok(())
}
