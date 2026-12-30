use crate::Workspace;
use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    Manager, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

#[test]
fn design_tool_ipc_validates_ownership_limits_and_undo() -> Result<(), Box<dyn std::error::Error>> {
    let mut workspace = Workspace::default();
    let before = workspace.new_document(true);
    let app = test::mock_builder()
        .manage(crate::desktop::interpreter::Session::default())
        .manage(Mutex::new(workspace))
        .invoke_handler(tauri::generate_handler![
            super::design_tool_open,
            super::design_tool_preview,
            super::design_tool_apply
        ])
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
        .map_err(|e| e.to_string())?
        .deserialize::<Value>()
        .map_err(|e| e.to_string())
    };
    let dialog = invoke("design_tool_open", &json!({}))?;
    let mut args = json!({"owner":dialog["owner"],"procedure":{
        "title":"Divider","code":"R2:=R1*Vout/(V1-Vout)\nR2=",
        "inputs":[{"name":"Vout","value":"10","min":"200m","max":"V1-200m"}]
    },"run":true});
    let apply = "design_tool_apply";
    assert!(invoke(apply, &args).is_err_and(|why| why.contains("maximum")));
    let state = app.state::<Mutex<Workspace>>();
    assert_eq!(
        state.lock().map_err(|_| "lock")?.snapshot().parts,
        before.parts
    );
    args["procedure"]["inputs"][0]["value"] = json!("2");
    let check = invoke("design_tool_preview", &args)?;
    assert_eq!(check["changes"][0]["value"], "250");
    state.lock().map_err(|_| "lock")?.new_document(true);
    assert!(invoke(apply, &args).is_err_and(|why| why.contains("Reopen")));
    state
        .lock()
        .map_err(|_| "lock")?
        .activate(&before.document_id)?;
    let after = invoke(apply, &args)?;
    assert_eq!(after["documentId"], before.document_id);
    assert_eq!(after["canUndo"], true);
    let undone = state
        .lock()
        .map_err(|_| "lock")?
        .active_mut()
        .edit(crate::editor::Edit::Undo {})?;
    assert_eq!(undone.parts, before.parts);
    Ok(())
}
