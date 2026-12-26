use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};
use tiara_circuit::schematic_document::{NoteKind, Point};

#[test]
fn batch_ipc_dispatches_four_jobs_keeps_later_pages_and_accepts_empty_sets()
-> Result<(), Box<dyn std::error::Error>> {
    let mut workspace = crate::Workspace::default();
    workspace.new_document(true);
    workspace.active_mut().edit(crate::Edit::AnalysisMarker {
        kind: NoteKind::Output,
        at: Point::new(44, 12),
        reference: Point::new(12, 12),
    })?;
    let directory = tempfile::tempdir()?;
    let editor = crate::EditorPreferences::read(&directory.path().join("editor.json"));
    let results =
        tiara_core::user_settings::UserSettings::read(&directory.path().join("results.json"));
    let app = test::mock_builder()
        .manage(Mutex::new(editor))
        .manage(Mutex::new(crate::ResultPreferences::new(results)))
        .manage(Mutex::new(workspace))
        .invoke_handler(tauri::generate_handler![
            super::open_batch_simulation,
            super::accept_batch_simulation,
            super::run_batch_simulation
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |cmd: &str, body| -> Result<Value, String> {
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
    let run = |enabled: bool, missing_switch: bool| -> Result<Value, String> {
        let dialog = invoke("open_batch_simulation", json!({}))?;
        let mut settings = dialog["settings"].clone();
        settings["included"] = json!({
            "transient": enabled, "acTransfer": enabled, "dcTransfer": enabled, "noise": enabled
        });
        settings["transient"]["useSwitchModel"] = json!(missing_switch);
        settings["dcTransfer"]["main"]["points"] = json!("3");
        settings["noise"]["diagrams"] = json!(["output"]);
        let session = &dialog["session"];
        let accepted = invoke(
            "accept_batch_simulation",
            json!({ "session": session, "settings": settings }),
        )?;
        assert_eq!(accepted, json!([]));
        let report = invoke("run_batch_simulation", json!({ "session": session }))?;
        assert!(invoke("run_batch_simulation", json!({ "session": session })).is_err());
        Ok(report)
    };
    let full = run(true, false)?;
    assert_eq!(full["issues"], json!([]));
    let titles = [
        "Transient Analysis",
        "AC Transfer Characteristic",
        "DC Transfer Characteristic",
        "Output Noise",
    ];
    assert_eq!(page_titles(&full)?, titles);
    assert_eq!(full["status"]["repeatNoise"], true);
    let empty = run(false, false)?;
    assert_eq!(empty["issues"], json!([]));
    assert_eq!(empty["status"]["pages"], full["status"]["pages"]);
    assert_eq!(empty["status"]["result"], full["status"]["result"]);
    let partial = run(true, true)?;
    let issues = partial["issues"].as_array().ok_or("missing batch issues")?;
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0]["analysis"], "transient");
    assert!(
        issues[0]["message"]
            .as_str()
            .is_some_and(|s| s.contains("switch"))
    );
    assert_eq!(page_titles(&partial)?, [&titles[..], &titles[1..]].concat());
    assert_eq!(partial["status"]["repeatNoise"], true);
    Ok(())
}

fn page_titles(report: &Value) -> Result<Vec<&str>, &'static str> {
    report["status"]["pages"]
        .as_array()
        .ok_or("missing batch pages")?
        .iter()
        .map(|page| page["title"].as_str().ok_or("missing page title"))
        .collect()
}
