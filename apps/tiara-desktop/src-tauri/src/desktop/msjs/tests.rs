use super::*;
use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

pub(super) struct Picker(Mutex<Vec<Option<PathBuf>>>);
impl Picker {
    pub(super) fn choose(&self) -> Option<PathBuf> {
        self.0.lock().ok()?.pop().flatten()
    }
}

const EXAMPLE: &str = r#"{
    "blueprints":{"components":{"res":{"component":{
        "name":"Resistor","connections":[{"connName":"p"},{"connName":"n"}],
        "symbolConfigurations":[{"sections":[{"id":"s","connPinMap":[
        {"connName":"n","symbolPinID":5},{"connName":"p","symbolPinID":"4"}]}]}]}}}},
    "sheettemplates":[{"template":{
        "parts":[{"guid":"g","component":"res"},{"guid":"h","component":"res"}],
        "connectors":[{"guid":"x","component":"ground"}]},
        "instances":[{"componentsections":[
        {"guid":"h","refdes":{"prefix":"R","number":"02"},"activesymbol":"s"},
        {"guid":"g","refdes":{"prefix":"R","number":1},"activesymbol":"s",
         "modeldefinitiondata":{"values":{"R":{"stringvalue":"123k"}}}}]}]}],
    "nets":[{"name":"out","objects":[{"component":"h","pin":4},{"component":"g","pin":"5"}]}],
    "opaque":1.00000000001
}"#;

#[test]
fn ipc_multisim_inspection_and_copy_keep_file_ownership() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("input.MSJS");
    let target = dir.path().join("output.msjs");
    let mut file = Session::from_json(EXAMPLE)?;
    file.trailer = vec![0, 255, 1];
    let mut bytes = vec![];
    Msjs.export(&file, &mut bytes)?;
    std::fs::write(&path, &bytes)?;
    let app = test::mock_builder()
        .manage(Store::default())
        .manage(Picker(Mutex::new(vec![
            Some(target.clone()),
            Some(target.clone()),
            Some(path.clone()),
            None,
            Some(path.clone()),
            None,
        ])))
        .invoke_handler(tauri::generate_handler![
            super::open_msjs,
            super::save_msjs_copy,
            super::close_msjs
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |cmd: &str, args: &Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(args.clone()),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize::<Value>()
        .map_err(|why| why.to_string())
    };

    assert!(invoke("open_msjs", &json!({}))?.is_null());
    let report = invoke("open_msjs", &json!({}))?;
    assert_eq!(report["name"], "input.MSJS");
    let part = &report["components"][0];
    assert_eq!(part["parameters"]["R"], "123k");
    assert_eq!(part["pins"][1], json!({"name":"n","number":"5","net":0}));
    assert!(part["pins"][0]["net"].is_null());
    assert_eq!(report["connectors"], json!([["x", "ground"]]));
    assert_eq!(report["nets"], json!(["out"]));
    let token = &report["session"];
    let save = |changes: Value| invoke("save_msjs_copy", &json!({"session":token,"edits":changes}));
    for changes in [
        json!([["g", "Bad"]]),
        json!([["h", "R1"]]),
        json!([["g", "R5"], ["g", "R6"]]),
        json!([["missing", "R1"]]),
    ] {
        assert!(save(changes).is_err());
    }
    let changes = json!([["h", "R007"]]);
    assert!(save(changes.clone())?.is_null());
    assert!(save(changes.clone()).is_err());
    assert_eq!(std::fs::read(&path)?, bytes);
    std::fs::write(&path, b"changed")?;
    assert!(save(changes.clone()).is_err());
    assert!(!target.exists());
    std::fs::write(&path, &bytes)?;
    assert_eq!(save(changes.clone())?, "output.msjs");
    let result = read(&target)?;
    assert_eq!(result.json(), EXAMPLE.replace("\"02\"", "\"007\""));
    assert_eq!(result.trailer, file.trailer);
    invoke("close_msjs", &json!({"session":token}))?;
    assert!(save(changes).is_err_and(|e| e.contains(STALE)));
    Ok(())
}

#[test]
fn malformed_or_replaced_session_cannot_redirect_a_save() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("demo.msjs");
    let target = dir.path().join("demo-copy.msjs");
    let file = Session::from_json(EXAMPLE)?;
    let mut bytes = vec![];
    Msjs.export(&file, &mut bytes)?;
    std::fs::write(&source, &bytes)?;
    let store = Store::default();
    let first = store.open(source.clone())?;
    let owned = store.current(&first.session)?;
    std::fs::write(&source, b"bad")?;
    assert!(store.open(source.clone()).is_err());
    assert!(store.current(&first.session).is_ok());
    std::fs::write(&source, &bytes)?;
    let _next = store.open(source)?;
    assert_eq!(store.save(&owned, &file, &target), Err(STALE.to_owned()));
    assert!(!target.exists());
    Ok(())
}
