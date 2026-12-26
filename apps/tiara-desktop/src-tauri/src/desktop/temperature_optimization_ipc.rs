use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

#[test]
fn temperature_optimizer_ipc_checks_owned_bounds_and_retains_circuit()
-> Result<(), Box<dyn std::error::Error>> {
    let mut workspace = crate::Workspace::default();
    let snapshot = workspace.new_document(true);
    let id = |label: &str| {
        snapshot
            .parts
            .iter()
            .find(|p| p.label == label)
            .map(|p| p.id.number())
            .ok_or("missing resistor")
    };
    let editor = workspace.active_mut();
    editor.set_control_object(Some(id("R1")?))?;
    editor.set_optimization_target(Some(id("R2")?))?;
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .invoke_handler(tauri::generate_handler![
            super::open_temperature_optimization,
            super::cancel_temperature_optimization,
            super::temperature_optimization
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |cmd: &str, args: Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(args),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize::<Value>()
        .map_err(|why| why.to_string())
    };
    let dialog = invoke("open_temperature_optimization", json!({}))?;
    assert_eq!(dialog["control"], "R1");
    assert_eq!(dialog["target"], "R2");
    let mut args = json!({"session":dialog["session"],"draft":{"celsius":"127","ppm":"1000","volts":"2.5","from":"1k","to":"1100"}});
    assert!(
        invoke("temperature_optimization", args.clone())
            .unwrap_err()
            .contains("outside")
    );
    args["draft"]["to"] = json!("4k");
    let report = invoke("temperature_optimization", args.clone())?;
    let nominal = report["value"].as_f64().ok_or("resistance")?;
    assert!((nominal - 3000.0 / 1.1).abs() < 1e-4);
    let second = invoke("open_temperature_optimization", json!({}))?;
    args["session"] = second["session"].clone();
    invoke(
        "cancel_temperature_optimization",
        json!({"session":second["session"]}),
    )?;
    assert!(
        invoke("temperature_optimization", args)
            .unwrap_err()
            .contains("session")
    );
    Ok(())
}
