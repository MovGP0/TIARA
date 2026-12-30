use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

#[test]
fn exam_manager_uses_the_selected_version_only_in_its_test_copy()
-> Result<(), Box<dyn std::error::Error>> {
    let mut workspace = crate::Workspace::default();
    let original = workspace.new_document(true);
    let id = original
        .parts
        .iter()
        .find(|p| p.label == "R1")
        .ok_or("missing R1")?
        .id
        .number();
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .invoke_handler(tauri::generate_handler![
            super::exam_manager,
            super::activate_document,
            super::snapshot,
            super::operating_point,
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
    let send = |snapshot: &Value, action: Value| {
        invoke(
            "exam_manager",
            json!({"owner":original.interactive_owner, "token":snapshot["examManager"]["token"], "action":action}),
        )
    };
    let displayed = send(&Value::Null, json!({"type":"toggle"}))?;
    assert_eq!(displayed["examManager"]["version"], 0);
    let fault = json!({"type":"setFault","id":id,"value":"3k"});
    assert!(send(&displayed, fault.clone()).is_err());
    let created = send(&displayed, json!({"type":"newVersion"}))?;
    assert_eq!(created["examManager"]["versions"], json!([1]));
    assert!(send(&displayed, json!({"type":"deleteVersion"})).is_err());
    let updated = send(&created, fault)?;
    assert_eq!(
        updated["examManager"]["faults"],
        json!([{"id":id,"value":"3k"}])
    );
    let answered = send(
        &updated,
        json!({"type":"saveAnswer","index":null,"text":"2.5 V","correct":true}),
    )?;
    let authored = send(
        &answered,
        json!({"type":"saveHint","index":null,"insert":false,"text":"Check R1","penalty":15}),
    )?;
    assert_eq!(authored["examManager"]["answers"][0]["correct"], true);
    assert_eq!(authored["examManager"]["hints"][0]["penalty"], 15);
    let voltage = || -> Result<f64, String> {
        let reply = invoke("operating_point", json!({}))?;
        reply
            .as_str()
            .and_then(|text| text.lines().find(|row| row.starts_with("V(2)")))
            .and_then(|line| line.split_whitespace().last())
            .and_then(|n| n.parse().ok())
            .ok_or_else(|| format!("No divider voltage in {reply}"))
    };
    assert!((voltage()? - 10.0 * 1000.0 / (1000.0 + 1000.0)).abs() < 1e-6);
    let test = send(&authored, json!({"type":"testVersion"}))?;
    assert_ne!(test["documentId"], original.document_id);
    assert_eq!(test["modified"], true);
    assert!(test.get("examManager").is_none());
    assert!((voltage()? - 10.0 * 1000.0 / (3000.0 + 1000.0)).abs() < 1e-6);
    assert!(send(&authored, json!({"type":"revertAll"})).is_err());
    let returned = invoke("activate_document", json!({"id":original.document_id}))?;
    assert_eq!(returned["examManager"], authored["examManager"]);
    let reverted = send(&returned, json!({"type":"revert","id":id}))?;
    assert_eq!(reverted["examManager"]["faults"], json!([]));
    let deleted = send(&reverted, json!({"type":"deleteVersion"}))?;
    assert_eq!(deleted["examManager"]["version"], 0);
    assert!(send(&deleted, json!({"type":"deleteVersion"})).is_err());
    assert!(send(&deleted, json!({"type":"mapHardware"})).is_err());
    assert!(send(&deleted, json!({"type":"mapHardware","mask":129})).is_err());
    let hidden = send(&deleted, json!({"type":"toggle"}))?;
    assert!(hidden.get("examManager").is_none());
    assert!(send(&deleted, json!({"type":"newVersion"})).is_err());
    Ok(())
}
