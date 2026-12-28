use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

#[test]
fn passive_faults_cancel_reject_mixed_edits_and_survive_legacy_commands()
-> Result<(), Box<dyn std::error::Error>> {
    let mut workspace = crate::Workspace::default();
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/divider.tsc");
    let opened = workspace.open(&path)?;
    let id = opened
        .parts
        .iter()
        .find(|p| p.label == "R1")
        .ok_or("missing R1")?
        .id
        .number();
    workspace
        .active_mut()
        .edit(crate::Edit::Select { id: Some(id) })?;
    let temp = tempfile::tempdir()?;
    let settings = temp.path().join("editor.json");
    let prefs = crate::EditorPreferences::read(&settings);
    let app = test::mock_builder()
        .manage(super::autosave::Store::for_test(temp.path(), &prefs)?)
        .manage(Mutex::new(prefs))
        .manage(Mutex::new(workspace))
        .invoke_handler(tauri::generate_handler![
            super::schematic_editor_options,
            super::set_schematic_editor_options,
            super::open_materials,
            super::component_properties,
            super::apply_component_properties,
            super::cancel_component_properties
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
    let get = || invoke("component_properties", json!({"id":id}));

    let mut options = invoke("schematic_editor_options", json!({}))?;
    assert_eq!(options["bomHeadings"], json!(["", "", "", ""]));
    options["bomHeadings"] = json!(["Maker", "  ", "Lot", "Bin"]);
    invoke("set_schematic_editor_options", json!({"options":options}))?;
    let props = get()?;
    check_material_headings(&props, &invoke("open_materials", json!({}))?, &settings)?;
    assert_eq!(props["fault"], "normal");
    assert_eq!(props["bom_parameters"], json!(["", "", "", ""]));
    let apply = |body| invoke("apply_component_properties", body);
    let mut edit = json!({"session":props["session"],"label":"R1","value":"5","fault":"open"});
    invoke(
        "cancel_component_properties",
        json!({"session":props["session"]}),
    )?;
    assert!(apply(edit.clone()).is_err());
    let reopened = get()?;
    assert_eq!(reopened["fault"], "normal");
    edit["session"] = reopened["session"].clone();
    for (field, invalid) in [
        ("fault", json!("unknown")),
        ("moduleName", json!("R1206 (X)")),
        ("bomParameters", json!(["bad"])),
        ("bomParameters", json!(["A", "B", "C", "bad\tfield"])),
        ("switchHigh", json!(false)),
        ("speakerIo", json!("mono")),
        ("value", json!("bad")),
    ] {
        let mut bad = edit.clone();
        bad[field] = invalid;
        assert!(apply(bad).is_err());
    }
    let parameters = json!(["firm", "", "tolerance", "0.5 W"]);
    edit["bomParameters"] = parameters.clone();
    edit["moduleName"] = json!("R1206");
    apply(edit)?;
    let changed = get()?;
    assert_eq!(changed["fault"], "open");
    apply(json!({"session":changed["session"],"label":"R1","value":"3"}))?;
    let retained = get()?;
    assert_eq!(retained["fault"], "open");
    assert_eq!(retained["bom_parameters"], parameters);
    assert_eq!(retained["module_name"], "R1206");
    Ok(())
}

fn check_material_headings(
    props: &Value,
    report: &Value,
    file: &std::path::Path,
) -> Result<(), serde_json::Error> {
    let resolved = json!(["Maker", "Parameter 2", "Lot", "Bin"]);
    assert_eq!(props["bom_headings"], resolved);
    assert_eq!(report["bomHeadings"], resolved);
    assert_eq!(report["grid"]["headers"][8], "Bin");
    let reopened = crate::EditorPreferences::read(file);
    assert_eq!(serde_json::to_value(reopened.bom_headings())?, resolved);
    Ok(())
}
