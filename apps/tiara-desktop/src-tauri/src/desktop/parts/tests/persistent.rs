use super::*;
use tiara_circuit::schematic_document::Point;
use tiara_parts::database::Part;

#[test]
fn saved_table_symbols_and_placed_parts_survive_source_removal() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("symbols-v1");
    let session = Store::new(path.clone());
    let table = session.import(&fixture.0.join("sym-lib-table"), None)?;
    let Load::File(file, alias, kind) = session.get()?.source(table)? else {
        return Err("Missing symbol source.".into());
    };
    let id = session.import(&file, Some((&alias, kind)))?;
    assert!(id >= persistence::FIRST_ID);
    assert_eq!(session.get()?.items.len(), 1);
    assert_eq!(session.offset(id)?, 1);
    let variant_of_gate = |name: &str| Part {
        key: name.into(),
        library: "Logic".into(),
        symbol: "Gate".into(),
        fields: Vec::new(),
        exclude_bom: None,
        exclude_board: None,
        exclude_sim: None,
    };
    assert!(
        session
            .add_parts("Logic", vec![variant_of_gate("Gate")])
            .is_err()
    );
    let variant = session.add_parts("Inventory", vec![variant_of_gate("Custom")])?;
    fixture.write(
        "Inventory.kicad_sym",
        r#"(kicad_symbol_lib(version 20241209)(symbol "Custom"))"#,
    )?;
    assert!(
        session
            .import(&fixture.0.join("Inventory.kicad_sym"), None)
            .is_err()
    );
    assert_eq!(placement(&session.item(variant)?, 1, 1)?.pins, ["1", "2"]);
    assert_eq!(session.find("", 0, false, true, None)?.total, 1);
    assert_eq!(session.find("", 0, false, false, None)?.total, 3);
    drop(session);
    fs::remove_file(file).map_err(|why| why.to_string())?;
    let store = Store::new(path);
    let page = store.find("logic aBc", 0, false, true, Some("Logic"))?;
    assert_eq!(page.total, 1);
    assert_eq!(page.rows[0].id, id);
    assert_eq!(store.offset(id)?, 0);
    assert!(store.item(variant).is_err());
    let footprint = store.import(&fixture.0.join("Sockets.pretty"), None)?;
    assert_eq!(store.offset(footprint)?, 0);
    assert_eq!(store.detail(id)?.footprint_id, Some(footprint));
    assert_eq!(store.detail(id)?.links[0].status, "Available");
    assert_eq!(store.compare(id, footprint)?.name, "DIP");
    let mut editor = crate::Editor::default();
    let placed = editor.place_model(&placement(&store.item(id)?, 1, 1)?, Point::new(0, 0))?;
    assert_eq!(placed.parts[0].pins.len(), 2);
    let document = fixture.0.join("gate.tsm");
    editor.save(&document)?;
    store.remove("Logic", id)?;
    assert!(store.item(id).is_err());
    assert_eq!(
        crate::Editor::default().open(&document)?.parts,
        placed.parts
    );
    Ok(())
}

