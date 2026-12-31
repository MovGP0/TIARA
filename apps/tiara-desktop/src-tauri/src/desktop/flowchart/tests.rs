use super::*;

mod mcu;
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct Paths(Mutex<VecDeque<Option<PathBuf>>>);
impl Paths {
    pub(super) fn choose(&self) -> Option<PathBuf> {
        self.0.lock().ok()?.pop_front().flatten()
    }
}

use serde_json::{Value, json};
use std::fs;
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

type Test<T = ()> = Result<T, Box<dyn std::error::Error>>;

struct App(tauri::App<test::MockRuntime>);

impl App {
    fn new() -> Test<Self> {
        let app = test::mock_builder()
            .manage(Mutex::new(crate::Workspace::default()))
            .manage(Store::default())
            .manage(ExitPending::default())
            .manage(Paths::default())
            .invoke_handler(tauri::generate_handler![flowchart, set_flowchart_draft])
            .build(test::mock_context(test::noop_assets()))?;
        for label in ["main", "other"] {
            WebviewWindowBuilder::new(&app, label, tauri::WebviewUrl::default()).build()?;
        }
        Ok(Self(app))
    }
    fn pick(&self, path: Option<PathBuf>) -> Test {
        self.0
            .state::<Paths>()
            .0
            .lock()
            .map_err(|_| "paths")?
            .push_back(path);
        Ok(())
    }
    fn ipc(&self, window: &str, cmd: &str, body: Value) -> Result<Value, String> {
        let window = self
            .0
            .get_webview_window(window)
            .ok_or("missing test window")?;
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url::Url::parse("http://tauri.localhost").map_err(|why| why.to_string())?,
                body: InvokeBody::Json(body),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize::<Value>()
        .map_err(|why| why.to_string())
    }
    fn send(&self, view: &Value, action: Value) -> Result<Value, String> {
        self.ipc("main","flowchart",json!({"request":{"session":view["session"],"revision":view["revision"].as_u64().unwrap_or_default(),"action":action}}))
    }
    fn start(&self) -> Result<Value, String> {
        self.send(&Value::Null, json!({"type":"new","discard":false}))
    }
}

#[test]
fn edit_undo_and_save_a_delay_then_reopen_the_same_graph() -> Test {
    let app = App::new()?;
    let folder = tempfile::tempdir()?;
    let file = folder.path().join("timer.tfc");
    let start = app.start()?;
    assert_eq!(
        start["blocks"][1]["spec"],
        json!({"kind":"delay","micros":false,"duration":10})
    );
    assert_eq!(start["connections"][0]["source"], 0);
    assert_eq!(start["dirty"], false);
    assert_eq!(start["problem"], "");
    let delay = app.send(
        &start,
        json!({"type":"update","id":1,"block":{"kind":"delay","micros":true,"duration":20}}),
    )?;
    assert_eq!(delay["dirty"], true);
    assert_eq!(delay["blocks"][1]["captions"][0], "Delay 20 us");
    assert_ne!(start["generated"]["hex"], delay["generated"]["hex"]);
    assert!(app.send(&start, json!({"type":"undo"})).is_err());
    let undone = app.send(&delay, json!({"type":"undo"}))?;
    assert_eq!(undone["dirty"], false);
    assert_eq!(undone["generated"], start["generated"]);
    let redone = app.send(&undone, json!({"type":"redo"}))?;
    app.pick(Some(file.clone()))?;
    let saved = app.send(&redone, json!({"type":"save"}))?;
    assert_eq!(saved["name"], "timer.tfc");
    assert_eq!(saved["dirty"], false);
    let labeled = app.send(&saved, json!({"type":"label","id":1,"text":"wait"}))?;
    let saved = app.send(&labeled, json!({"type":"save"}))?;
    app.pick(Some(file))?;
    let reopened = app.send(&saved, json!({"type":"open","discard":false}))?;
    assert_ne!(saved["session"], reopened["session"]);
    assert_eq!(reopened["blocks"][1]["userLabel"], "wait");
    assert_eq!(reopened["generated"], delay["generated"]);
    assert_eq!(reopened["canUndo"], false);
    assert!(
        app.send(&saved, json!({"type":"close","discard":true}))
            .is_err()
    );
    Ok(())
}

