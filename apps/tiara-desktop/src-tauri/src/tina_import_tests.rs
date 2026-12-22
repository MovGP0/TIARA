use std::fs;
use std::path::Path;

use tiara_core::tina_migration::{
    StandardMigrationHost, import_missing_files, installation_from_folder,
};

use super::{ImportDestination, Installation, Reply, State};
use crate::symbol_fixture::ddb;

fn installation(path: &Path) -> Installation {
    let path = path.to_string_lossy().into_owned();
    Installation {
        display_name: "TINA 15".into(),
        install_location: path.clone(),
        program_folder: "Tina15".into(),
        settings_dir: Some(path.clone()),
        catalog_dir: Some(path),
    }
}

fn open(state: &mut State, installations: Vec<Installation>, path: &Path) -> Result<u64, String> {
    let Reply::Dialog { info, .. } = state.open(
        installations,
        ImportDestination::for_tiara_data_directory(path),
    )?
    else {
        return Err("Missing import dialog".into());
    };
    Ok(info.session)
}

#[test]
fn import_uses_owned_sources_and_copies_only_missing_files() -> Result<(), String> {
    // TINA-FOLDER-EXAMPLES-001, TINA-FOLDER-GO-001, TINA-FOLDER-LOG-YES-001
    let root = std::env::temp_dir().join(format!("tiara-import-test-{}", std::process::id()));
    fs::create_dir(&root).map_err(|why| why.to_string())?;
    let run = || {
        let source = root.join("Tina 15");
        let target = root.join("TIARA");
        let installed = root.join("Tina 16");
        for directory in [
            source.join("SPICELIB"),
            source.join("User Examples/nested"),
            target.join("Catalog/SPICELIB"),
            installed.clone(),
        ] {
            fs::create_dir_all(directory).map_err(|why| why.to_string())?;
        }
        for (path, data) in [
            (
                source.join("SPICELIB/A.lib"),
                ".SUBCKT MIGRATED OUT IN\nR1 OUT IN 2k\n.ENDS\n",
            ),
            (
                source.join("SPICELIB/A.tld"),
                "Fixture maker\nSUBCKT MIGRATED IN OUT Mixed:UserShape [Misc]\n",
            ),
            (source.join("SPICELIB/Keep.lib"), "old model"),
            (source.join("User Examples/nested/Design.tsc"), "design"),
            (source.join("User Examples/nested/Design.tpc"), "layout"),
            (target.join("Catalog/SPICELIB/KEEP.LIB"), "existing model"),
        ] {
            fs::write(path, data).map_err(|why| why.to_string())?;
        }
        fs::write(
            source.join("MiXeD.ddb"),
            ddb(&[("Shared", 9), ("UserShape", 4)], 0),
        )
        .map_err(|why| why.to_string())?;
        fs::write(installed.join("MIXED.DDB"), ddb(&[("Shared", 2)], 0))
            .map_err(|why| why.to_string())?;
        let mut state = State::default();
        let session = open(&mut state, vec![installation(&source)], &target)?;
        assert!(state.start_import(session, 99, true).is_err());
        assert!(state.log_to_open(session).is_err());
        let request = state.start_import(session, 0, true)?;
        assert!(state.close(session).is_err());
        let outcome = import_missing_files(&mut StandardMigrationHost, &request);
        assert!(matches!(
            state.finish_import(session, outcome.map_err(|why| why.to_string()))?,
            Reply::Copied { count: 5 }
        ));
        let log = state.log_to_open(session)?;
        assert_eq!(log, target.join("Temp/Library Import.log"));
        let log_text = fs::read_to_string(log).map_err(|why| why.to_string())?;
        assert!(log_text.contains("A.lib") && log_text.contains("Design.tpc"));
        assert!(!log_text.contains("Keep.lib"));
        assert_eq!(
            fs::read_to_string(target.join("Catalog/SPICELIB/KEEP.LIB"))
                .map_err(|why| why.to_string())?,
            "existing model"
        );
        assert!(
            fs::read_to_string(target.join("TINA.INI"))
                .map_err(|why| why.to_string())?
                .contains("ForceReBuildLibrary=true")
        );
        verify_migrated_model(&installed, &target.join("Catalog"))?;
        state.close(session)?;
        let next = open(&mut state, vec![installation(&source)], &target)?;
        assert!(state.start_import(session, 0, true).is_err());
        let request = state.start_import(next, 0, true)?;
        let outcome = import_missing_files(&mut StandardMigrationHost, &request);
        assert!(matches!(
            state.finish_import(next, outcome.map_err(|why| why.to_string()))?,
            Reply::NothingToCopy
        ));
        Ok(())
    };
    let result = run();
    fs::remove_dir_all(root).map_err(|why| why.to_string())?;
    result
}

