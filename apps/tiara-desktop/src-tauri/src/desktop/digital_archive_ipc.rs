use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    Manager, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

fn check_half_adder(plot: &Value) -> Result<(), String> {
    // The XOR and carry paths settle at different times after the same pulse.
    let expected = [
        ("Input_A", vec![0.0, 200e-6, 600e-6]),
        ("Input_B", vec![0.0, 400e-6]),
        (
            "Sum",
            vec![0.0, 200e-6 + 42e-9, 400e-6 + 61e-9, 600e-6 + 68e-9],
        ),
        ("Carry", vec![0.0, 400e-6 + 27e-9, 600e-6 + 19e-9]),
    ];
    let lanes = plot["digital"].as_array().ok_or("Missing timing lanes")?;
    assert_eq!(lanes.len(), expected.len());
    for (lane, (name, times)) in lanes.iter().zip(expected) {
        assert_eq!(lane["sourceName"], name);
        let events = lane["events"].as_array().ok_or("Missing transitions")?;
        assert_eq!(events.len(), times.len(), "{name}");
        for (index, (event, time)) in events.iter().zip(times).enumerate() {
            let actual = event["time"].as_f64().ok_or("Missing edge time")?;
            assert!((actual - time).abs() < 1e-15, "{name} at {time}");
            assert_eq!(event["value"], if index % 2 == 0 { "0" } else { "1" });
        }
    }
    Ok(())
}

fn edit_plot(
    invoke: impl Fn(&str, Value) -> Result<Value, String>,
    id: &str,
    plot: &Value,
) -> Result<(), String> {
    let mut previous = plot["xFormatting"].clone();
    previous["lower"] = plot["xRange"][0].clone();
    previous["upper"] = plot["xRange"][1].clone();
    previous["title"] = plot["xLabel"].clone();
    previous["scale"] = json!("linear");
    previous["manualScale"] = json!(true);
    let mut next = previous.clone();
    next["lower"] = json!(100e-6);
    next["upper"] = json!(500e-6);
    invoke(
        "stage_result_archive_axis",
        json!({
            "pageId": id, "plot": 0, "axis": "x", "previous": previous, "presentation": next
        }),
    )?;

    let sum = &plot["digital"][2];
    let mut previous = sum["yFormatting"].clone();
    previous["lower"] = json!(0);
    previous["upper"] = json!(1);
    previous["title"] = sum["caption"].clone();
    previous["scale"] = json!("linear");
    previous["manualScale"] = json!(true);
    let mut next = previous.clone();
    next["title"] = json!("Sum output");
    next["axisFont"]["italic"] = json!(true);
    invoke(
        "stage_result_archive_axis",
        json!({
            "pageId": id, "plot": 0, "axis": { "lane": sum["yAxis"] },
            "previous": previous, "presentation": next
        }),
    )?;
    let mut previous = sum["pen"].clone();
    previous["title"] = sum["name"].clone();
    previous["visible"] = json!(true);
    previous["rangeOffset"] = Value::Null;
    previous["selectedChannels"] = json!([]);
    let mut next = previous.clone();
    next["lineWidth"] = json!(5);
    next["visible"] = json!(false);
    invoke(
        "stage_result_archive_pens",
        json!({
            "pageId": id, "plot": 0, "curves": [2], "previous": previous, "presentation": next
        }),
    )?;
    Ok(())
}

#[test]
fn digital_archive_ipc_preserves_all_edges_after_zoom_and_hide()
-> Result<(), Box<dyn std::error::Error>> {
    let app = test::mock_builder()
        .manage(Mutex::new(crate::Workspace::digital_archive_fixture()?))
        .manage(Mutex::new(crate::ComponentLibrary::at(None)))
        .invoke_handler(tauri::generate_handler![
            super::run_digital_timing,
            super::stage_result_archive_axis,
            super::stage_result_archive_pens,
            super::save_result_archive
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
        .deserialize()
        .map_err(|why| why.to_string())
    };
    let status = invoke(
        "run_digital_timing",
        json!({"endTime": "1m", "ideal": false}),
    )?;
    let id = status["result"]["id"]
        .as_str()
        .ok_or("Missing timing page")?;
    let original = &status["result"]["archive"]["plots"][0];
    check_half_adder(original)?;
    assert_eq!(original["digital"][2]["name"], "Sum");
    assert_eq!(original["xRange"], json!([0.0, 0.001]));

    // Supply the first Save As destination without opening a native file picker.
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("half-adder.tdr");
    {
        let state = app.state::<Mutex<crate::Workspace>>();
        let mut workspace = state.lock().map_err(|why| why.to_string())?;
        let prepared = workspace.active_mut().prepare_result_archive_save(id)?;
        workspace.finish_result_archive_save(&prepared, &path)?;
        let next = workspace.active_mut().prepare_result_archive_save(id)?;
        drop(workspace);
        assert_eq!(next.path(), Some(path.as_path()));
    }
    edit_plot(invoke, id, original)?;
    let saved = invoke(
        "save_result_archive",
        json!({"pageId": id, "saveAs": false}),
    )?;

    // Reopen in a fresh workspace via the same read and publish path as Open.
    let mut workspace = crate::Workspace::default();
    let editor = workspace.active_mut();
    let (owner, pages) = editor.prepare_result_archive().read(path)?;
    let reopened = serde_json::to_value(editor.finish_result_archive(&owner, pages)?)?;
    for status in [&saved, &reopened] {
        let plot = &status["result"]["archive"]["plots"][0];
        check_half_adder(plot)?;
        assert_eq!(plot["digital"][2]["name"], "Sum output");
        assert_eq!(plot["digital"][2]["captionFont"]["italic"], true);
        for index in [0, 1, 3] {
            assert_eq!(plot["digital"][index], original["digital"][index]);
        }
        assert_eq!(plot["xRange"], json!([100e-6, 500e-6]));
        assert_eq!(plot["savedHidden"], json!([2]));
        assert_eq!(plot["digital"][2]["pen"]["lineWidth"], 5);
    }
    Ok(())
}
