use super::*;

struct Project {
    dir: tempfile::TempDir,
    file: PathBuf,
    path: PathBuf,
    open: Value,
    window: tauri::WebviewWindow<test::MockRuntime>,
    _app: tauri::App<test::MockRuntime>,
}

impl Project {
    fn new() -> Test<Self> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("divider.tsm");
        let file = path.with_extension(project::EXTENSION);
        let sample = crate::desktop::pcb_export::tests::pcb_project_fixture();
        macro_file::write(
            &path,
            &macro_file::Macro {
                circuit: sample.project_document(),
                ..Default::default()
            },
        )?;
        let mut ws = Workspace::default();
        ws.open(&path)?;
        let open = json!({"kind":"open","owner":ws.active().interactive_owner()});
        let module = path.with_extension("kicad_mod");
        fs::write(&module, MODULE)?;
        let app = test::mock_builder()
            .manage(Mutex::new(ws))
            .manage(Store::new(path.with_extension("json")))
            .manage(crate::desktop::docking::PanelWindows::default())
            .manage(parts::Store::new(dir.path().join("library")))
            .manage(ExitPending::default())
            .manage(Paths(Mutex::new(VecDeque::from([
                Some(module),
                Some(file.clone()),
            ]))))
            .invoke_handler(tauri::generate_handler![
                crate::desktop::pcb_design::pcb_design
            ])
            .build(test::mock_context(test::noop_assets()))?;
        let window =
            WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
        Ok(Self {
            dir,
            file,
            path,
            open,
            window,
            _app: app,
        })
    }

    fn save_board(&self) -> Test<Value> {
        let invoke = ipc(&self.window)?;
        let view = invoke(self.open.clone())?;
        let ready = invoke(request(&view, json!({"kind":"footprint","name":"R_0805"})))?;
        let mut create = start();
        create["template"] = json!(false);
        let board = invoke(request(&ready, create))?;
        assert_eq!(board["canBackAnnotate"], true);
        let saved = invoke(request(&board, json!({"kind":"save"})))?;
        assert!(self.file.exists());
        Ok(saved)
    }

    fn choose(&self, files: impl IntoIterator<Item = Option<PathBuf>>) -> Test {
        self.window
            .state::<Paths>()
            .0
            .lock()
            .map_err(|_| "lock")?
            .extend(files);
        Ok(())
    }
}

#[test]
fn forward_update_is_reviewed_stale_checked_and_saved_to_a_new_project() -> Test {
    let p = Project::new()?;
    let invoke = ipc(&p.window)?;
    let saved = p.save_board()?;
    invoke(request(&saved, json!({"kind":"close"})))?;
    let preview = json!({"kind":"previewForward","project":0});
    let exact = invoke(request(&invoke(p.open.clone())?, preview.clone()))?;
    assert!(exact["forward"].is_null());
    let bytes = fs::read(&p.file)?;
    let (_, mut old) = project::recover(&bytes)?;
    old.parts[0].value = "2k".into();
    let data = project::encode_detached("divider", &old, settings::Startup::Manual)?;
    fs::write(&p.file, &data)?;
    let ready = invoke(request(&exact, preview.clone()))?;
    assert!(ready["layout"].is_null());
    assert_eq!(ready["forward"]["values"][0]["before"], "2k");
    assert_eq!(
        ready["forward"]["values"][0]["after"],
        saved["layout"]["parts"][0]["value"]
    );
    assert!(invoke(request(&ready, start())).is_err());
    let cancel = invoke(request(&ready, json!({"kind":"discardForward"})))?;
    assert!(cancel["forward"].is_null());
    assert_eq!(fs::read(&p.file)?, data);
    let stale = invoke(request(&cancel, preview.clone()))?;
    let apply = json!({"kind":"applyForward"});
    fs::write(&p.file, bytes)?;
    assert!(invoke(request(&stale, apply.clone())).is_err_and(|e| e.contains("changed on disk")));
    let next = invoke(request(&stale, json!({"kind":"discardForward"})))?;
    fs::write(&p.file, &data)?;
    let fresh = invoke(request(&next, preview))?;
    assert!(invoke(request(&stale, apply.clone())).is_err());
    let updated = invoke(request(&fresh, apply))?;
    assert_eq!(updated["dirty"], true);
    assert_eq!(updated["layout"], saved["layout"]);
    let copy = p.dir.path().join("updated.tiara-pcb");
    p.choose([Some(p.file.clone()), Some(copy.clone())])?;
    assert!(invoke(request(&updated, json!({"kind":"save"}))).is_err());
    let done = invoke(request(&updated, json!({"kind":"saveAs"})))?;
    assert_eq!(done["dirty"], false);
    assert_eq!(fs::read(&p.file)?, data);
    let (_, restored) = project::recover(&fs::read(copy)?)?;
    assert_eq!(serde_json::to_value(restored)?, saved["layout"]);
    Ok(())
}