fn verify_migrated_model(installed: &Path, catalogue: &Path) -> Result<(), String> {
    use tiara_circuit::device_catalogue::{Symbol, read_line};
    use tiara_circuit::schematic_document::{Pin, Point};

    let load = || crate::ComponentLibrary::with_user_catalogue(Some(installed), catalogue);
    let mut library = crate::ComponentLibrary::at(Some(installed));
    let mut workspace = crate::Workspace::default();
    assert_eq!(
        workspace
            .replace_library(&mut library, load())
            .library
            .total_models,
        1
    );
    let page = library.search(&crate::CatalogueQuery {
        text: "MIGRATED".into(),
        category: String::new(),
        offset: 0,
    })?;
    let id = page.entries.first().ok_or("Missing migrated model")?.id;
    let model = library.model(id)?;
    assert_eq!(model.source, catalogue.join("SPICELIB/A.tld"));
    assert_eq!(
        model.symbol,
        Symbol::Stored {
            library: "Mixed".into(),
            device: "UserShape".into()
        }
    );
    let editor = workspace.active_mut();
    let preview = editor.preview_model(model)?;
    let pins = |pins: &[Pin]| {
        pins.iter()
            .map(|pin| (pin.name.clone(), pin.offset))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        pins(&preview.part.pins),
        [
            ("IN".into(), Point::new(-4, 0)),
            ("OUT".into(), Point::new(4, 0))
        ]
    );
    assert!(preview.symbol.available && !preview.symbol.primitives.is_empty());

    let shared = read_line(
        "SUBCKT INSTALLED IN OUT mixed:Shared [Misc]",
        "Fixture maker",
    )
    .ok_or("Invalid collision fixture")?;
    let installed_preview = editor.preview_model(&shared)?;
    assert_eq!(
        pins(&installed_preview.part.pins),
        [
            ("IN".into(), Point::new(-2, 0)),
            ("OUT".into(), Point::new(2, 0))
        ]
    );

    let placed = editor.place_model(model, Point::new(12, 8))?;
    assert_eq!(placed.parts[0].pins, preview.part.pins);
    assert_eq!(placed.symbols[0].primitives, preview.symbol.primitives);
    let path = catalogue.join("placed.tsm");
    editor.save(&path)?;

    let reloaded = workspace.replace_library(&mut library, load());
    assert_eq!(reloaded.document.parts, placed.parts);
    assert_eq!(reloaded.document.symbols, placed.symbols);
    let mut restarted = crate::Workspace::default();
    restarted.replace_library(&mut library, load());
    let reopened = restarted.active_mut().open(&path)?;
    assert_eq!(reopened.parts, placed.parts);
    assert_eq!(reopened.symbols, placed.symbols);
    Ok(())
}

#[test]
fn cancelled_browse_retains_the_selection_and_unavailable_sources_stay_disabled()
-> Result<(), String> {
    // TINA-FOLDER-INSTALL-001 and TINA-FOLDER-CANCEL-001
    let path = Path::new("earlier TINA");
    let mut broken = installation(path);
    broken.catalog_dir = None;
    let mut state = State::default();
    let session = open(&mut state, vec![broken], Path::new("current TIARA"))?;
    assert!(state.start_import(session, 0, false).is_err());
    let current = state.start_browse(session)?;
    assert!(installation_from_folder(path, &current).is_none());
    state.finish_browse(session, Some(installation(path)))?;
    state.start_browse(session)?;
    let Reply::Dialog {
        info,
        browse_selected,
    } = state.finish_browse(session, None)?
    else {
        return Err("Missing dialog after cancellation".into());
    };
    assert!(!browse_selected);
    assert!(info.browsed.is_some_and(|choice| choice.available));
    let request = state.start_import(session, 1, false)?;
    assert_eq!(request.previous.tina, path);
    assert!(!request.include_examples);
    assert!(
        state
            .finish_import(session, Err("Cannot read catalogue".into()))
            .is_err()
    );
    assert!(matches!(state.close(session)?, Reply::Closed));
    Ok(())
}