#[test]
fn generated_files_come_from_the_accepted_chart_and_missing_branches_disable_export() -> Test {
    let app = App::new()?;
    let folder = tempfile::tempdir()?;
    let mut view = app.start()?;
    for ext in ["asm", "lst", "hex"] {
        let path = folder.path().join(format!("program.{ext}"));
        app.pick(Some(path.clone()))?;
        view = app.send(&view, json!({"type":"export","format":ext}))?;
        let text = fs::read_to_string(path)?;
        assert!(!text.is_empty());
        assert_eq!(view["generated"][ext], text);
        if ext == "hex" {
            assert!(text.trim_end().ends_with(":00000001FF"));
        }
    }
    let missing = app.send(&view, json!({"type":"disconnect","source":1,"branch":0}))?;
    assert!(missing["generated"].is_null());
    assert!(
        !missing["problem"]
            .as_str()
            .ok_or("missing reason")?
            .is_empty()
    );
    let destination = folder.path().join("unchanged.hex");
    fs::write(&destination, "previous")?;
    app.pick(Some(destination.clone()))?;
    assert!(
        app.send(&missing, json!({"type":"export","format":"hex"}))
            .is_err()
    );
    assert_eq!(fs::read_to_string(destination)?, "previous");
    let restored = app.send(
        &missing,
        json!({"type":"connect","source":1,"branch":0,"destination":2}),
    )?;
    assert_eq!(restored["generated"], view["generated"]);
    Ok(())
}

#[test]
fn cancelled_or_failed_replacements_and_external_changes_do_not_lose_edits() -> Test {
    let app = App::new()?;
    let folder = tempfile::tempdir()?;
    let file = folder.path().join("protected.tfc");
    let bad = folder.path().join("bad.tfc");
    fs::write(&bad, 112_u32.to_le_bytes())?;
    let view = app.start()?;
    app.pick(Some(file.clone()))?;
    let view = app.send(&view, json!({"type":"saveAs"}))?;
    let original = fs::read(&file)?;
    let moved = app.send(&view, json!({"type":"move","id":1,"x":340,"y":180}))?;
    assert_eq!(moved["blocks"][1]["x"], 340);
    assert!(
        app.send(&moved, json!({"type":"close","discard":false}))
            .is_err()
    );
    app.pick(None)?;
    assert!(
        app.send(&moved, json!({"type":"open","discard":true}))?
            .is_null()
    );
    app.pick(Some(bad))?;
    assert!(
        app.send(&moved, json!({"type":"open","discard":true}))
            .is_err_and(|e| e.contains("112"))
    );
    fs::write(&file, b"another writer")?;
    assert!(
        app.send(&moved, json!({"type":"save"}))
            .is_err_and(|e| e.contains("changed on disk"))
    );
    assert_eq!(fs::read(&file)?, b"another writer");
    let copy = folder.path().join("different.tfc");
    app.pick(Some(copy.clone()))?;
    let saved = app.send(&moved, json!({"type":"saveAs"}))?;
    assert_ne!(fs::read(&copy)?, original);
    assert_eq!(saved["dirty"], false);
    Ok(())
}

