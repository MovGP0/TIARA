use super::{
    Edit, FootprintChange, Libraries, ORIGINAL, Path, REPLACEMENT, TestResult, Workspace, fixture,
    fs, inspect, resistor_symbols,
};
use std::path::PathBuf;
use tiara_core::tina_migration::{
    ImportDestination, ImportOutcome, ImportRequest, StandardMigrationHost, TinaFolders,
    import_missing_files,
};

fn migrate(root: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let source = root.join("old");
    let previous = TinaFolders {
        tina: source.join("install"),
        settings: source.join("settings"),
        catalog: source.join("Catalog"),
    };
    let folder = previous.catalog.join("DATABASES");
    fs::create_dir_all(&folder)?;
    fs::write(
        folder.join("tInA.pDb"),
        format!("[Mixed]\nR=OLD ({REPLACEMENT}); LARGER ({REPLACEMENT})\n"),
    )?;
    let target = ImportDestination::for_tiara_data_directory(&root.join("user"));
    let request = ImportRequest {
        previous,
        current: target.folders,
        current_temporary: target.temporary,
        current_ini: target.ini,
        catalog_database_subfolder: target.catalog_database_subfolder,
        include_examples: false,
    };
    let mut host = StandardMigrationHost;
    assert!(matches!(
        import_missing_files(&mut host, &request)?,
        ImportOutcome::Copied { files, .. } if files.len() == 1
    ));
    assert_eq!(
        import_missing_files(&mut host, &request)?,
        ImportOutcome::NothingToCopy
    );
    Ok(request.current.catalog)
}

fn open(path: &Path, libraries: Libraries) -> Result<Workspace, Box<dyn std::error::Error>> {
    let mut workspace = Workspace::default();
    workspace.active_mut().symbols = resistor_symbols();
    workspace.set_packages(libraries);
    workspace.active_mut().open(path)?;
    Ok(workspace)
}

#[test]
fn migrated_alias_and_installed_package_coexist_after_restart() -> TestResult {
    let dir = tempfile::tempdir()?;
    let home = dir.path().join("install");
    let folder = home.join("tInA.PcB");
    fs::create_dir_all(&folder)?;
    fs::write(
        folder.join("Tina.PDB"),
        format!("[Mixed]\nR=OLD ({ORIGINAL})\n"),
    )?;
    let catalog = migrate(dir.path())?;
    let path = dir.path().join("units.tsc");
    fixture(&path, true)?;
    let libraries = || Libraries::at("TINA", Some(&home), &catalog);
    let mut workspace = open(&path, libraries())?;
    let first = workspace.snapshot();
    inspect(&first, "OLD", ["3", "4"]);
    #[cfg(feature = "desktop")]
    assert_eq!(
        workspace.packages.fpl_roots().collect::<Vec<_>>(),
        [
            ("installation", home.as_path()),
            ("catalog", catalog.as_path())
        ]
    );
    let changed = workspace.edit_schematic(
        Edit::Footprints {
            owner: first.interactive_owner,
            changes: vec![FootprintChange {
                id: first.footprints[1].id,
                previous: "OLD".into(),
                footprint: "LARGER".into(),
            }],
        },
        false,
    )?;
    inspect(&changed, "LARGER", ["4", "3"]);
    workspace.active_mut().save(&path)?;
    let mut restarted = open(&path, libraries())?;
    inspect(&restarted.snapshot(), "LARGER", ["4", "3"]);
    #[cfg(feature = "desktop")]
    {
        let board = restarted
            .packages
            .for_export()
            .project(restarted.active().sheet.document())?;
        assert_eq!(board.parts.len(), 1);
        assert_eq!(board.parts[0].footprint, "LARGER");
        assert_eq!(board.parts[0].pads, ["2", "1", "4", "3"]);
    }
    restarted.set_packages(Libraries::at("ALTIUM", Some(&home), &catalog));
    assert!(
        restarted
            .snapshot()
            .symbols
            .iter()
            .all(|symbol| symbol.package_pads.is_empty())
    );
    #[cfg(feature = "desktop")]
    assert_eq!(restarted.packages.fpl_roots().count(), 0);
    Ok(())
}

