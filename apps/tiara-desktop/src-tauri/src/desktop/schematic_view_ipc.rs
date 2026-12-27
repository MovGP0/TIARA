use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

#[test]
fn schematic_view_ipc_is_editor_owned_and_rejects_3d() -> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("editor.json");
    // No workspace or active document is needed to choose the display mode.
    let app = test::mock_builder()
        .manage(Mutex::new(crate::EditorPreferences::read(&path)))
        .invoke_handler(tauri::generate_handler![super::select_schematic_view])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let select = |command: &str| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: "select_schematic_view".into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(json!({"command": command})),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize::<Value>()
        .map_err(|why| why.to_string())
    };
    assert!(select("mn3DView").is_err_and(|why| why.contains("3D View")));
    assert!(!path.exists());
    assert_eq!(select("mn2DView")?, Value::Null);
    let saved: Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert_eq!(saved["enable_3d_shapes"], false);
    Ok(())
}