#[test]
fn nickname_root_and_search_index_survive_reopen_conflict_and_refresh() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let database = fixture.0.join("symbols-v1");
    let source = fixture.0.join("chips.kicad_sym");
    let alias = Some(("Logic", Kind::Symbol));
    let first = {
        let session = Store::new(database.clone());
        session.import(&source, alias)?
    };
    let store = Store::new(database.clone());
    let search = |store: &Store, query: &str| store.find(query, 0, false, true, Some("Logic"));
    assert_eq!(search(&store, "gate abc")?.rows[0].id, first);
    assert_eq!(store.item(first)?.root, fixture.0);

    fixture.write(
        "other.kicad_sym",
        r#"(kicad_symbol_lib(version 20241209)(symbol "Other"))"#,
    )?;
    let other = fixture.0.join("other.kicad_sym");
    assert!(
        store
            .import(&other, alias)
            .is_err_and(|e| e.contains("different library named Logic"))
    );
    assert_eq!(search(&store, "abc")?.total, 1);
    assert_eq!(search(&store, "Other")?.total, 0);

    let text = fs::read_to_string(&source).map_err(|why| why.to_string())?;
    fixture.write("chips.kicad_sym", &text.replace("ABC", "Updated-923"))?;
    let refreshed = store.import(&source, alias)?;
    assert_ne!(first, refreshed);
    drop(store);
    let reopened = Store::new(database);
    assert!(reopened.item(first).is_err());
    assert_eq!(search(&reopened, "abc")?.total, 0);
    assert_eq!(search(&reopened, "923 GATE")?.rows[0].id, refreshed);
    assert_eq!(reopened.item(refreshed)?.root, fixture.0);
    Ok(())
}

#[test]
fn collection_distinguishes_files_and_pages_across_transient_entries() -> Result<(), String> {
    use std::fmt::Write as _;
    let fixture = Fixture::new()?;
    let collection = fixture.0.join("CERN");
    fs::create_dir(&collection).map_err(|why| why.to_string())?;
    let mut library = String::from("(kicad_symbol_lib(version 20241209)");
    for index in 0..PAGE_SIZE {
        write!(library, r#"(symbol "Part{index}")"#).map_err(|why| why.to_string())?;
    }
    library.push(')');
    fixture.write("CERN/A.kicad_sym", &library)?;
    fixture.write("CERN/B.kicad_sym", &library)?;
    let store = Store::new(fixture.0.join("symbols-v1"));
    let first = store.import(&collection, None)?;
    assert!(store.get()?.items.is_empty());
    assert_eq!(store.symbols()?.libraries()?.len(), 2);
    assert_eq!(store.item(first)?.library, "A");
    let footprint = store.import(&fixture.0.join("Sockets.pretty"), None)?;
    assert_eq!(store.find("", 0, true, false, None)?.total, 1);
    assert_eq!(
        store.find("Part", 0, false, true, Some("B"))?.total,
        PAGE_SIZE
    );
    let page = store.find("", 0, false, false, None)?;
    assert_eq!(page.total, PAGE_SIZE * 2 + 1);
    assert_eq!(page.rows.len(), PAGE_SIZE);
    assert_eq!(page.rows[0].id, footprint);
    let next = store.find("", PAGE_SIZE, false, false, None)?;
    assert_eq!(next.rows.len(), PAGE_SIZE);
    assert_eq!(next.rows[0].library, "A");
    assert_eq!(next.rows[1].library, "B");
    assert_eq!(store.offset(next.rows[0].id)?, PAGE_SIZE);
    assert_eq!(
        store
            .find("", PAGE_SIZE * 2, false, false, None)?
            .rows
            .len(),
        1
    );
    let replacement = store.import(&collection.join("A.kicad_sym"), None)?;
    assert_ne!(replacement, first);
    assert!(store.item(first).is_err());
    assert!(store.offset(first).is_err());
    assert_eq!(store.find("", 0, false, true, None)?.total, 2 * PAGE_SIZE);
    assert!(store.remove("A", first).is_err());
    store.remove("A", replacement)?;
    assert!(collection.join("A.kicad_sym").is_file());
    assert_eq!(store.find("", 0, false, true, None)?.total, PAGE_SIZE);
    Ok(())
}

#[test]
fn unpacked_symbol_libraries_keep_cross_file_inheritance() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let folder = fixture.0.join("Logic.kicad_symdir");
    fs::create_dir(&folder).map_err(|why| why.to_string())?;
    fixture.write(
        "Logic.kicad_symdir/1.kicad_sym",
        r#"(kicad_symbol_lib(version 20260101)(symbol "Alias"(extends "Gate")))"#,
    )?;
    fs::copy(
        fixture.0.join("chips.kicad_sym"),
        folder.join("2.KICAD_SYM"),
    )
    .map_err(|why| why.to_string())?;
    let store = Store::new(fixture.0.join("symbols-v1"));
    tauri::async_runtime::block_on(store.blocking(move |db| db.import(&folder, None)))?;
    let alias = store.find("Alias", 0, false, true, Some("Logic"))?;
    assert_eq!(alias.total, 1);
    let definition = store.definition(alias.rows[0].id)?;
    assert!(definition.text.contains("extends"));
    assert!(definition.fields.is_empty());
    assert_eq!(
        placement(&store.item(alias.rows[0].id)?, 1, 1)?.pins,
        ["1", "2"]
    );
    Ok(())
}

