use super::*;
use crate::Workspace;
use serde_json::{Value, json};
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

fn next(view: &Value, mut action: Value) -> Value {
    action["session"] = view["session"].clone();
    action["revision"] = view["revision"].clone();
    action
}

#[test]
fn command_validates_then_reloads_only_on_ok() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let catalogue = dir.path().join("Catalog");
    let file = catalogue.join("Workshop.tcr");
    let mut workspace = Workspace::default();
    let mut library = ComponentLibrary::default();
    let initial = workspace.replace_library(
        &mut library,
        ComponentLibrary::with_user_catalogue(None, &catalogue),
    );
    let owner = serde_json::to_value(initial.document)?["interactiveOwner"].clone();
    let app = test::mock_builder()
        .manage(Mutex::new(Store::default()))
        .manage(Mutex::new(library))
        .manage(Mutex::new(workspace))
        .manage(ExitPending::default())
        .invoke_handler(tauri::generate_handler![super::component_bar])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |action: Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: "component_bar".into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(json!({"action":action})),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize()
        .map_err(|why| why.to_string())
    };
    let opened = invoke(json!({"kind":"open"}))?;
    assert!(opened["view"]["active"].is_null());
    let created = invoke(next(
        &opened["view"],
        json!({"kind":"create","name":"Workshop"}),
    ))?;
    let item = json!({"kind":"group","name":"Workshop","visible":true,"icon":""});
    let group = invoke(next(
        &created["view"],
        json!({"kind":"edit","change":{"op":"addGroup","item":item}}),
    ))?;
    let view = &group["view"];
    let mut add = json!({"kind":"edit","change":{"op":"add","parent":view["rows"][0]["id"],"item":view["templates"][0]["item"]}});
    add["change"]["item"]["code"] = json!(0);
    assert!(matches!(invoke(next(view,add.clone())),Err(why) if why.contains("nonzero")));
    add["change"]["item"]["code"] = json!(9);
    let added = invoke(next(view, add))?;
    assert!(!file.exists());
    assert!(invoke(next(view, json!({"kind":"save"}))).is_err());
    let saved = invoke(next(&added["view"], json!({"kind":"save"})))?;
    let bytes = std::fs::read_to_string(&file)?;
    assert!(bytes.contains("id_component_resistor,9,TResistor,AnaComps.dll,2,basic/resistor"));
    let reload = &saved["reload"];
    assert_eq!(reload["document"]["interactiveOwner"], owner);
    assert_ne!(reload["library"]["revision"], initial.library.revision);
    let group = reload["library"]["groups"]
        .as_array()
        .ok_or("missing groups")?
        .iter()
        .find(|g| g["registration"] == "Workshop.tcr")
        .ok_or("missing accepted file")?;
    assert_eq!(group["entries"][0]["kind"], "R");
    assert_eq!(group["entries"][0]["semanticId"], "id_component_resistor");
    let again = invoke(json!({"kind":"open"}))?;
    let removed = invoke(next(
        &again["view"],
        json!({"kind":"edit","change":{"op":"remove","id":again["view"]["rows"][0]["id"]}}),
    ))?;
    assert!(
        removed["view"]["rows"]
            .as_array()
            .is_some_and(Vec::is_empty)
    );
    assert_eq!(
        invoke(next(&removed["view"], json!({"kind":"close"})))?["type"],
        "closed"
    );
    assert_eq!(std::fs::read_to_string(file)?, bytes);
    assert!(invoke(next(&removed["view"], json!({"kind":"save"}))).is_err());
    window
        .state::<ExitPending>()
        .0
        .store(true, Ordering::Release);
    assert!(matches!(invoke(json!({"kind":"open"})),Err(why) if why.contains("close question")));
    Ok(())
}
