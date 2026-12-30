use super::{Store, read_sequence};
use crate::{ComponentLibrary, Edit, Workspace};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use tauri::{
    Manager, WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{self, MockRuntime},
    webview::InvokeRequest,
};

type Checked<T> = Result<T, Box<dyn std::error::Error>>;

struct Client {
    app: tauri::App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
    owner: String,
}

impl Client {
    fn new(digital: bool) -> Checked<Self> {
        let mut workspace = Workspace::default();
        workspace.new_document(false);
        if digital {
            workspace.active_mut().open(
                &Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/serial/SerialLink.tsm"),
            )?;
        }
        let owner = workspace.active_mut().interactive_owner();
        let app = test::mock_builder()
            .manage(Mutex::new(workspace))
            .manage(Mutex::new(ComponentLibrary::default()))
            .manage(Store::default())
            .invoke_handler(tauri::generate_handler![
                super::open_serial_monitor,
                super::serial_monitor_action,
                super::load_serial_sequence,
                super::close_serial_monitor,
            ])
            .build(test::mock_context(test::noop_assets()))?;
        let window =
            WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
        Ok(Self { app, window, owner })
    }

    fn call(&self, cmd: &str, body: Value) -> Result<Value, String> {
        let request = InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: url::Url::parse("http://tauri.localhost").map_err(|why| why.to_string())?,
            body: InvokeBody::Json(body),
            headers: tauri::http::HeaderMap::new(),
            invoke_key: test::INVOKE_KEY.to_owned(),
        };
        test::get_ipc_response(&self.window, request)
            .map_err(|why| why.to_string())?
            .deserialize()
            .map_err(|why| why.to_string())
    }

    fn workspace(&self) -> Checked<MutexGuard<'_, Workspace>> {
        self.app
            .state::<Mutex<Workspace>>()
            .inner()
            .lock()
            .map_err(|_| "lock".into())
    }

    fn open(&self) -> Result<Value, String> {
        self.call("open_serial_monitor", json!({"owner":self.owner}))
    }
    fn action(&self, info: &Value, action: Value) -> Result<Value, String> {
        self.call(
            "serial_monitor_action",
            json!({"session":info["session"],"action":action}),
        )
    }
    fn close(&self, info: &Value) -> Result<Value, String> {
        self.call("close_serial_monitor", json!({"session":info["session"]}))
    }
}

fn connect(info: &Value, name: &str) -> Result<Value, String> {
    assert_eq!(info["issue"], Value::Null, "{info}");
    let rx = info["outputs"]
        .as_array()
        .and_then(|list| list.iter().find(|c| c["name"] == name))
        .ok_or_else(|| format!("Missing {name} in {info}"))?;
    let tx = info["inputs"]
        .as_array()
        .and_then(|list| list.iter().find(|c| c["name"] == "TX"))
        .ok_or_else(|| format!("Missing TX in {info}"))?;
    Ok(
        json!({"type":"connect","config":{"tx":tx["net"],"rx":rx["net"],"baud":115_200,"dataBits":8,"stopBits":1,"parity":"none"}}),
    )
}

#[test]
fn gate_output_is_polled_once_and_a_different_channel_requires_reconnect() -> Checked<()> {
    // TX passes through an OR gate with Hold low. Hold itself is not a UART line.
    let client = Client::new(true)?;
    let info = client.open()?;
    assert!(client.open().is_err_and(|e| e.contains("already open")));
    let send = json!({"type":"send","text":"Hi","cr":true,"lf":true});
    let poll = json!({"type":"poll"});
    assert_eq!(client.action(&info, send.clone())?["connected"], false);
    assert!(
        client
            .action(&info, connect(&info, "Hold")?)
            .is_err_and(|e| e.contains("idle high"))
    );
    let reply = client.action(&info, connect(&info, "RX")?)?;
    assert_eq!(reply["connected"], true);
    let response = client.action(&info, send.clone())?;
    assert_eq!(response["issue"], Value::Null, "{response}");
    assert_eq!(response["received"], "");
    assert_eq!(client.action(&info, poll.clone())?["received"], "Hi\r\n");
    assert_eq!(client.action(&info, poll.clone())?["received"], "");
    client.action(&info, json!({"type":"advance"}))?;
    client.action(&info, json!({"type":"send","text":"","cr":true,"lf":false}))?;
    assert_eq!(client.action(&info, poll.clone())?["received"], "\r");
    client.action(&info, json!({"type":"disconnect"}))?;
    let mut listen = connect(&info, "RX")?;
    listen["config"]["tx"] = json!(0);
    client.action(&info, listen)?;
    assert_eq!(client.action(&info, poll.clone())?["received"], "");
    client.action(&info, json!({"type":"advance"}))?;
    assert_eq!(client.action(&info, poll.clone())?["received"], "A");
    client.workspace()?.new_document(false);
    let lost = client.action(&info, poll)?;
    assert_eq!(lost["connected"], false);
    assert!(
        lost["issue"]
            .as_str()
            .is_some_and(|s| s.contains("changed"))
    );
    client.close(&info)?;
    assert!(
        client
            .action(&info, send)
            .is_err_and(|e| e.contains("closed"))
    );
    Ok(())
}