#[test]
fn edit_keeps_session_names_unique_and_exports_a_placeable_symbol() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let store = Store::new(fixture.0.join("symbols-v1"));
    let source = fixture.0.join("chips.kicad_sym");
    let id = store.import(&source, None)?;
    let mut definition = store.definition(id)?;
    let mpn = definition
        .fields
        .iter_mut()
        .find(|f| f.name == "MPN")
        .ok_or("Missing MPN")?;
    mpn.value = "ABC-NEW".into();
    let rename = serde_json::from_value(serde_json::json!({
        "action": "rename", "name": "Inventory"
    }))
    .map_err(|why| why.to_string())?;
    store.add_parts(
        "Inventory",
        vec![Part {
            key: "Gate".into(),
            library: "chips".into(),
            symbol: "Gate".into(),
            fields: Vec::new(),
            exclude_bom: None,
            exclude_board: None,
            exclude_sim: None,
        }],
    )?;
    assert!(store.change("chips", id, &rename).is_err());
    let edit = serde_json::from_value(serde_json::json!({
        "action": "replace", "id": id, "text": definition.text, "fields": definition.fields
    }))
    .map_err(|why| why.to_string())?;
    let changed = store.change("chips", id, &edit)?;
    assert_eq!(changed.name, "chips");
    assert_ne!(changed.id, id);
    assert!(store.definition(id).is_err());
    assert!(store.change("chips", id, &edit).is_err());
    let page = store.find("ABC-NEW", 0, false, true, None)?;
    assert_eq!(page.total, 1);
    assert_eq!(page.rows[0].id, changed.id);
    let db = store.symbols()?;
    let destination = files::export_destination(&fixture.0.join("Exported"), "kicad_sym")?;
    assert!(db.export("chips", id, &destination).is_err());
    assert!(!destination.exists());
    assert!(db.export("chips", changed.id, &source).is_err());
    assert!(
        !fs::read_to_string(source)
            .map_err(|why| why.to_string())?
            .contains("ABC-NEW")
    );
    db.export("chips", changed.id, &destination)?;
    assert!(db.export("chips", changed.id, &destination).is_err());
    let copy = store.import(&destination, None)?;
    assert_eq!(store.definition(copy)?.fields, definition.fields);
    assert_eq!(placement(&store.item(copy)?, 1, 1)?.pins, ["1", "2"]);
    Ok(())
}

#[test]
fn symbol_export_stays_in_the_selected_directory_and_requires_kicad_extension() -> Result<(), String>
{
    let suggestion = files::export_name(r"../../folder\bad:Name", "kicad_sym");
    assert_eq!(Path::new(&suggestion).components().count(), 1);
    assert!(!suggestion.contains([':', '/', '\\']));
    assert_eq!(
        files::export_destination(Path::new("Export"), "kicad_sym")?,
        Path::new("Export.kicad_sym")
    );
    assert_eq!(
        files::export_destination(Path::new("Export.KICAD_SYM"), "kicad_sym")?,
        Path::new("Export.KICAD_SYM")
    );
    assert!(files::export_destination(Path::new("Export.txt"), "kicad_sym").is_err());
    Ok(())
}
