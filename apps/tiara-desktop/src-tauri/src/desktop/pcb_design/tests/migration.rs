use super::*;
use tiara_core::tina_migration::{
    ImportDestination, ImportRequest, StandardMigrationHost, TinaFolders, import_missing_files,
};

fn migrate(old: &Path, home: &Path, user: &Path) -> Test<PathBuf> {
    let destination = ImportDestination::for_tiara_data_directory(user);
    let catalog = destination.folders.catalog.clone();
    for root in [old, home] {
        fs::create_dir_all(root)?;
        parts::tests::fpl::named_pair(&root.join("Shared.FpL"), "R_0805")?;
    }
    let previous = TinaFolders {
        tina: old.join("app"),
        settings: old.join("settings"),
        catalog: old.to_owned(),
    };
    import_missing_files(
        &mut StandardMigrationHost,
        &ImportRequest {
            previous,
            current: destination.folders,
            current_temporary: destination.temporary,
            current_ini: destination.ini,
            catalog_database_subfolder: destination.catalog_database_subfolder,
            include_examples: false,
        },
    )?;
    let migrated = catalog.join("Shared.FpL");
    assert_eq!(fs::read(&migrated)?, fs::read(old.join("Shared.FpL"))?);
    Ok(catalog)
}

#[test]
fn migrated_stack_can_override_an_installed_record_and_survive_a_restart() -> Test {
    let dir = tempfile::tempdir()?;
    let home = dir.path().join("installed");
    let user = dir.path().join("user");
    let file = dir.path().join("board.tiara-pcb");
    let schematic = dir.path().join("board.tsm");
    let catalog = migrate(&dir.path().join("old"), &home, &user)?;
    let migrated = catalog.join("Shared.FpL");
    macro_file::write(
        &schematic,
        &macro_file::Macro {
            circuit: crate::desktop::pcb_export::tests::pcb_project_fixture().project_document(),
            ..Default::default()
        },
    )?;
    let mut workspace = Workspace::default();
    workspace.test_pcb_roots(&home, &catalog);
    let owner = serde_json::to_value(workspace.open(&schematic)?)?["interactiveOwner"].clone();
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .manage(Store::new(user.join("settings.json")))
        .manage(parts::Store::new(user.join("parts")))
        .manage(ExitPending::default())
        .manage(Paths(Mutex::new(VecDeque::from([Some(file.clone())]))))
        .invoke_handler(tauri::generate_handler![
            crate::desktop::pcb_design::pcb_design
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |action: Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: "pcb_design".into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(json!({"action":action})),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize()
        .map_err(|why| why.to_string())
    };
    let open = json!({"kind":"open","owner":owner});
    let view = invoke(open)?;
    let status = &view["footprints"][0];
    assert_eq!(status["source"], "Installation · Shared.FpL · record 10");
    assert_eq!(
        status["choices"][1]["label"],
        "User catalog · Shared.FpL · record 10"
    );
    let select = |id| {
        request(
            &view,
            json!({"kind":"selectFootprint","name":"R_0805","id":id}),
        )
    };
    assert!(invoke(select(99)).is_err());
    let selected = invoke(select(1))?;
    assert!(invoke(select(0)).is_err());
    assert_eq!(
        selected["footprints"][0]["source"],
        status["choices"][1]["label"]
    );
    let mut setup = start();
    setup["template"] = json!(false);
    setup["autoRoute"] = json!(false);
    let placed = invoke(request(&selected, setup))?;
    let saved = invoke(request(&placed, json!({"kind":"save"})))?;
    assert!(invoke(request(&saved, json!({"kind":"close"})))?.is_null());
    fs::write(&migrated, b"changed since save")?;
    let mut restart = Workspace::default();
    restart.test_pcb_roots(&home, &catalog);
    let owner = serde_json::to_value(restart.open(&schematic)?)?;
    let source = restart.prepare_pcb(owner["interactiveOwner"].as_str().ok_or("owner")?)?;
    let (_, layout) = project::decode(&fs::read(&file)?, &source.board()?)?;
    assert_eq!(serde_json::to_value(&layout)?, saved["layout"]);
    assert_eq!(layout.parts.len(), 2);
    for part in &layout.parts {
        let fpl = part.fpl.as_ref().ok_or("missing source")?;
        assert_eq!(
            (&*fpl.origin, &*fpl.library, fpl.record),
            ("catalog", "Shared.FpL", 10)
        );
        assert!(part.pads.iter().all(|pad| pad.stack.is_some()));
        assert!(
            part.pads
                .iter()
                .any(|pad| pad.net.as_deref() == Some("N00001"))
        );
    }
    Ok(())
}
