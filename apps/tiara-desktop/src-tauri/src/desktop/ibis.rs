//! Desktop IBIS import. The webview never supplies a filesystem path.
use super::{EditorState, with_editor};
use crate::editor::{
    ModelPreview,
    macro_wizard::ibis::{Details, Draft, Loaded, Selection},
};
use std::path::PathBuf;

async fn choose<R: tauri::Runtime>(window: &tauri::Window<R>) -> Option<PathBuf> {
    #[cfg(all(test, feature = "ipc-tests"))]
    {
        use tauri::Manager;
        if let Some(picker) = window.try_state::<tests::Picker>() {
            return picker.choose();
        }
    }
    rfd::AsyncFileDialog::new()
        .set_parent(window)
        .set_title("Import IBIS model")
        .add_filter("IBIS library", &["ibs"])
        .pick_file()
        .await
        .map(|file| file.path().to_owned())
}

#[tauri::command]
pub async fn begin_ibis_import<R: tauri::Runtime>(
    window: tauri::Window<R>,
    state: EditorState<'_>,
    owner: String,
) -> Result<Option<Draft>, String> {
    let context = with_editor(&state, |editor| editor.wizard_context(&owner))?;
    let Some(path) = choose(&window).await else {
        return Ok(None);
    };
    let file = tauri::async_runtime::spawn_blocking(move || {
        Loaded::read(&path).map_err(|why| format!("{} - {why}", path.display()))
    })
    .await
    .map_err(|why| why.to_string())??;
    with_editor(&state, |editor| editor.start_ibis(context, file)).map(Some)
}

#[tauri::command]
pub fn inspect_ibis_receiver(state: EditorState<'_>, spec: Selection) -> Result<Details, String> {
    with_editor(&state, |editor| editor.inspect_ibis(&spec))
}

#[tauri::command]
pub fn stage_ibis_receiver(
    state: EditorState<'_>,
    spec: Selection,
) -> Result<ModelPreview, String> {
    with_editor(&state, |editor| editor.stage_ibis(&spec))
}
#[cfg(all(test, feature = "ipc-tests"))]
mod tests {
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

    #[test]
    fn ibis_import_and_placement_share_one_native_session() -> Result<(), Box<dyn std::error::Error>>
    {
        let path = std::env::temp_dir().join(format!("tiara-ibis-{}.IBS", std::process::id()));
        let mut workspace = crate::Workspace::default();
        let initial = serde_json::to_value(workspace.new_document(false))?;
        let owner = json!({"owner":initial["interactiveOwner"]});
        let app = test::mock_builder()
            .manage(Mutex::new(workspace))
            .manage(Picker(Mutex::new(vec![
                Some(path.clone()),
                Some(path.clone()),
                Some(path.clone()),
                Some(path.clone()),
                None,
            ])))
            .invoke_handler(tauri::generate_handler![
                super::begin_ibis_import,
                super::inspect_ibis_receiver,
                super::stage_ibis_receiver,
                super::super::macro_wizard::place_new_macro
            ])
            .build(test::mock_context(test::noop_assets()))?;
        let window =
            WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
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
        let open = || invoke("begin_ibis_import", &owner);
        assert!(invoke("begin_ibis_import", &json!({"owner":"stale"})).is_err());
        assert!(open()?.is_null());
        std::fs::write(&path, "not an IBIS file")?;
        assert!(open().is_err_and(|e| e.contains("IBIS")));
        for (kind, component, pin, model, count) in [
            ("driver", "Demo", "2", "TRI", 5),
            ("terminator", "Line", "2", "TERM", 2),
        ] {
            std::fs::copy(
                std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join(format!("IBIS/{kind}.ibs")),
                &path,
            )?;
            let token = &open()?["token"];
            let selection = json!({"spec":{"token":token,"component":component,"pin":pin,"model":model,"corner":"typical"}});
            let details = invoke("inspect_ibis_receiver", &selection)?;
            assert_eq!(details["kind"], kind);
            if kind == "driver" {
                assert_eq!(details["enableActiveHigh"], false);
            } else {
                assert_eq!(details["packageOnly"], true);
                assert!(details["power"].is_null());
            }
            let preview = invoke("stage_ibis_receiver", &selection)?;
            assert_eq!(
                preview["part"]["pins"]
                    .as_array()
                    .ok_or("missing pins")?
                    .len(),
                count
            );
        }
        let example = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("IBIS/buffer.ibs");
        std::fs::copy(example, &path)?;
        let draft = open()?;
        let token = &draft["token"];
        assert_eq!(draft["components"][0]["pins"][0]["number"], "1");
        let driver = json!({"spec":{"token":token,"component":"Mux_A","pin":"3","model":"Drive","corner":"typical"}});
        for command in ["inspect_ibis_receiver", "stage_ibis_receiver"] {
            assert!(invoke(command, &driver).is_err_and(|e| e.contains("3-state")));
        }
        let args = json!({"spec":{"token":token,"component":"Mux_A","pin":"1","model":"Gate","corner":"typical"}});
        assert!(invoke("inspect_ibis_receiver", &args)?["power"].is_null());
        let preview = invoke("stage_ibis_receiver", &args)?;
        assert_eq!(
            preview["part"]["pins"]
                .as_array()
                .ok_or("missing pins")?
                .len(),
            2
        );
        std::fs::remove_file(path)?;
        let place = json!({"token":token,"at":{"x":2,"y":3}});
        let placed = invoke("place_new_macro", &place)?;
        assert_eq!(placed["parts"].as_array().ok_or("missing parts")?.len(), 1);
        assert!(invoke("place_new_macro", &place).is_err());
        Ok(())
    }
}
