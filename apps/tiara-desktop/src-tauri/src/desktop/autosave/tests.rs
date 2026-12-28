use super::*;
use serde_json::{Value, json};
use std::fs;
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};
use tiara_circuit::schematic_document::Point;

type Test = Result<(), Box<dyn std::error::Error>>;

/// Set `TIARA_TEST_AUTOSAVE_WALL_CLOCK=1` for the full one-minute interval.
/// Normal CI exercises the same worker and file path with a short deadline.
#[test]
fn scheduled_capture_survives_interruption_in_a_fresh_workspace() -> Test {
    use std::time::{Duration, Instant};
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("Timed.tsm");
    let history = dir.path().join("history");
    let mut workspace = Workspace::default();
    workspace.active_mut().save(&source)?;
    let checkpoint = fs::read(&source)?;
    workspace.active_mut().edit(crate::Edit::Place {
        kind: "C".into(),
        at: Point::new(4, 3),
    })?;
    let prefs = crate::EditorPreferences::read(&dir.path().join("editor.json"));
    let options = SchematicEditorOptions {
        autosave_minutes: 1,
        autosave_history: 2,
        ..prefs.schematic_options()
    };
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .manage(pcb_design::Store::new(dir.path().join("settings.json")))
        .manage(ExitPending::default())
        .build(test::mock_context(test::noop_assets()))?;
    let handle = app.handle().clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let started = Instant::now();
    let clock = timer::Timer::start(&prefs.schematic_options(), move |depth| {
        let _ = tx.send((depth, capture(&handle, depth)));
    })?;
    app.manage(Store {
        history: Mutex::new(History::new(history.clone())),
        timer: clock,
    });
    let store = app.state::<Store>();
    store.reset(&options);
    let wall_clock = std::env::var("TIARA_TEST_AUTOSAVE_WALL_CLOCK").is_ok_and(|s| s == "1");
    if !wall_clock {
        store.timer.accelerate()?;
    }
    let minimum = if wall_clock {
        Duration::from_secs(60)
    } else {
        Duration::from_millis(50)
    };
    let result = rx.recv_timeout(minimum + Duration::from_secs(20));
    store.timer.stop();
    let (depth, saved) = result?;
    saved?;
    assert_eq!(depth, 2);
    assert!(started.elapsed() >= minimum);
    assert_eq!(fs::read(&source)?, checkpoint);
    // Drop the writer lock without the normal shutdown notification.
    *store.history.lock().map_err(|_| "history lock")? = History::new(dir.path().join("unused"));
    let mut reopened = History::new(history);
    let entries = reopened.entries()?;
    assert_eq!(entries.len(), 1);
    assert!(entries[0].interrupted);
    let (_, path, payload) = reopened.read(&entries[0].id)?;
    let mut fresh = Workspace::default();
    let copy = fresh.recover_schematic(&path, &payload)?;
    assert!(copy.modified && copy.parts.iter().any(|part| part.kind == "C"));
    assert!(fresh.save_existing()?.is_none());
    assert!(fresh.active_mut().save(&source).is_err());
    assert_eq!(fs::read(source)?, checkpoint);
    reopened.finish();
    Ok(())
}

#[test]
fn timer_to_history_to_recovered_copy_keeps_the_users_saved_circuit() -> Test {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("Divider.tsm");
    let prefs = crate::EditorPreferences::read(&dir.path().join("editor.json"));
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    editor.save(&source)?;
    let checkpoint = fs::read(&source)?;
    editor.edit(crate::Edit::Place {
        kind: "R".into(),
        at: Point::new(1, 2),
    })?;
    let owner = editor.interactive_owner();
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .manage(Store::for_test(dir.path(), &prefs)?)
        .manage(Mutex::new(prefs))
        .manage(pcb_design::Store::new(dir.path().join("settings.json")))
        .manage(ExitPending::default())
        .invoke_handler(tauri::generate_handler![
            super::autosave_history,
            super::recover_autosave,
            crate::desktop::set_schematic_editor_options,
            crate::desktop::schematic_editor_options
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |cmd: &str, args: Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(args),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize()
        .map_err(|why| why.to_string())
    };
    let mut settings = invoke("schematic_editor_options", json!({}))?;
    assert_eq!(settings["autosaveMinutes"], 5);
    settings["autosaveHistory"] = json!(0);
    assert!(invoke("set_schematic_editor_options", json!({"options":settings})).is_err());
    settings["autosaveHistory"] = json!(2);
    settings["autosaveMinutes"] = json!(1);
    invoke("set_schematic_editor_options", json!({"options":settings}))?;
    assert_eq!(invoke("schematic_editor_options", json!({}))?, settings);

    assert_eq!(invoke("autosave_history", json!({}))?, json!([]));
    capture(app.handle(), 2)?;
    let list = invoke("autosave_history", json!({}))?;
    assert_eq!(list[0]["name"], "Divider.tsm");
    assert_eq!(list[0]["kind"], "schematic");
    assert_eq!(list[0]["interrupted"], false);
    let id = &list[0]["id"];
    assert!(
        invoke(
            "recover_autosave",
            json!({"id":"../Divider.tsm","owner":owner})
        )
        .is_err()
    );
    assert!(
        matches!(invoke("recover_autosave",json!({"id":id,"owner":"stale"})),Err(why) if why.contains("schematic changed"))
    );
    let response = invoke("recover_autosave", json!({"id":id,"owner":owner}))?;
    assert_eq!(response["type"], "schematic");
    assert_eq!(response["document"]["modified"], true);
    assert_eq!(response["document"]["parts"][0]["kind"], "R");
    assert_ne!(response["document"]["interactiveOwner"], owner);
    assert_eq!(
        response["document"]["documents"].as_array().map(Vec::len),
        Some(2)
    );
    assert_eq!(fs::read(source)?, checkpoint);
    app.state::<Store>().finish();
    Ok(())
}
