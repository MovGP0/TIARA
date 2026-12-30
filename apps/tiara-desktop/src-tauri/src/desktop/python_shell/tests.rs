use super::{ExitPending, Store, runner};
use crate::Workspace;
use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    Manager, WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{self, MockRuntime},
    webview::InvokeRequest,
};

type Checked<T> = Result<T, Box<dyn std::error::Error>>;

const DIVIDER: &str = r#"# Voltage divider
supply = 5.0
r1 = 1000
r2 = 1000

current = supply / (r1 + r2)
voltage = current * r2

print(f"Output voltage   {voltage:.2f} V")
print(f"Series current   {current * 1000:.2f} mA")
"#;

struct Client {
    app: tauri::App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
    owner: String,
}

impl Client {
    fn new() -> Checked<Self> {
        let mut workspace = Workspace::default();
        let owner = workspace.new_document(false).interactive_owner;
        let app = test::mock_builder()
            .manage(Mutex::new(workspace))
            .manage(Store::default())
            .manage(ExitPending::default())
            .invoke_handler(tauri::generate_handler![
                super::open_python_shell,
                super::python_shell_file,
                super::python_shell_run,
                super::python_shell_stop,
                super::python_shell_place,
                super::close_python_shell,
            ])
            .build(test::mock_context(test::noop_assets()))?;
        let window =
            WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
        Ok(Self { app, window, owner })
    }

    fn invoke(&self, command: &str, body: Value) -> Result<Value, String> {
        let request = InvokeRequest {
            cmd: command.into(),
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

    fn open(&self, id: Option<u32>) -> Result<Value, String> {
        self.invoke("open_python_shell", json!({"owner":self.owner,"id":id}))
    }

    fn place(&self, session: &Value, source: &str) -> Result<Value, String> {
        self.invoke(
            "python_shell_place",
            json!({
                "session":session,"text":source,"at":{"x":14,"y":12},
                "font":{"family":"Consolas","size":16,"bold":true,"italic":false}
            }),
        )
    }
}

#[test]
fn rejects_stale_owner_and_unauthorized_session_before_execution() -> Checked<()> {
    let client = Client::new()?;
    assert!(
        client
            .invoke("open_python_shell", json!({"owner":"wrong"}))
            .is_err_and(|e| e.contains("different schematic"))
    );
    let invalid = json!({"session":"stale","source":"print(1)","mode":"normal","prompt":false});
    assert!(
        client
            .invoke("python_shell_run", invalid)
            .is_err_and(|e| e.contains("session is closed"))
    );
    Ok(())
}

#[test]
fn run_reports_real_output_and_a_fresh_modal_owns_each_placement() -> Checked<()> {
    let client = Client::new()?;
    if std::env::var_os("TIARA_PYTHON").is_none() && runner::discover().is_err() {
        assert!(
            client
                .open(None)
                .is_err_and(|why| why.contains("Python distribution not found"))
        );
        return Ok(());
    }
    let opened = client.open(None)?;
    assert!(
        opened["version"]
            .as_str()
            .is_some_and(|s| s.starts_with("Python 3."))
    );
    let token = &opened["session"];
    let result = client.invoke(
        "python_shell_run",
        json!({
            "session":token,"mode":"normal","prompt":false,
            "source":DIVIDER
        }),
    )?;
    assert_eq!(result["exitCode"], 0);
    let output = result["output"].as_str().ok_or("missing output")?;
    assert_eq!(
        output.lines().collect::<Vec<_>>(),
        ["Output voltage   2.50 V", "Series current   2.50 mA"]
    );
    let invalid = client.invoke(
        "python_shell_run",
        json!({
            "session":token,"mode":"normal","prompt":true,"source":"1/0"
        }),
    )?;
    assert_ne!(invalid["exitCode"], 0);
    assert!(
        invalid["output"]
            .as_str()
            .is_some_and(|s| s.contains("ZeroDivisionError"))
    );
    let new_file = client.invoke(
        "python_shell_file",
        json!({
            "session":token,"mode":"normal","action":"new","text":""
        }),
    )?;
    assert_eq!(new_file["path"], "noname.py");
    let source = DIVIDER;
    let placed = client.place(token, source)?;
    let note = &placed["notes"][0];
    assert_eq!(note["purpose"], "PythonScript");
    assert_eq!(note["text"], source);
    let id = serde_json::from_value(note["id"].clone())?;
    client.invoke("close_python_shell", json!({"session":token}))?;

    let editing = client.open(Some(id))?;
    assert_eq!(editing["script"]["text"], source);
    assert_eq!(editing["script"]["font"]["family"], "Consolas");
    let next = &editing["session"];
    assert_ne!(token, next);
    assert!(client.place(token, "old").is_err());
    let updated = client.place(next, "print(123)")?;
    assert_eq!(updated["notes"][0]["id"], id);
    assert_eq!(updated["notes"][0]["text"], "print(123)");
    assert!(
        client
            .place(next, "stale")
            .is_err_and(|e| e.contains("changed"))
    );
    let workspace = client.app.state::<Mutex<Workspace>>();
    workspace
        .lock()
        .map_err(|_| "workspace lock")?
        .new_document(false);
    assert!(
        client
            .place(next, "other")
            .is_err_and(|e| e.contains("different schematic"))
    );
    assert!(
        workspace
            .lock()
            .map_err(|_| "workspace lock")?
            .snapshot()
            .notes
            .is_empty()
    );
    client.invoke("close_python_shell", json!({"session":next}))?;
    Ok(())
}