#[test]
fn drafts_revisions_wrong_windows_and_exit_guard_protect_the_session() -> Test {
    let app = App::new()?;
    let view = app.start()?;
    assert!(app.start().is_err());
    let close = json!({"type":"close","discard":false});
    let body = json!({"session":view["session"],"dirty":true});
    assert!(
        app.ipc("other", "set_flowchart_draft", body.clone())
            .is_err()
    );
    app.ipc("main", "set_flowchart_draft", body)?;
    assert!(app.send(&view, close.clone()).is_err());
    assert!(app.ipc("other","flowchart",json!({"request":{"session":view["session"],"revision":0,"action":{"type":"close","discard":true}}})).is_err());
    let exiting = app.0.state::<ExitPending>();
    exiting.0.store(true, std::sync::atomic::Ordering::Release);
    assert!(
        app.send(&view, json!({"type":"close","discard":true}))
            .is_err()
    );
    exiting.0.store(false, std::sync::atomic::Ordering::Release);
    app.ipc(
        "main",
        "set_flowchart_draft",
        json!({"session":view["session"],"dirty":false}),
    )?;
    assert!(app.send(&view, close)?.is_null());
    assert!(
        app.send(&view, json!({"type":"new","discard":true}))
            .is_err()
    );
    Ok(())
}

#[test]
fn build_a_two_input_adder_and_check_target_specific_output() -> Test {
    let app = App::new()?;
    let mut view = app.start()?;
    assert_eq!(view["target"], "PIC16F73");
    view = app.send(&view, json!({"type":"target","target":"PIC16F84A"}))?;
    view = app.send(&view, json!({"type":"target","target":"PIC16F73"}))?;
    assert_eq!(view["dirty"], false);
    for id in [1, 2] {
        view = app.send(&view, json!({"type":"delete","id":id}))?;
    }
    let mut source = 0;
    let mut first = 0;
    for (i, spec) in [
        json!({"kind":"read","port":"PORTA","variable":"x","mask":255}),
        json!({"kind":"read","port":"PORTB","variable":"y","mask":255}),
        json!({"kind":"copy","variable":"z","source":"x"}),
        json!({"kind":"add","variable":"z","source":"y"}),
        json!({"kind":"writeVariable","port":"PORTC","variable":"z","mask":255}),
    ]
    .into_iter()
    .enumerate()
    {
        view = app.send(
            &view,
            json!({"type":"add","x":160,"y":180+120*i,"block":spec}),
        )?;
        let block = &view["blocks"][i + 1];
        let id = block["id"].as_u64().ok_or("missing id")?;
        if i == 0 {
            first = id;
        }
        assert_eq!(block["spec"], spec);
        view = app.send(
            &view,
            json!({"type":"connect","source":source,"branch":0,"destination":id}),
        )?;
        source = id;
    }
    view = app.send(
        &view,
        json!({"type":"connect","source":source,"branch":0,"destination":first}),
    )?;
    assert_eq!(view["problem"], "");
    let asm = view["generated"]["asm"].as_str().ok_or("no assembly")?;
    assert!(asm.contains("P=16F73"));
    assert!(asm.contains("ADDWF"));
    let other = app.send(&view, json!({"type":"target","target":"PIC16F84A"}))?;
    assert!(other["generated"].is_null());
    assert!(
        other["problem"]
            .as_str()
            .ok_or("missing reason")?
            .contains("PORTC")
    );
    Ok(())
}

#[test]
fn example_opens_as_a_clean_chart_and_requires_a_port_c_target() -> Test {
    let app = App::new()?;
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../examples/flowchart/Port adder.tfc");
    app.pick(Some(path))?;
    let view = app.send(&Value::Null, json!({"type":"open","discard":false}))?;
    assert_eq!(view["dirty"], false);
    assert_eq!(view["name"], "Port adder.tfc");
    assert_eq!(view["target"], "PIC16F73");
    assert!(view["generated"]["hex"].is_string());
    let view = app.send(&view, json!({"type":"target","target":"PIC16F84A"}))?;
    assert!(view["generated"].is_null());
    let ready = app.send(&view, json!({"type":"target","target":"PIC16F73"}))?;
    assert_eq!(ready["problem"], "");
    assert_eq!(ready["dirty"], false);
    assert_eq!(
        ready["connections"][5]["destination"],
        ready["blocks"][1]["id"]
    );
    assert!(ready["generated"]["hex"].is_string());
    Ok(())
}
