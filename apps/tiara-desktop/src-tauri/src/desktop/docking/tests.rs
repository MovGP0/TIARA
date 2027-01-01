use super::*;
use crate::desktop::{gerber, parts, pcb_design, pcb_export};
use crate::{EditorPreferences, Workspace};
use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    Listener,
    ipc::{CallbackFn, InvokeBody},
    test::{self, MockRuntime},
    webview::InvokeRequest,
};

type Checked<T> = Result<T, Box<dyn std::error::Error>>;

fn call(window: &WebviewWindow<MockRuntime>, command: &str, body: Value) -> Result<Value, String> {
    let request = InvokeRequest {
        cmd: command.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: url::Url::parse(if cfg!(any(windows, target_os = "android")) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        })
        .map_err(|why| why.to_string())?,
        body: InvokeBody::Json(body),
        headers: tauri::http::HeaderMap::new(),
        invoke_key: test::INVOKE_KEY.to_owned(),
    };
    test::get_ipc_response(window, request)
        .map_err(|why| why.to_string())?
        .deserialize()
        .map_err(|why| why.to_string())
}

fn preview_in_child(
    child: &WebviewWindow<MockRuntime>,
    wire: &Value,
    other: &str,
) -> Checked<Value> {
    let args = json!({"id": wire["id"]});
    let before = call(child, "dock_snapshot", args.clone())?;
    let mut request = wire.clone();
    request["owner"] = before["interactiveOwner"].clone();
    let preview = call(child, "preview_schematic_route", request.clone())?;
    assert_eq!(preview["moved"], json!([]));
    let unchanged = call(child, "dock_snapshot", args)?;
    assert_eq!(unchanged["wires"], before["wires"]);
    request["id"] = other.into();
    assert!(call(child, "preview_schematic_route", request).is_err());
    Ok(preview)
}

#[test]
fn child_edits_undo_and_save_target_only_its_original_document() -> Checked<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("detached.tsm");
    let mut workspace = Workspace::default();
    let first = workspace.active_mut().save(&path)?.document_id;
    let active = workspace.new_document(false).document_id;
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .manage(Mutex::new(EditorPreferences::read(
            &dir.path().join("editor.ini"),
        )))
        .manage(ExitPending::default())
        .manage(python_shell::Store::default())
        .invoke_handler(|invoke| {
            dispatch(
                invoke,
                tauri::generate_handler![
                    super::dock_open,
                    super::dock_snapshot,
                    super::dock_edit,
                    super::preview_schematic_route,
                    super::dock_save,
                    super::dock_done
                ],
            )
        })
        .build(test::mock_context(test::noop_assets()))?;
    let main = WebviewWindowBuilder::new(&app, MAIN, WebviewUrl::default()).build()?;
    let args = json!({"id":first});
    call(&main, "dock_open", args.clone())?;
    call(&main, "dock_open", args.clone())?;
    assert_eq!(app.webview_windows().len(), 2);
    let child = app
        .get_webview_window(&format!("dock-{first}"))
        .ok_or("missing child")?;
    assert_eq!(
        child.url()?.query(),
        Some(format!("detached={first}").as_str())
    );
    assert!(call(&child, "dock_snapshot", json!({"id":active})).is_err());
    assert!(call(&child, "dock_done", json!({"id":active})).is_err());
    assert!(call(&child, "edit", json!({})).is_err_and(|e| e.contains(WRONG_PANE)));
    assert!(call(&main, "dock_open", json!({"id":"document-1/?path"})).is_err());
    assert!(call(&main, "dock_open", json!({"id":"python"})).is_err());
    let edit = |kind: &str| {
        call(
            &child,
            "dock_edit",
            json!({"id":first,"edit":{"type":kind}}),
        )
    };
    assert!(edit("cut").is_err());
    assert!(
        call(
            &child,
            "dock_edit",
            json!({"id":first,"owner":"expired","edit":{"type":"undo"}})
        )
        .is_err()
    );
    let wire = json!({"id":first,"edit":{"type":"wire","from":{"x":2,"y":1},"to":{"x":8,"y":1}}});
    let preview = preview_in_child(&child, &wire, &active)?;
    let changed = call(&child, "dock_edit", wire.clone())?;
    assert_eq!(preview["wires"], changed["wires"]);
    assert_eq!(changed["documentId"], first);
    assert_eq!(changed["modified"], true);
    assert_eq!(changed["name"], "detached.tsm");
    assert_eq!(edit("undo")?["wires"], json!([]));
    assert_eq!(edit("redo")?["wires"], changed["wires"]);
    assert_eq!(call(&child, "dock_save", args.clone())?["modified"], false);
    assert_eq!(
        call(&main, "dock_snapshot", args.clone())?["wires"],
        changed["wires"]
    );
    let state = app.state::<Mutex<Workspace>>();
    {
        let mut ws = state.lock().map_err(|_| "lock")?;
        assert_eq!(ws.snapshot().document_id, active);
        assert!(ws.snapshot().wires.is_empty());
        assert_eq!(ws.activate(&first)?.wires.len(), 1);
        let prepared = ws.prepare_close();
        ws.finish_close(&prepared, true)?;
    }
    assert!(call(&child, "dock_edit", wire).is_err());
    let (tx, rx) = std::sync::mpsc::channel();
    main.listen("tiara:dock-return", move |event| {
        let _ = tx.send(event.payload().to_owned());
    });
    call(&child, "dock_done", args)?;
    // MockRuntime destroys the window without simulating platform callbacks.
    assert!(child_event(
        &child.as_ref().window(),
        &WindowEvent::Destroyed
    ));
    assert_eq!(rx.try_recv()?, serde_json::to_string(&first)?);
    Ok(())
}