#[test]
fn detached_board_uses_its_linked_sheet_for_annotations_and_rechecks_after_return() -> Test {
    use crate::desktop::docking::{child_event, dock_done, dock_open};
    let p = Project::new()?;
    let invoke = ipc(&p.window)?;
    let saved = p.save_board()?;
    let state = p.window.state::<Mutex<Workspace>>();
    let session = saved["session"].as_str().ok_or("Missing session")?;
    let key = "1234567890abcdef1234567890abcdef";
    dock_open(
        p.window.clone(),
        state.clone(),
        p.window.state::<ExitPending>(),
        "pcb".into(),
        None,
        Some(key.into()),
        Some(session.into()),
    )?;
    let child = p
        .window
        .get_webview_window("dock-pcb")
        .ok_or("Missing PCB")?;
    dock_done(child.clone(), "pcb".into(), Some(key.into()), Some(true))?;
    let other = state
        .lock()
        .map_err(|_| "lock")?
        .new_document(false)
        .document_id;
    let old = saved["layout"]["parts"][0]["reference"]
        .as_str()
        .ok_or("Missing reference")?;
    let ban = p.dir.path().join("detached.ban");
    p.choose([Some(ban.clone())])?;
    let done = invoke(request(
        &saved,
        json!({"kind":"backAnnotate","changes":{(old):"R42"}}),
    ))?;
    assert!(ban.is_file());
    assert_eq!(
        state.lock().map_err(|_| "lock")?.snapshot().document_id,
        other
    );
    dock_done(child.clone(), "pcb".into(), Some(key.into()), None)?;
    child_event(&child.as_ref().window(), &tauri::WindowEvent::Destroyed);
    assert!(invoke(request(&done, json!({"kind":"save"}))).is_err_and(|e| e.contains("changed")));
    Ok(())
}

#[test]
fn back_annotation_pair_reopens_only_after_verified_schematic_rename() -> Test {
    let p = Project::new()?;
    let invoke = ipc(&p.window)?;
    let saved = p.save_board()?;
    let original = fs::read(&p.file)?;
    let schematic = fs::read(&p.path)?;
    let ban = p.dir.path().join("renamed.ban");
    let other = ban.with_extension(project::EXTENSION);
    let old = saved["layout"]["parts"][0]["reference"]
        .as_str()
        .ok_or("Missing reference")?;
    let rename = json!({"kind":"backAnnotate","changes":{(old):"R42"}});
    p.choose([
        None,
        Some(ban.clone()),
        Some(ban.clone()),
        Some(ban.clone()),
    ])?;
    let mut cancelled = saved.clone();
    cancelled["message"] = Value::Null;
    assert_eq!(invoke(request(&saved, rename.clone()))?, cancelled);
    assert!(
        invoke(request(
            &saved,
            json!({"kind":"backAnnotate","changes":{"UNKNOWN":"R42"}})
        ))
        .is_err()
    );
    assert!(!ban.exists() && !other.exists());
    fs::write(&other, b"keep")?;
    assert!(invoke(request(&saved, rename.clone())).is_err_and(|e| e.contains("exists")));
    assert_eq!(fs::read(&other)?, b"keep");
    assert!(!ban.exists());
    fs::remove_file(&other)?;
    let done = invoke(request(&saved, rename))?;
    assert_eq!(done["layout"], saved["layout"]);
    assert_eq!(done["dirty"], false);
    assert_eq!(fs::read(&p.file)?, original);
    assert_eq!(fs::read(&p.path)?, schematic);
    invoke(request(&done, json!({"kind":"close"})))?;
    let updated = fs::read(&other)?;
    let mut ws = Workspace::default();
    ws.open(&p.path)?;
    let project_board = |ws: &Workspace| ws.prepare_pcb(&ws.active().interactive_owner())?.board();
    assert!(project::decode(&updated, &project_board(&ws)?).is_err());
    let prepared = ws.active().prepare_back_annotation();
    let imported = crate::editor::PreparedBackAnnotation::read(&ban);
    assert!(ws.finish_back_annotation(&prepared, imported)?.changed);
    let (_, layout) = project::decode(&updated, &project_board(&ws)?)?;
    let mut expected = saved["layout"].clone();
    expected["parts"][0]["reference"] = json!("R42");
    assert_eq!(serde_json::to_value(&layout)?, expected);
    ws.save_existing()?;
    let mut reload = Workspace::default();
    reload.open(&p.path)?;
    assert_eq!(
        project::decode(&updated, &project_board(&reload)?)?.1,
        layout
    );
    Ok(())
}
