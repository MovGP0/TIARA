use super::*;
use crate::Edit;
use serde_json::{Value, json};
use tauri::{
    WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{self, MockRuntime},
    webview::InvokeRequest,
};
use tiara_circuit::schematic_document::Point;

type Checked<T> = Result<T, Box<dyn std::error::Error>>;

struct Client {
    app: tauri::App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
    owner: String,
}
impl Client {
    fn new(root: &Path) -> Checked<Self> {
        let mut ws = Workspace::default();
        ws.new_document(true);
        let owner = ws
            .edit_schematic(Edit::SelectAll {}, false)?
            .interactive_owner;
        let app = test::mock_builder()
            .manage(Mutex::new(ws))
            .manage(ExitPending::default())
            .manage(Store(root.into()))
            .invoke_handler(tauri::generate_handler![super::schematic_templates])
            .build(test::mock_context(test::noop_assets()))?;
        let window =
            WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
        Ok(Self { app, window, owner })
    }
    fn call(&self, action: Value) -> Result<Value, String> {
        let request = InvokeRequest {
            cmd: "schematic_templates".into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: url::Url::parse("http://tauri.localhost").map_err(error)?,
            body: InvokeBody::Json(json!({"action":action})),
            headers: tauri::http::HeaderMap::new(),
            invoke_key: test::INVOKE_KEY.to_owned(),
        };
        test::get_ipc_response(&self.window, request)
            .map_err(error)?
            .deserialize()
            .map_err(error)
    }
    fn create(&self, name: &str) -> Result<Value, String> {
        self.call(json!({"type":"create","owner":self.owner,"name":name}))
    }
}

#[test]
fn template_selection_survives_restart_and_stages_without_immediate_placement() -> Checked<()> {
    let dir = tempfile::tempdir()?;
    let client = Client::new(dir.path())?;
    let saved = client.create("  Divider  ")?;
    assert!(saved.get("document").is_none());
    let first = &saved["templates"][0];
    assert_eq!(first["name"], "Divider");
    assert_eq!(first["format"], "tsm");
    assert_eq!(first["parts"], 4);
    assert_eq!(first["wires"], 7);
    drop(client);
    let next = Client::new(dir.path())?;
    assert_eq!(next.call(json!({"type":"list"}))?, saved);
    let state = next.app.state::<Mutex<Workspace>>();
    let owner = state
        .lock()
        .map_err(|_| "lock")?
        .new_document(false)
        .interactive_owner;
    let id = &first["id"];
    assert!(
        next.call(json!({"type":"stage","id":id,"owner":next.owner}))
            .is_err()
    );
    let reply = next.call(json!({"type":"stage","id":id,"owner":owner}))?;
    let sheet = &reply["document"];
    assert_eq!(sheet["parts"], json!([]));
    assert_eq!(sheet["modified"], false);
    assert_eq!(
        sheet["pendingSelection"]["parts"].as_array().map(Vec::len),
        Some(4)
    );
    assert_eq!(
        sheet["pendingSelection"]["wires"].as_array().map(Vec::len),
        Some(7)
    );
    let native = state
        .lock()
        .map_err(|_| "lock")?
        .new_native_document(None)?
        .interactive_owner;
    assert!(
        next.call(json!({"type":"stage","id":id,"owner":native}))
            .is_err_and(|e| e.contains(".tsm"))
    );
    Ok(())
}

#[test]
fn templates_preview_and_edit_copies_then_publish_only_the_matching_revision() -> Checked<()> {
    let dir = tempfile::tempdir()?;
    let client = Client::new(dir.path())?;
    let saved = client.create("Divider")?;
    let id = &saved["templates"][0]["id"];
    let state = client.app.state::<Mutex<Workspace>>();
    // A thumbnail reads the selected revision even with a writer lock.
    let lock = File::open(dir.path().join(".lock"))?;
    lock.try_lock()?;
    let preview = client.call(json!({"type":"preview","id":id}))?;
    drop(lock);
    assert_eq!(
        preview["document"]["wires"].as_array().map(Vec::len),
        Some(7)
    );
    assert_eq!(
        state
            .lock()
            .map_err(|_| "lock")?
            .snapshot()
            .interactive_owner,
        client.owner
    );
    assert!(
        client
            .call(json!({"type":"preview","id":"../../untrusted.key"}))
            .is_err()
    );
    assert!(
        client
            .call(json!({"type":"edit","id":id,"owner":"stale"}))
            .is_err()
    );
    let editing = client.call(json!({"type":"edit","id":id,"owner":client.owner}))?;
    let owner = &editing["document"]["interactiveOwner"];
    assert_ne!(owner, &client.owner);
    assert_eq!(editing["document"]["modified"], true);
    {
        let mut ws = state.lock().map_err(|_| "lock")?;
        ws.edit_schematic(
            Edit::Place {
                kind: "C".into(),
                at: Point::new(54, 24),
            },
            false,
        )?;
    }
    assert!(
        client
            .call(json!({"type":"saveChanges","owner":client.owner,"id":id}))
            .is_err()
    );
    assert_eq!(client.call(json!({"type":"list"}))?, saved);
    let changed = client.call(json!({"type":"saveChanges","owner":owner,"id":id}))?;
    let updated = &changed["updated"];
    assert_eq!(updated["parts"], 5);
    assert_eq!(updated["name"], "Divider");
    assert_ne!(updated["id"], *id);
    for action in ["preview", "edit", "saveChanges"] {
        let mut request = json!({"type":action,"id":id});
        if action != "preview" {
            request["owner"] = owner.clone();
        }
        assert!(
            client
                .call(request)
                .is_err_and(|e| e.contains("changed or removed"))
        );
    }
    let copy = client.call(json!({"type":"preview","id":updated["id"]}))?;
    assert_eq!(copy["document"]["parts"].as_array().map(Vec::len), Some(5));
    Ok(())
}

