use super::Selected;
use crate::Workspace;
use crate::editor::reconciliation::tests::draft;
use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    Manager, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

#[test]
fn reconciliation_commands_stage_real_file_data_and_reject_switched_tabs()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let target = directory.path().join("base.tsm");
    let source = directory.path().join("edits.tsm");
    draft("1k", "2k", &target)?;
    draft("3k", "4k", &source)?;
    let mut workspace = Workspace::default();
    let base = workspace.open(&target)?;
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .invoke_handler(tauri::generate_handler![
            super::begin_reconciliation,
            super::pick_reconciliation,
            super::stage_reconciliation,
            super::commit_reconciliation,
            super::discard_reconciliation,
            crate::desktop::snapshot,
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |cmd: &str, body: Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(body),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize::<Value>()
        .map_err(|why| why.to_string())
    };
    let begin = || {
        invoke(
            "begin_reconciliation",
            json!({"owner":base.interactive_owner}),
        )
    };
    let review = begin()?;
    assert_eq!(review["current"][0]["reference"], "U1");
    assert!(review["current"][0]["modifiedMs"].is_u64());
    let state = app.state::<Mutex<Workspace>>();
    // Substitute the user picking the path. Exercise the command's stale
    // guard without opening a native file dialog in the test runner.
    let picked = state.lock().map_err(|_| "workspace")?.pick_reconciliation(
        review["token"].as_str().ok_or("missing token")?,
        Selected::read(&source)?,
    )?;
    let picked = serde_json::to_value(picked)?;
    assert!(invoke("pick_reconciliation", json!({"token":review["token"]})).is_err());
    let staged = invoke(
        "stage_reconciliation",
        json!({"token":picked["token"],"ids":[picked["selected"][1]["id"]]}),
    )?;
    assert_eq!(staged["changed"], json!([base.parts[1].id.number()]));
    assert_eq!(invoke("snapshot", json!({}))?["modified"], false);
    state.lock().map_err(|_| "workspace")?.new_document(false);
    let args = json!({"token":staged["token"]});
    assert!(invoke("commit_reconciliation", args.clone()).is_err());
    invoke("discard_reconciliation", args.clone())?;
    state
        .lock()
        .map_err(|_| "workspace")?
        .activate(&base.document_id)?;
    assert!(invoke("commit_reconciliation", args).is_err());
    let next = begin()?;
    let picked = state.lock().map_err(|_| "workspace")?.pick_reconciliation(
        next["token"].as_str().ok_or("missing token")?,
        Selected::read(&source)?,
    )?;
    let picked = serde_json::to_value(picked)?;
    let staged = invoke(
        "stage_reconciliation",
        json!({"token":picked["token"],"ids":[picked["selected"][0]["id"]]}),
    )?;
    let accepted = invoke("commit_reconciliation", json!({"token":staged["token"]}))?;
    assert_eq!(accepted["documentId"], base.document_id);
    assert_eq!(accepted["modified"], true);
    assert_eq!(accepted["canUndo"], true);
    Ok(())
}
