use super::hardware::{Connection, Device};
use super::{Hardware, HardwareState, NO_SETUP, measurement_options};
use crate::{EditorPreferences, Workspace};
use serde_json::{Value, json};
use std::sync::{Mutex, mpsc};
use tauri::{
    Manager, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

struct Recorder(mpsc::Sender<&'static str>);

impl Hardware for Recorder {
    fn discover(&mut self) -> Result<Vec<Device>, String> {
        self.0.send("setup").map_err(|why| why.to_string())?;
        Ok(Vec::new())
    }

    fn connect(&mut self, _: &Device) -> Result<Box<dyn Connection>, String> {
        Err("No device available.".to_owned())
    }

    fn set_enabled(&mut self, enabled: bool) {
        assert!(self.0.send(if enabled { "start" } else { "stop" }).is_ok());
    }
}

fn apply(owner: &str, previous: (bool, bool), next: (bool, bool)) -> Value {
    json!({
        "type": "apply", "owner": owner,
        "expected": {"generatorMatching": previous.0, "disableHardware": previous.1},
        "generatorMatching": next.0, "disableHardware": next.1
    })
}

fn exercise(
    preferences: EditorPreferences,
    provider: Option<Box<dyn Hardware>>,
    check: impl FnOnce(&Mutex<Workspace>, &dyn Fn(Value) -> Result<Value, String>) -> TestResult,
) -> TestResult {
    with_commands(preferences, provider, |state, invoke| {
        check(state, &|action| invoke("measurement_options", action))
    })
}

pub(super) fn with_commands(
    preferences: EditorPreferences,
    provider: Option<Box<dyn Hardware>>,
    check: impl FnOnce(&Mutex<Workspace>, &dyn Fn(&str, Value) -> Result<Value, String>) -> TestResult,
) -> TestResult {
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let app = test::mock_builder()
        .manage(Mutex::new(preferences))
        .manage(Mutex::new(workspace))
        .manage(HardwareState(Mutex::new(provider)))
        .invoke_handler(tauri::generate_handler![
            measurement_options,
            super::hardware::measurement_hardware,
            super::hardware::fault_mapping::read_fault_mapping,
            super::hardware::fault_mapping::map_exam_fault
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |command: &str, action: Value| {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: command.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(json!({"action":action})),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize::<Value>()
        .map_err(|why| why.to_string())
    };
    check(&app.state::<Mutex<Workspace>>(), &invoke)
}

#[test]
fn ipc_separates_circuit_history_from_hardware_lifecycle() -> TestResult {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("editor.json");
    let (tx, rx) = mpsc::channel();
    exercise(
        EditorPreferences::read(&path),
        Some(Box::new(Recorder(tx))),
        |state, invoke| {
            let workspace = || state.lock().map_err(|_| "workspace");
            let owner = workspace()?.active().interactive_owner();
            let read = json!({"type":"read","owner":owner});
            let setup = json!({"type":"setup","owner":owner});
            let initial = invoke(read.clone())?;
            assert_eq!(
                initial,
                json!({
                    "owner":owner, "generatorMatching":false, "disableHardware":false,
                    "matchingUnavailable":null, "setupUnavailable":null, "document":null
                })
            );
            let mut opened = invoke(setup.clone())?;
            assert_eq!(opened["hardware"]["devices"], json!([]));
            opened
                .as_object_mut()
                .ok_or("missing reply")?
                .remove("hardware");
            assert_eq!(opened, initial);
            assert_eq!(rx.try_recv()?, "setup");
            assert!(!path.exists());
            let change = apply(&owner, (false, false), (true, true));
            let result = invoke(change.clone())?;
            assert_eq!(result["document"]["interactiveOwner"], owner);
            assert_eq!(result["document"]["modified"], true);
            assert_eq!(result["document"]["canUndo"], true);
            assert_eq!(result["generatorMatching"], true);
            assert_eq!(result["disableHardware"], true);
            assert!(EditorPreferences::read(&path).disable_hardware());
            assert_eq!(rx.try_recv()?, "stop");
            assert!(invoke(setup).is_err_and(|e| e.contains("Hardware is disabled")));
            assert!(invoke(change).is_err_and(|e| e.contains("options changed")));
            assert!(invoke(apply(&owner, (true, true), (true, true)))?["document"].is_null());
            let file = dir.path().join("saved.tsm");
            workspace()?.active_mut().save(&file)?;
            workspace()?.active_mut().sheet.undo();
            assert_eq!(invoke(read.clone())?["generatorMatching"], false);
            assert_eq!(invoke(read)?["disableHardware"], true);
            let other = workspace()?.new_document(false).interactive_owner;
            assert!(
                invoke(apply(&owner, (false, true), (true, false)))
                    .is_err_and(|e| e.contains("active circuit"))
            );
            assert_eq!(
                invoke(json!({"type":"read","owner":other}))?["generatorMatching"],
                false
            );
            assert!(rx.try_recv().is_err());
            let hardware_only = invoke(apply(&other, (false, true), (false, false)))?;
            assert!(hardware_only["document"].is_null());
            assert!(!workspace()?.snapshot().modified);
            assert_eq!(rx.try_recv()?, "start");
            assert!(!EditorPreferences::read(&path).disable_hardware());
            // Opening an existing tab would select its unsaved, undone state.
            let copy = dir.path().join("reloaded.tsm");
            std::fs::copy(file, &copy)?;
            let reopened = workspace()?.open(&copy)?;
            let result = invoke(json!({"type":"read","owner":reopened.interactive_owner}))?;
            assert_eq!(result["generatorMatching"], true);
            assert_eq!(result["disableHardware"], false);
            Ok(())
        },
    )
}

#[test]
fn ipc_rejects_bad_values_and_unavailable_actions_before_writing() -> TestResult {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("editor.json");
    exercise(EditorPreferences::read(&path), None, |state, invoke| {
        let native = state
            .lock()
            .map_err(|_| "workspace")?
            .new_native_document(None)?;
        let owner = native.interactive_owner;
        let result = invoke(json!({"type":"read","owner":owner}))?;
        assert_eq!(result["setupUnavailable"], NO_SETUP);
        assert!(invoke(json!({"type":"setup","owner":owner})).is_err_and(|e| e.contains(NO_SETUP)));
        assert!(
            invoke(apply(&owner, (false, false), (true, true)))
                .is_err_and(|e| e.contains("native TSC"))
        );
        let mut malformed = apply(&owner, (false, false), (false, true));
        malformed["disableHardware"] = json!("true");
        assert!(invoke(malformed).is_err());
        assert!(invoke(json!({"type":"apply","owner":owner,"disableHardware":true})).is_err());
        assert!(!path.exists());
        assert_eq!(
            invoke(apply(&owner, (false, false), (false, true)))?["disableHardware"],
            true
        );
        assert!(EditorPreferences::read(&path).disable_hardware());
        Ok(())
    })
}

#[test]
fn ipc_write_failure_preserves_both_choices_and_history() -> TestResult {
    let dir = tempfile::tempdir()?;
    let (tx, rx) = mpsc::channel();
    exercise(
        EditorPreferences::read(dir.path()),
        Some(Box::new(Recorder(tx))),
        |state, invoke| {
            let snapshot = || state.lock().map(|w| w.snapshot()).map_err(|_| "workspace");
            let before = snapshot()?;
            let owner = before.interactive_owner;
            assert!(
                invoke(apply(&owner, (false, false), (true, true)))
                    .is_err_and(|e| e.contains("save the hardware preference"))
            );
            let result = invoke(json!({"type":"read","owner":owner}))?;
            assert_eq!(result["generatorMatching"], false);
            assert_eq!(result["disableHardware"], false);
            assert_eq!(snapshot()?.can_undo, before.can_undo);
            assert!(rx.try_recv().is_err());
            Ok(())
        },
    )
}
