use super::{Loaded, download::Target};
use crate::Workspace;
use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    Manager, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

type Checked = Result<(), Box<dyn std::error::Error>>;

pub(super) struct Server(Mutex<Vec<Option<Loaded>>>);

impl Server {
    pub(super) fn request(&self) -> Result<Option<Loaded>, String> {
        self.0
            .lock()
            .map_err(|e| e.to_string())?
            .pop()
            .ok_or_else(|| "Unexpected download".into())
    }
}

#[test]
fn download_spice_public_fixture_over_https() -> Checked {
    // Keep normal test runs offline. The explicit network check uses TIARA's
    // published test data and never sends credentials or project data.
    if std::env::var("TIARA_TEST_MODEL_DOWNLOAD").as_deref() != Ok("1") {
        return Ok(());
    }
    let url = "https://raw.githubusercontent.com/MovGP0/TIARA/68a1259a34efd69f74840579b9d8d45647be9e61/tests/fixtures/Spice/stages.lib";
    let (name, bytes) = Target::parse(url)?.fetch()?;
    assert_eq!(name, "stages.lib");
    let loaded = Loaded::downloaded(name, &bytes)?;
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    let draft = editor.start_wizard(editor.wizard_context(&editor.interactive_owner())?, loaded)?;
    let data = serde_json::to_value(draft)?;
    assert_eq!(data["choices"][1]["name"], "Differential");
    assert_eq!(data["choices"][1]["defaults"], "gain=4");
    assert_eq!(
        data["choices"][1]["terminals"],
        json!(["P", "N", "OUT", "REF"])
    );
    assert_eq!(data["mustEmbed"], true);
    Ok(())
}

#[test]
fn download_spice_ipc_requires_owner_confirmation_and_current_member() -> Checked {
    use tiara_zip::{File, Package};
    let bytes = b".subckt Stage A B params: r=1k\nR1 A B {r}\n.ends Stage";
    let zip = Package::pack(
        &[
            File {
                path: "one/stage.lib".into(),
                contents: bytes.to_vec(),
            },
            File {
                path: "two/stage.lib".into(),
                contents: b".subckt Stage A B\nR1 A B 100\n.ends Stage".to_vec(),
            },
        ],
        b"",
    )?;
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let owner = workspace.active_mut().interactive_owner();
    let server = Server(Mutex::new(vec![
        Some(Loaded::downloaded("models.zip".into(), zip.encode())?),
        Some(Loaded::downloaded("stage.lib".into(), bytes)?),
        None,
    ]));
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .manage(server)
        .invoke_handler(tauri::generate_handler![
            super::download_macro_source,
            super::select_macro_member,
            super::preview_macro,
            super::discard_macro_wizard
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let invoke = |cmd: &str, body: Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url::Url::parse("http://tauri.localhost").map_err(|e| e.to_string())?,
                body: InvokeBody::Json(body),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize()
        .map_err(|why| why.to_string())
    };
    let cmd = "download_macro_source";
    let url = "https://models.example.org/stage.lib?token=sensitive";
    let request = json!({"owner":owner,"url":url});
    assert!(invoke(cmd, json!({"owner":"wrong","url":url})).is_err());
    assert!(invoke(cmd, json!({"owner":owner,"url":"file:///private.lib"})).is_err());
    assert!(invoke(cmd, request.clone())?.is_null());
    let file = invoke(cmd, request.clone())?;
    assert_eq!(file["mustEmbed"], true);
    assert!(!file.to_string().contains("sensitive"));
    let bundle = invoke(cmd, request)?;
    assert_eq!(bundle["members"], json!(["one/stage.lib", "two/stage.lib"]));
    assert!(bundle["member"].is_null());
    let token = &bundle["token"];
    let choose = |i| invoke("select_macro_member", json!({"token":token,"index":i}));
    let preview = |member, embed| {
        invoke(
            "preview_macro",
            json!({"spec":{
                "token":token,"member":member,"name":"Stage","choice":0,"device":null,"embed":embed,
                "pins":[{"name":"Y","terminal":1},{"name":"X","terminal":0}]
            }}),
        )
    };
    assert!(preview(0, true).is_err());
    assert_eq!(choose(0)?["choices"][0]["defaults"], "r=1k");
    assert!(preview(0, false).is_err());
    assert_eq!(preview(0, true)?["part"]["pins"][0]["name"], "Y");
    assert_eq!(choose(1)?["member"], 1);
    assert!(preview(0, true).is_err());
    let state = app.state::<Mutex<Workspace>>();
    invoke("discard_macro_wizard", json!({"token":token}))?;
    assert!(choose(1).is_err());
    assert!(preview(1, true).is_err());
    assert!(super::with_editor(&state, |editor| Ok(editor
        .snapshot()
        .parts
        .is_empty()))?);
    Ok(())
}
