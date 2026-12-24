use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

pub(super) struct Picker(Mutex<Vec<Option<PathBuf>>>);
impl Picker {
    pub(super) fn choose(&self) -> Option<PathBuf> {
        self.0.lock().ok()?.pop().flatten()
    }
}

#[test]
fn linked_spice_refresh_uses_picker_and_owner_only() -> Result<(), Box<dyn std::error::Error>> {
    use crate::editor::macro_wizard::linked_tests::{path, place};
    let file = path("desktop.lib");
    let mut workspace = crate::Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    let id = place(editor, &file)?;
    let args = json!({"owner": editor.interactive_owner(), "id":id, "path":"never-used.lib"});
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .manage(Picker(Mutex::new(vec![Some(file.clone()), None])))
        .invoke_handler(tauri::generate_handler![super::refresh_spice_link])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |cmd: &str, args: &Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(args.clone()),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize::<Value>()
        .map_err(|why| why.to_string())
    };

    let cmd = "refresh_spice_link";
    assert!(invoke(cmd, &json!({"owner":"stale","id":id})).is_err());
    assert!(invoke(cmd, &args)?.is_null());
    let updated = invoke(cmd, &args)?;
    assert_eq!(updated["spiceLink"]["resolved"], true);
    assert_eq!(
        updated["spiceLink"]["file"],
        file.file_name().unwrap().to_string_lossy().as_ref()
    );
    assert!(!updated.to_string().contains(".SUBCKT"));
    std::fs::remove_file(file)?;
    Ok(())
}
