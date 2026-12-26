use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    Manager, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

#[test]
fn symbolic_response_ipc_owns_the_expression_and_repeat_mode()
-> Result<(), Box<dyn std::error::Error>> {
    let mut workspace = crate::Workspace::default();
    workspace.new_document(true);
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("editor.json");
    let mut preferences = crate::EditorPreferences::read(&path);
    preferences.set_loop_gain_only(true)?;
    let app = test::mock_builder()
        .manage(Mutex::new(preferences))
        .manage(Mutex::new(workspace))
        .invoke_handler(tauri::generate_handler![
            super::symbolic_dc,
            super::semi_symbolic_dc,
            super::symbolic_transient,
            super::current_symbolic_expression,
            super::open_batch_simulation,
            super::analysis_status
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |cmd: &str| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(json!({})),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize::<Value>()
        .map_err(|why| why.to_string())
    };
    // A previous regulator's preference must not filter this divider.
    let status = invoke("analysis_status")?;
    assert_eq!(status["loopGainAvailable"], false);
    assert_eq!(status["settings"]["acTransfer"]["loopGainOnly"], false);
    let batch = invoke("open_batch_simulation")?;
    assert_eq!(batch["settings"]["acTransfer"]["loopGainOnly"], false);
    assert_eq!(
        crate::EditorPreferences::read(&path).loop_gain_only(),
        Some(true)
    );
    let modes = [
        ("symbolic_dc", "symbolicDc", "DC Result"),
        (
            "semi_symbolic_dc",
            "semiSymbolicDc",
            "Semi-symbolic DC Result",
        ),
        ("symbolic_transient", "symbolicTransient", "TR Result"),
    ];
    for (command, key, title) in modes {
        let report = invoke(command)?;
        let text = report["text"].as_str().ok_or("missing result")?;
        assert!(text.starts_with(title));
        assert_eq!(report["suppressedSources"], json!([]));
        assert_eq!(invoke("current_symbolic_expression")?, report["expression"]);
        let status = invoke("analysis_status")?;
        assert_eq!(status["repeatSymbolic"], key);
        assert_eq!(status["canRepeat"], true);
        if key == "symbolicTransient" {
            assert_eq!(report["equationType"], "timeResponse");
            assert_eq!(report["terms"][0]["coefficient"], 10.0 * 1000.0 / 2000.0);
        } else {
            assert_eq!(report["equationType"], "multivariate");
            assert!(text.contains("= 5 V"));
            assert_eq!(
                report["symbols"].as_array().ok_or("missing names")?.len(),
                if key == "symbolicDc" { 3 } else { 1 }
            );
        }
    }
    app.state::<Mutex<crate::Workspace>>()
        .lock()
        .map_err(|_| "workspace")?
        .new_document(false);
    for (command, _, _) in modes {
        assert!(invoke(command).unwrap_err().contains("no signal node"));
    }
    assert!(invoke("current_symbolic_expression")?.is_null());
    Ok(())
}
