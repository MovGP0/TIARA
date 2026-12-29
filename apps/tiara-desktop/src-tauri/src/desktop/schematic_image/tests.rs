use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    Manager, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

#[test]
fn image_import_keeps_original_tab_and_rejects_replayed_review()
-> Result<(), Box<dyn std::error::Error>> {
    let mut ws = crate::Workspace::default();
    let before = serde_json::to_value(ws.new_document(false))?;
    let owner = &before["interactiveOwner"];
    let app = test::mock_builder()
        .manage(Mutex::new(ws))
        .invoke_handler(tauri::generate_handler![super::import_schematic_image])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let run = |circuit: &Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: "import_schematic_image".into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(json!({"owner":owner,"name":"Divider","circuit":circuit})),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize()
        .map_err(|why| why.to_string())
    };
    let graph: Value = serde_json::from_str(include_str!(
        "../../../../examples/image-import/Divider.json"
    ))?;
    let mut invalid = graph.clone();
    invalid["parts"][0]["value"] = json!("");
    assert!(run(&invalid).is_err());
    let state = window.state::<Mutex<crate::Workspace>>();
    assert_eq!(
        serde_json::to_value(state.lock().map_err(|_| "state")?.snapshot())?,
        before
    );
    let imported = run(&graph)?;
    assert_ne!(imported["documentId"], before["documentId"]);
    assert_eq!(
        imported["parts"].as_array().ok_or("missing parts")?.len(),
        4
    );
    assert!(run(&graph).is_err());
    let restored = state
        .lock()
        .map_err(|_| "state")?
        .activate(before["documentId"].as_str().ok_or("missing original")?)?;
    assert!(restored.parts.is_empty());
    Ok(())
}