#[test]
fn timed_sequence_is_staged_validated_and_replayed_before_manual_traffic() -> Checked<()> {
    let client = Client::new(true)?;
    let info = client.open()?;
    let update = |text: &str| json!({"type":"sequence","sequence":{"enabled":true,"text":text}});
    let text = "0m, \"OK\\r\"\n2m, 0x41, 0x0a";
    client.action(&info, update(text))?;
    assert!(client.action(&info, update("2m, 0x100")).is_err());
    client.close(&info)?;
    let next = client.open()?;
    assert_eq!(next["sequence"]["text"], text);
    client.close(&info)?;
    client.action(&next, connect(&next, "RX")?)?;
    client.action(
        &next,
        json!({"type":"send","text":"µ","cr":false,"lf":false}),
    )?;
    assert_eq!(
        client.action(&next, json!({"type":"poll"}))?["received"],
        "OK\rA\nµ"
    );
    Ok(())
}

fn sequence(enabled: bool, text: &str) -> Value {
    json!({"type":"sequence","sequence":{"enabled":enabled,"text":text}})
}

#[test]
fn draft_sequences_survive_reopen_and_wait_for_connect() -> Checked<()> {
    let folder = tempfile::tempdir()?;
    for enabled in [false, true] {
        let client = Client::new(true)?;
        let info = client.open()?;
        let update = sequence(enabled, "0, \"µ\"\n2m, 0x41");
        client.action(&info, update.clone())?;
        let edited = client.workspace()?.snapshot();
        assert!(edited.modified && edited.can_undo);
        client.close(&info)?;
        let path = folder.path().join(format!("sequence-{enabled}.tsm"));
        assert!(!client.workspace()?.active_mut().save(&path)?.modified);

        let mut fresh = Client::new(false)?;
        let loaded = fresh.workspace()?.active_mut().open(&path)?;
        assert!(!loaded.modified && !loaded.can_undo);
        fresh.owner = loaded.interactive_owner;
        let restored = fresh.open()?;
        assert_eq!(restored["sequence"], update["sequence"]);
        let poll = json!({"type":"poll"});
        let idle = fresh.action(&restored, poll.clone())?;
        assert_eq!(idle["connected"], false);
        assert_eq!(idle["received"], "");
        fresh.action(&restored, connect(&restored, "RX")?)?;
        let received = fresh.action(&restored, poll)?;
        assert_eq!(received["connected"], true);
        assert_eq!(received["received"], if enabled { "µA" } else { "" });
        assert!(!fresh.workspace()?.snapshot().modified);
        fresh.close(&restored)?;
    }
    Ok(())
}

#[test]
fn failed_or_repeated_edits_preserve_serial_history() -> Checked<()> {
    let client = Client::new(true)?;
    let info = client.open()?;
    let update = sequence(false, "0, \"ready\"");
    client.action(&info, update.clone())?;
    client.action(&info, update.clone())?;
    let undone = client.workspace()?.active_mut().edit(Edit::Undo {})?;
    assert!(!undone.modified && !undone.can_undo && undone.can_redo);
    let stale = client.action(&info, update.clone())?;
    assert!(stale["issue"].is_string());
    client.close(&info)?;

    let reset = client.open()?;
    assert_eq!(reset["sequence"], info["sequence"]);
    assert!(client.action(&reset, sequence(true, "1m, 0x100")).is_err());
    let unchanged = client.workspace()?.snapshot();
    assert!(!unchanged.modified && !unchanged.can_undo && unchanged.can_redo);
    client.close(&reset)?;
    let redone = client.workspace()?.active_mut().edit(Edit::Redo {})?;
    assert!(redone.modified && redone.can_undo && !redone.can_redo);
    assert_eq!(client.open()?["sequence"], update["sequence"]);
    Ok(())
}

#[test]
fn a_stale_monitor_cannot_change_another_sheet() -> Checked<()> {
    let client = Client::new(true)?;
    let original = client.workspace()?.snapshot().document_id;
    let info = client.open()?;
    let update = sequence(true, "1m, 0x41");
    client.action(&info, update.clone())?;
    let other = client.workspace()?.new_document(false);
    let stale = client.action(&info, sequence(false, "0, 0x42"))?;
    assert!(stale["issue"].is_string());
    client.close(&info)?;
    let second = client.call(
        "open_serial_monitor",
        json!({"owner":other.interactive_owner}),
    )?;
    assert_eq!(second["sequence"], info["sequence"]);
    assert!(!client.workspace()?.snapshot().modified);
    client.close(&second)?;
    client.workspace()?.activate(&original)?;
    assert_eq!(client.open()?["sequence"], update["sequence"]);
    Ok(())
}

#[test]
fn unsupported_sheet_and_stale_file_picker_do_not_access_any_port() -> Checked<()> {
    let client = Client::new(false)?;
    assert!(
        client
            .call("open_serial_monitor", json!({"owner":"wrong"}))
            .is_err()
    );
    let info = client.open()?;
    assert!(
        info["issue"]
            .as_str()
            .is_some_and(|s| s.contains("digital timing"))
    );
    assert!(
        client
            .call("load_serial_sequence", json!({"session":"stale"}))
            .is_err()
    );
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("serial.txt");
    std::fs::write(&path, b"0, \"\x80\"\r\n")?;
    assert_eq!(read_sequence(&path)?, "0, \"€\"\n");
    std::fs::write(&path, vec![0; 256 * 1024 + 1])?;
    assert!(read_sequence(&path).is_err());
    Ok(())
}
