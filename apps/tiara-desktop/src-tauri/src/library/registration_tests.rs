//! Public-format fixtures for the complete TCR migration and editor path.
use super::{ComponentLibrary, FinderTarget, LibrarySnapshot};
use crate::{Workspace, symbol_fixture::ddb};
use std::fs;
use std::path::{Path, PathBuf};
use tiara_circuit::component_registry::{Entry, Source, file_in};
use tiara_circuit::schematic_document::{Part, Point};
use tiara_core::tina_migration::{
    ImportDestination, ImportOutcome, Installation, StandardMigrationHost, import_missing_files,
};

const FAMILY: &str = "id_component_fixture";
const USER_FILE: &str = "User.TCR";

fn registry(code: i32, library: &str) -> String {
    format!(
        "; TINA Component Registry V2.0\r\n[!id_group_test]:{{test}}\r\n\
         {FAMILY},{code},TFixture,{library},0,test/probe\r\n"
    )
}

fn migrate(root: &Path) -> Result<PathBuf, String> {
    let source = root.join("source");
    fs::create_dir(&source).map_err(|why| why.to_string())?;
    fs::write(source.join(USER_FILE), registry(61002, "Imported.dll"))
        .map_err(|why| why.to_string())?;
    fs::write(
        source.join("devices.ddb"),
        ddb(&[("61001", 9), ("61002", 4)], 0),
    )
    .map_err(|why| why.to_string())?;
    let path = source.to_string_lossy().into_owned();
    let previous = Installation {
        install_location: path.clone(),
        settings_dir: Some(path.clone()),
        catalog_dir: Some(path),
        ..Installation::default()
    };
    let target = ImportDestination::for_tiara_data_directory(&root.join("user"));
    let request = previous
        .import_request(&target, false)
        .ok_or("Missing source folders")?;
    let copy = || {
        import_missing_files(&mut StandardMigrationHost, &request).map_err(|why| why.to_string())
    };
    assert!(matches!(copy()?, ImportOutcome::Copied {files, ..} if files.len() == 2));
    assert_eq!(copy()?, ImportOutcome::NothingToCopy);
    fs::remove_dir_all(&source).map_err(|why| why.to_string())?;
    Ok(target.folders.catalog)
}

fn imported_key(snapshot: &LibrarySnapshot) -> Result<&str, String> {
    let group = snapshot
        .groups
        .iter()
        .find(|group| group.imported)
        .ok_or("Missing user registration")?;
    assert_eq!(group.registration.as_deref(), Some(USER_FILE));
    let [entry] = group.entries.as_slice() else {
        return Err("Expected exactly one migrated fixture".into());
    };
    assert_eq!(entry.semantic_id.as_deref(), Some(FAMILY));
    Ok(&entry.key)
}

fn verify_finder(library: &ComponentLibrary, keys: &[&str]) -> Result<(), String> {
    let finder = library.finder_inventory()?;
    let mut found = Vec::new();
    for row in &finder.entries {
        if let FinderTarget::Component(key) = finder.target(row.component_id)?
            && library.component(key)?.id == FAMILY
        {
            found.push(key.as_str());
        }
    }
    assert_eq!(found.len(), keys.len());
    for key in keys {
        assert!(found.contains(key));
    }
    Ok(())
}

fn imported(library: &ComponentLibrary, key: &str) -> Result<Entry, String> {
    let entry = library.component(key)?;
    assert_eq!(entry.id, FAMILY);
    assert_eq!(entry.code, 61002);
    assert_eq!(entry.source, Source::Library("Imported.dll".into()));
    Ok(entry)
}

fn verify_last(library: &ComponentLibrary, part: &Part) -> Result<(), String> {
    let FinderTarget::Component(key) = library.last_component_target(part)? else {
        return Err("Last component did not resolve to a TCR registration".into());
    };
    assert_eq!(key, imported_key(&library.snapshot())?);
    imported(library, &key)?;
    Ok(())
}

fn exercise(root: &Path) -> Result<(), String> {
    let installation = root.join("installed");
    fs::create_dir(&installation).map_err(|why| why.to_string())?;
    fs::write(file_in(&installation), registry(61001, "Installed.dll"))
        .map_err(|why| why.to_string())?;
    fs::write(installation.join("DEVICES.DDB"), ddb(&[("61001", 2)], 0))
        .map_err(|why| why.to_string())?;

    let mut library = ComponentLibrary::at(Some(&installation));
    let before = library.snapshot();
    let folder = migrate(root)?;
    let load = || ComponentLibrary::with_user_catalogue(Some(&installation), &folder);
    let mut workspace = Workspace::default();
    let refreshed = workspace.replace_library(&mut library, load()).library;
    let [standard, user] = refreshed.groups.as_slice() else {
        return Err("Expected both installed and migrated groups".into());
    };
    assert!(!standard.imported && standard.registration.is_none());
    assert!(user.imported);
    assert_ne!(standard.id, user.id);
    assert_ne!(standard.entries[0].id, user.entries[0].id);
    assert!(library.component(&before.groups[0].entries[0].key).is_err());
    let key = imported_key(&refreshed)?;
    let original = &standard.entries[0].key;
    assert_ne!(original, key);
    verify_finder(&library, &[original, key])?;
    let installed = library.component(original)?;
    assert_eq!(installed.id, FAMILY);
    assert_eq!(installed.code, 61001);
    let selected = imported(&library, key)?;

    let editor = workspace.active_mut();
    let local = editor.preview_component(&installed)?;
    let preview = editor.preview_component(&selected)?;
    assert_eq!(local.part.pins[0].offset, Point::new(-2, 0));
    assert_eq!(preview.part.pins[0].offset, Point::new(-4, 0));
    assert_eq!(preview.part.pins[1].offset, Point::new(4, 0));
    assert!(preview.symbol.available && !preview.symbol.primitives.is_empty());
    let placed = editor.place_component(&selected, Point::new(12, 8))?;
    assert_eq!(placed.parts[0].pins, preview.part.pins);
    assert_eq!(placed.symbols[0].primitives, preview.symbol.primitives);
    assert_eq!(
        placed.parts[0].registry.as_ref().map(|r| r.id.as_str()),
        Some(FAMILY)
    );
    verify_last(&library, &placed.parts[0])?;
    let path = root.join("placed.tsm");
    editor.save(&path)?;

    let mut restarted = Workspace::default();
    restarted.replace_library(&mut library, load());
    assert!(library.component(key).is_err());
    let reopened = restarted.active_mut().open(&path)?;
    assert_eq!(reopened.parts, placed.parts);
    assert_eq!(reopened.symbols, placed.symbols);
    verify_last(&library, &reopened.parts[0])?;

    let only = ComponentLibrary::with_user_catalogue(None, &folder);
    let snapshot = only.snapshot();
    assert_eq!(snapshot.groups.len(), 1);
    verify_finder(&only, &[imported_key(&snapshot)?])?;
    verify_last(&only, &reopened.parts[0])?;
    fs::remove_file(folder.join(USER_FILE)).map_err(|why| why.to_string())?;
    let reverted = load();
    assert_eq!(reverted.snapshot().groups.len(), 1);
    assert!(reverted.last_component_target(&reopened.parts[0]).is_err());
    Ok(())
}

#[test]
fn migrated_registrations_keep_their_bindings_through_refresh_placement_and_restart()
-> Result<(), String> {
    let root = std::env::temp_dir().join(format!("tiara-registration-{}", std::process::id()));
    fs::create_dir(&root).map_err(|why| why.to_string())?;
    let result = exercise(&root);
    fs::remove_dir_all(&root).map_err(|why| why.to_string())?;
    result
}