#[test]
fn python_channel_is_scoped_to_one_window() -> Checked<()> {
    let key = "f0101010f0101010f0101010f0101010";
    assert!(pane_url(PYTHON, Some(key))?.ends_with(key));
    assert!(pane_url(PYTHON, Some("a&other=x")).is_err());
    assert!(pane_url(PYTHON, None).is_err());
    Ok(())
}

const CHANNEL: &str = "0123456789abcdef0123456789abcdef";
const OTHER: &str = "11111111111111111111111111111111";

fn panel_app(dir: &std::path::Path) -> Checked<(tauri::App<MockRuntime>, Value)> {
    let path = dir.join("board.tsm");
    tiara_core::macro_file::write(
        &path,
        &tiara_core::macro_file::Macro {
            circuit: pcb_export::tests::pcb_project_fixture().project_document(),
            ..Default::default()
        },
    )?;
    let mut workspace = Workspace::default();
    let source = serde_json::to_value(workspace.open(&path)?)?;
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .manage(ExitPending::default())
        .manage(PanelWindows::default())
        .manage(pcb_design::Store::new(dir.join("pcb.json")))
        .manage(parts::Store::new(dir.join("parts")))
        .manage(gerber::Store::default())
        .invoke_handler(|invoke| {
            dispatch(
                invoke,
                tauri::generate_handler![
                    super::dock_open,
                    super::dock_done,
                    super::dock_snapshot,
                    pcb_design::pcb_design,
                    gerber::close_gerber_layers,
                ],
            )
        })
        .build(test::mock_context(test::noop_assets()))?;
    Ok((app, source))
}

fn panel_open(id: &str, session: &str) -> Value {
    json!({"id":id,"panelDockId":CHANNEL,"panelSession":session})
}