#[test]
fn invalid_installed_alias_is_never_repaired_with_migrated_units() -> TestResult {
    let dir = tempfile::tempdir()?;
    let home = dir.path().join("install");
    let folder = home.join("TINA.PCB");
    fs::create_dir_all(&folder)?;
    let catalog = migrate(dir.path())?;
    let path = dir.path().join("units.tsm");
    fixture(&path, false)?;
    let libraries = || Libraries::at("TINA", Some(&home), &catalog);
    let mut workspace = open(&path, libraries())?;
    let first = workspace.snapshot();
    inspect(&first, "OLD", ["4", "3"]);
    for bad in [
        "LARGER",
        "LARGER (1/1 2/1 NC NC NC)",
        "LARGER (2/1 1/1 1/2 2/2 NC)",
        "LARGER (1/1 2/1 1/2 2/2 NC NC)",
        "LARGER (1/1 2/1 1/2 2/2 NC); larger (1/1 2/1 2/2 1/2 NC)",
    ] {
        fs::write(folder.join("TINA.PDB"), format!("[Mixed]\nR={bad}\n"))?;
        let change = Edit::Footprints {
            owner: first.interactive_owner.clone(),
            changes: vec![FootprintChange {
                id: first.footprints[1].id,
                previous: "OLD".into(),
                footprint: "LARGER".into(),
            }],
        };
        assert!(workspace.edit_schematic(change, false).is_err(), "{bad}");
        let after = workspace.snapshot();
        assert_eq!(first.parts, after.parts);
        assert!(!after.can_undo && !after.modified);
    }
    // A definition that maps one unit cannot borrow the second from another PDB.
    fs::write(
        folder.join("TINA.PDB"),
        "[Mixed]\nR=OLD (1/1 2/1 NC NC NC)\n",
    )?;
    workspace.set_packages(libraries());
    let partial = workspace.snapshot();
    assert_eq!(partial.symbols[0].package_pads, [["2"], ["1"]]);
    assert!(partial.symbols[1].package_pads.is_empty());
    #[cfg(feature = "desktop")]
    assert!(
        workspace
            .packages
            .for_export()
            .project(workspace.active().sheet.document())
            .is_err()
    );
    Ok(())
}

#[test]
fn migrated_catalogue_is_case_insensitive_but_never_ambiguous() -> TestResult {
    let dir = tempfile::tempdir()?;
    let catalog = dir.path().join("cATalog");
    let folder = catalog.join("DatABases");
    fs::create_dir_all(&folder)?;
    fs::write(
        folder.join("Tina.pDb"),
        format!("[Mixed]\nR=OLD ({ORIGINAL})\n"),
    )?;
    let path = dir.path().join("units.tsm");
    fixture(&path, false)?;
    let libraries = || Libraries::at("TINA", None, &dir.path().join("Catalog"));
    let mut workspace = open(&path, libraries())?;
    inspect(&workspace.snapshot(), "OLD", ["3", "4"]);
    for duplicate in [dir.path().join("Catalog"), catalog.join("DATABASES")] {
        if fs::create_dir(&duplicate).is_ok() {
            workspace.set_packages(libraries());
            assert!(
                workspace
                    .snapshot()
                    .symbols
                    .iter()
                    .all(|symbol| symbol.package_pads.is_empty())
            );
            fs::remove_dir(&duplicate)?;
        }
    }
    Ok(())
}

#[test]
fn invalid_or_ambiguous_installed_path_blocks_fallback() -> TestResult {
    let dir = tempfile::tempdir()?;
    let catalog = migrate(dir.path())?;
    let home = dir.path().join("install");
    let folder = home.join("TINA.PCB");
    let file = folder.join("TINA.PDB");
    fs::create_dir_all(&file)?;
    let path = dir.path().join("units.tsc");
    fixture(&path, true)?;
    let unavailable = || -> TestResult {
        let workspace = open(&path, Libraries::at("TINA", Some(&home), &catalog))?;
        let snapshot = workspace.snapshot();
        assert_eq!(snapshot.symbols.len(), 2);
        assert!(
            snapshot
                .symbols
                .iter()
                .all(|symbol| symbol.package_pads.is_empty())
        );
        Ok(())
    };
    unavailable()?;
    fs::remove_dir(&file)?;
    fs::write(&file, b"not a database")?;
    unavailable()?;
    fs::write(&file, b"[Mixed]\nR=OLD (1/1 2/1 1/2 2/2 NC)\n")?;
    if fs::create_dir(home.join("tina.pcb")).is_ok() {
        unavailable()?;
        fs::remove_dir(home.join("tina.pcb"))?;
    }
    if fs::File::create_new(folder.join("tina.pdb")).is_ok() {
        unavailable()?;
        fs::remove_file(folder.join("tina.pdb"))?;
    }
    fs::remove_file(&file)?;
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(catalog.join("DATABASES/tInA.pDb"), &file)?;
        unavailable()?;
        fs::remove_file(&file)?;
        fs::remove_dir(&folder)?;
        std::os::unix::fs::symlink(catalog.join("DATABASES"), &folder)?;
        unavailable()?;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::{symlink_dir, symlink_file};
        // Windows only permits these links with developer mode or elevated rights.
        if symlink_file(catalog.join("DATABASES/tInA.pDb"), &file).is_ok() {
            unavailable()?;
            fs::remove_file(&file)?;
        }
        fs::remove_dir(&folder)?;
        if symlink_dir(catalog.join("DATABASES"), &folder).is_ok() {
            unavailable()?;
        }
    }
    Ok(())
}
