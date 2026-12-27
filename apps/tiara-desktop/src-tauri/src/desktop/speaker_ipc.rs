use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};
use tiara_circuit::schematic_document::Point;

#[test]
fn speaker_properties_reject_mixed_and_stale_edits_without_losing_the_session()
-> Result<(), Box<dyn std::error::Error>> {
    let mut workspace = crate::Workspace::default();
    workspace.new_native_document(None)?;
    let editor = workspace.active_mut();
    let placed = editor.edit(crate::Edit::Place {
        kind: "Speaker".into(),
        at: Point::new(10, 10),
    })?;
    let id = placed.parts[0].id.number();
    editor.edit(crate::Edit::Select { id: Some(id) })?;
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .invoke_handler(tauri::generate_handler![
            super::component_properties,
            super::apply_component_properties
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
    let props = get()?;
    assert_eq!(props["speaker_io"], "none");
    assert_eq!(props["part"]["value"], "8");
    assert_eq!(props["value_editor"]["kind"], "plain");
    let edit = json!({"session":props["session"],"label":"Stage","value":"32","speakerIo":"left"});
    let apply = |body| invoke("apply_component_properties", body);
    for (field, invalid) in [
        ("speakerIo", json!("surround")),
        ("switchHigh", json!(false)),
        ("value", json!("0")),
    ] {
        let mut bad = edit.clone();
        bad[field] = invalid;
        assert!(apply(bad).is_err());
    }
    apply(edit.clone())?;
    assert!(apply(edit).is_err());
    let after = get()?;
    assert_eq!(after["speaker_io"], "left");
    assert_eq!(after["part"]["value"], "32");
    assert_eq!(after["part"]["label"], "Stage");
    // A client sending only the generic component fields retains routing.
    apply(json!({"session":after["session"],"label":"Stage","value":"16"}))?;
    assert_eq!(get()?["speaker_io"], "left");
    Ok(())
}