#[test]
fn renaming_and_replacing_invalidate_every_old_handle() -> Checked<()> {
    let dir = tempfile::tempdir()?;
    let client = Client::new(dir.path())?;
    let original = client.create("Divider")?;
    let id = &original["templates"][0]["id"];
    let renamed = client.call(json!({"type":"rename","id":id,"name":"Reference"}))?;
    let renamed_id = &renamed["templates"][0]["id"];
    assert_ne!(id, renamed_id);
    let state = client.app.state::<Mutex<Workspace>>();
    {
        let mut ws = state.lock().map_err(|_| "lock")?;
        ws.edit_schematic(
            Edit::Place {
                kind: "C".into(),
                at: Point::new(54, 24),
            },
            false,
        )?;
        ws.edit_schematic(Edit::SelectAll {}, false)?;
    }
    assert!(
        client
            .call(json!({"type":"replace","owner":client.owner,"id":id}))
            .is_err()
    );
    assert!(
        client
            .call(json!({"type":"replace","owner":"stale","id":renamed_id}))
            .is_err()
    );
    assert_eq!(client.call(json!({"type":"list"}))?, renamed);
    let replaced = client.call(json!({"type":"replace","owner":client.owner,"id":renamed_id}))?;
    let row = &replaced["templates"][0];
    assert_eq!(row["name"], "Reference");
    assert_eq!(row["parts"], 5);
    assert_ne!(row["id"], *renamed_id);
    assert!(
        client
            .call(json!({"type":"remove","id":renamed_id}))
            .is_err()
    );
    let empty = client.call(json!({"type":"remove","id":row["id"]}))?;
    assert_eq!(empty, json!({"templates":[]}));
    assert_ne!(client.create("Divider")?["templates"][0]["id"], *id);
    Ok(())
}

#[test]
fn names_and_ids_never_select_paths_and_broken_data_does_not_replace_another_template()
-> Checked<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("store");
    let client = Client::new(&root)?;
    assert!(client.create("  ").is_err());
    assert!(client.create("a\nb").is_err());
    assert!(client.create(&"x".repeat(81)).is_err());
    let saved = client.create("../Réseau")?;
    assert!(!dir.path().join("Réseau").exists());
    assert!(client.create("../RÉSEAU").is_err());
    assert!(
        client
            .call(json!({"type":"remove","id":"../Réseau"}))
            .is_err()
    );
    let store = client.app.state::<Store>();
    let path = store.load()?.pop().ok_or("missing template")?.path(&root);
    let mut bytes = fs::read(&path)?;
    *bytes.last_mut().ok_or("missing payload")? ^= 1;
    fs::write(&path, &bytes)?;
    let id = &saved["templates"][0]["id"];
    assert!(
        client
            .call(json!({"type":"stage","owner":client.owner,"id":id}))
            .is_err_and(|e| e.contains(DAMAGED))
    );
    assert!(
        client
            .call(json!({"type":"replace","owner":client.owner,"id":id}))
            .is_err()
    );
    assert_eq!(fs::read(&path)?, bytes);
    bytes[10] ^= 1;
    fs::write(&path, &bytes)?;
    let clean = client.create("Good")?;
    assert_eq!(clean["templates"].as_array().map(Vec::len), Some(1));
    assert_eq!(clean["templates"][0]["name"], "Good");
    assert_eq!(fs::read(path)?, bytes);
    Ok(())
}