#[test]
fn pcb_window_is_channel_scoped_and_returns_state_before_destroy() -> Checked<()> {
    let dir = tempfile::tempdir()?;
    let (app, source) = panel_app(dir.path())?;
    let main = WebviewWindowBuilder::new(&app, MAIN, WebviewUrl::default()).build()?;
    let pcb = call(
        &main,
        "pcb_design",
        json!({"action":{"kind":"open","owner":source["interactiveOwner"]}}),
    )?;
    let session = pcb["session"].as_str().ok_or("missing session")?;
    let args = panel_open("pcb", session);
    for invalid in [
        json!({"id":"pcb","panelSession":session}),
        panel_open("pcb", "stale"),
        panel_open("gerber", session),
        panel_open("pcb?test", session),
        panel_open("python", session),
        json!({"id":"pcb","panelDockId":CHANNEL.to_uppercase(),"panelSession":session}),
    ] {
        assert!(call(&main, "dock_open", invalid).is_err());
    }
    assert_eq!(app.webview_windows().len(), 1);
    call(&main, "dock_open", args.clone())?;
    call(&main, "dock_open", args)?;
    let child = app
        .get_webview_window("dock-pcb")
        .ok_or("missing detached PCB")?;
    assert_eq!(
        child.url()?.query(),
        Some(format!("detached=pcb&panelDockId={CHANNEL}").as_str())
    );
    assert!(
        call(
            &main,
            "dock_open",
            json!({"id":"pcb","panelSession":session,"panelDockId":OTHER})
        )
        .is_err()
    );
    for action in [
        "dock_snapshot",
        "dock_save",
        "dock_edit",
        "pcb_design",
        "export_gerber_layer",
        "auto_wire",
        "preview_schematic_route",
    ] {
        assert!(call(&child, action, json!({"id":"pcb"})).is_err_and(|e| e.contains(WRONG_PANE)));
    }
    assert!(
        call(
            &child,
            "dock_done",
            json!({"id":"gerber","panelDockId":CHANNEL})
        )
        .is_err()
    );
    assert!(call(&child, "dock_done", json!({"id":"pcb","panelDockId":OTHER})).is_err());
    assert!(call(&child, "dock_done", json!({"id":"pcb"})).is_err());
    let ready = json!({"id":"pcb","panelDockId":CHANNEL,"ready":true});
    assert!(call(&main, "dock_done", ready.clone()).is_err());
    let (tx, rx) = std::sync::mpsc::channel();
    child.listen("tiara:dock-close", move |event| {
        let _ = tx.send(event.payload().to_owned());
    });
    let native = child.as_ref().window();
    assert!(!panels::request_return(&native, "pcb"));
    call(&child, "dock_done", ready)?;
    assert!(panels::request_return(&native, "pcb"));
    assert_eq!(rx.try_recv()?, r#""pcb""#);
    call(&main, "dock_done", json!({"id":"pcb"}))?;
    assert_eq!(rx.try_recv()?, r#""pcb""#);
    let (tx, rx) = std::sync::mpsc::channel();
    main.listen("tiara:dock-return", move |event| {
        let _ = tx.send(event.payload().to_owned());
    });
    call(
        &child,
        "dock_done",
        json!({"id":"pcb","panelDockId":CHANNEL}),
    )?;
    assert!(child_event(&native, &WindowEvent::Destroyed));
    assert_eq!(rx.try_recv()?, r#""pcb""#);
    app.state::<pcb_design::Store>()
        .check_dock_session(session)?;
    assert!(
        app.state::<PanelWindows>()
            .check("pcb", Some(CHANNEL), Some(session))
            .is_err()
    );
    Ok(())
}

#[test]
fn gerber_window_rejects_replaced_session_at_readiness_and_keeps_new_preview() -> Checked<()> {
    let dir = tempfile::tempdir()?;
    let (app, _) = panel_app(dir.path())?;
    let main = WebviewWindowBuilder::new(&app, MAIN, WebviewUrl::default()).build()?;
    let store = app.state::<gerber::Store>();
    let session = store.dock_test_session()?;
    let args = panel_open("gerber", &session);
    call(&main, "dock_open", args.clone())?;
    let child = app
        .get_webview_window("dock-gerber")
        .ok_or("missing detached viewer")?;
    assert_eq!(
        child.url()?.query(),
        Some(format!("detached=gerber&panelDockId={CHANNEL}").as_str())
    );
    assert!(
        call(&child, "close_gerber_layers", json!({"session":session}))
            .is_err_and(|e| e.contains(WRONG_PANE))
    );
    store.check_dock_session(&session)?;
    let next = store.dock_test_session()?;
    assert!(call(&main, "dock_open", args).is_err());
    assert!(call(&main, "dock_open", panel_open("gerber", &next)).is_err());
    assert!(
        call(
            &child,
            "dock_done",
            json!({"id":"gerber","panelDockId":CHANNEL,"ready":true})
        )
        .is_err()
    );
    assert!(!panels::request_return(&child.as_ref().window(), "gerber"));
    call(&main, "dock_done", json!({"id":"gerber"}))?;
    assert!(child_event(
        &child.as_ref().window(),
        &WindowEvent::Destroyed
    ));
    store.check_dock_session(&next)?;
    Ok(())
}

#[test]
fn instrument_windows_route_only_their_own_messages() -> Checked<()> {
    let app = test::mock_builder()
        .manage(InstrumentWindows::default())
        .manage(Mutex::new(Workspace::default()))
        .manage(ExitPending::default())
        .invoke_handler(|invoke| {
            dispatch(
                invoke,
                tauri::generate_handler![
                    super::dock_open,
                    super::instrument_message,
                    super::dock_done,
                    super::dock_snapshot
                ],
            )
        })
        .build(test::mock_context(test::noop_assets()))?;
    let main = WebviewWindowBuilder::new(&app, MAIN, WebviewUrl::default()).build()?;
    let id = "instrument-0123456789abcdef0123456789abcdef";
    let other = "instrument-1123456789abcdef0123456789abcdef";
    for key in [id, other] {
        call(&main, "dock_open", json!({"id": key}))?;
    }
    let child = app
        .get_webview_window(&format!("dock-{id}"))
        .ok_or("missing meter")?;
    let query = |key| json!({"id": key, "message": {"type": "InstrumentSnapshotQuery"}});
    let reply = json!({"id": id, "message": {"type": "InstrumentSnapshotResponse", "view": {}}});
    call(&child, "instrument_message", query(id))?;
    call(&main, "instrument_message", reply.clone())?;
    assert!(call(&child, "instrument_message", query(other)).is_err());
    assert!(call(&child, "instrument_message", reply.clone()).is_err());
    assert!(call(&main, "instrument_message", query(id)).is_err());
    assert!(call(&child, "dock_snapshot", json!({"id": id})).is_err());
    call(&main, "dock_done", json!({"id": id}))?;
    assert!(call(&main, "instrument_message", reply).is_err());
    Ok(())
}
