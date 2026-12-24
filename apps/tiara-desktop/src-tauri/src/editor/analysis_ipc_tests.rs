use super::{Pin, Point};
use crate::{ComponentLibrary, EditorPreferences, ResultPreferences, Workspace};
use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};
use tiara_simulation::analysis_request::{StartingPoint, TransientSettings};

fn sample(run: &Value, name: &str) -> Result<f64, String> {
    let table = &run["table"];
    let column = table["columns"]
        .as_array()
        .and_then(|values| values.iter().position(|v| v == name))
        .ok_or_else(|| format!("Missing {name} in {}", table["columns"]))?;
    table["rows"]
        .as_array()
        .and_then(|rows| rows.last())
        .and_then(|row| row[column].as_f64())
        .ok_or_else(|| format!("Missing numeric sample for {name}"))
}

#[test]
fn ipc_draft_source_preview_uses_the_active_properties_session() -> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    let editor = workspace.active_mut();
    let id = editor.sheet.part_called("V1").ok_or("Missing V1")?.number();
    editor.edit(crate::Edit::Select { id: Some(id) })?;
    let session = editor.component_properties(id)?.session;
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .invoke_handler(tauri::generate_handler![
            crate::desktop::preview_draft_source
        ])
        .build(test::mock_context(test::noop_assets()))
        .map_err(|why| why.to_string())?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
        .build()
        .map_err(|why| why.to_string())?;
    let preview = |token: &str, value: &str| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: "preview_draft_source".into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url::Url::parse("http://tauri.localhost").map_err(|why| why.to_string())?,
                body: InvokeBody::Json(json!({"session": token, "value": value, "duration": "1m"})),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize()
        .map_err(|why| why.to_string())
    };
    let card = "DC 1 PULSE(-2 4 200u 0 0 2m)";
    let result = preview(&session, card)?;
    assert_eq!(result["unit"], "V");
    let points = result["points"]
        .as_array()
        .ok_or("Missing preview points")?;
    assert_eq!(points.first(), Some(&json!([0.0, -2.0])));
    assert_eq!(points.last(), Some(&json!([0.001, 4.0])));
    assert!(preview("stale", card).is_err());
    assert!(preview(&session, "EXP(0 1 1 0 1 0)").is_err());
    Ok(())
}

#[test]
fn ipc_linear_analysis_uses_the_built_in_rc_network_and_repeats() -> Result<(), String> {
    // The sample divider has two 1k resistors and a 10 V source.
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    workspace.active_mut().sheet.place_pinned_with_value(
        "C",
        Point::new(44, 20),
        vec![
            Pin::new("1", Point::default()),
            Pin::new("2", Point::new(0, 6)),
        ],
        "1u",
    );
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .manage(Mutex::new(ComponentLibrary::default()))
        .manage(Mutex::new(ResultPreferences::new(
            tiara_core::user_settings::UserSettings::default(),
        )))
        .manage(Mutex::new(EditorPreferences::read(std::path::Path::new(
            "",
        ))))
        .invoke_handler(tauri::generate_handler![
            crate::desktop::analysis_run,
            crate::desktop::validate_result_print
        ])
        .build(test::mock_context(test::noop_assets()))
        .map_err(|why| why.to_string())?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
        .build()
        .map_err(|why| why.to_string())?;
    let command = |cmd: &str, body: Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url::Url::parse("http://tauri.localhost").map_err(|why| why.to_string())?,
                body: InvokeBody::Json(body),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize()
        .map_err(|why| why.to_string())
    };
    let invoke = |request: Value| -> Result<Value, String> {
        let run = command("analysis_run", json!({"request": request}))?;
        assert_eq!(run["engine"], "Built-in solver");
        Ok(run)
    };
    let dc = invoke(json!({"type":"operatingPoint"}))?;
    assert!((sample(&dc, "V(2)")? - 5.0).abs() < 1e-12);
    assert!((sample(&dc, "I(V1)")? + 10.0 / 2000.0).abs() < 1e-12);

    // Static diagrams omit sampleRevision in the webview request.
    let print = |page: &Value| {
        command(
            "validate_result_print",
            json!({"id": page["id"], "name": page["title"]}),
        )
    };
    print(&dc)?;
    assert!(
        command(
            "validate_result_print",
            json!({"id": dc["id"], "name": dc["title"], "sampleRevision": "stale"})
        )
        .is_err()
    );

    let ac = invoke(json!({"type":"acNodal", "frequency":"1k"}))?;
    assert!(print(&dc).is_err());
    print(&ac)?;
    let tau = 500.0 * 1e-6;
    let wt = std::f64::consts::TAU * 1000.0 * tau;
    assert!((sample(&ac, "V(2)")? - 5.0 / wt.hypot(1.0)).abs() < 1e-10);
    assert!((sample(&ac, "P(2)")? + wt.atan().to_degrees()).abs() < 1e-10);

    let settings = TransientSettings {
        end_display: "500u".into(),
        starting_point: StartingPoint::ZeroInitialValues,
        ..TransientSettings::default()
    };
    let transient = invoke(json!({"type":"transient", "settings":settings}))?;
    assert!((sample(&transient, "time")? - tau).abs() < 1e-14);
    // Thousand backward Euler intervals over one time constant.
    let expected = 5.0 * (1.0 - (1.0_f64 + 1.0 / 1000.0).powi(-1000));
    assert!((sample(&transient, "V(2)")? - expected).abs() < 1e-10);
    let repeat = invoke(json!({"type":"repeat"}))?;
    assert_eq!(repeat["table"], transient["table"]);

    // Five hidden backward Euler steps per output interval, without
    // changing table length or the previous settings on failed validation.
    let mut limited = settings;
    limited.max_step = Some("100n".into());
    let fine = invoke(json!({"type":"transient", "settings":limited}))?;
    assert_eq!(
        fine["table"]["rows"].as_array().ok_or("no rows")?.len(),
        1001
    );
    let expected = 5.0 * (1.0 - (1.0_f64 + 1.0 / 5000.0).powi(-5000));
    assert!((sample(&fine, "V(2)")? - expected).abs() < 1e-10);
    limited.max_step = Some("-1p".into());
    assert!(invoke(json!({"type":"transient", "settings":limited})).is_err());
    let repeated = invoke(json!({"type":"repeat"}))?;
    assert_eq!(repeated["table"], fine["table"]);
    Ok(())
}
