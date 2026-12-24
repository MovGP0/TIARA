use super::{EditorState, with_workspace};
use std::path::PathBuf;

async fn destination<R: tauri::Runtime>(
    window: &tauri::Window<R>,
    filename: &str,
) -> Option<PathBuf> {
    use tiara_format_altium_schematic::FORMAT;
    #[cfg(all(test, feature = "ipc-tests"))]
    {
        use tauri::Manager;
        if let Some(picker) = window.try_state::<tests::Picker>() {
            return picker.choose(filename);
        }
    }
    rfd::AsyncFileDialog::new()
        .set_parent(window)
        .add_filter(FORMAT.name, FORMAT.extensions)
        .set_title("Export Altium schematic (electrical sheet only)")
        .set_file_name(filename)
        .save_file()
        .await
        .map(|file| file.path().to_owned())
}

#[tauri::command]
pub async fn export_altium_schematic<R: tauri::Runtime>(
    window: tauri::Window<R>,
    state: EditorState<'_>,
    source: String,
) -> Result<Option<String>, String> {
    let export = with_workspace(&state, |workspace| workspace.prepare_altium(&source))?;
    let (export, bytes) =
        tauri::async_runtime::spawn_blocking(move || export.encode().map(|bytes| (export, bytes)))
            .await
            .map_err(|why| format!("Altium export failed: {why}"))??;
    let Some(path) = destination(&window, &export.filename).await else {
        return Ok(None);
    };
    with_workspace(&state, |workspace| export.write(workspace, &path, &bytes))?;
    Ok(Some(path.display().to_string()))
}

#[cfg(all(test, feature = "ipc-tests"))]
mod tests {
    use super::*;
    use std::sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    };
    use tauri::{
        Manager, WebviewWindowBuilder,
        ipc::{CallbackFn, InvokeBody},
        test,
        webview::InvokeRequest,
    };
    use tiara_circuit::schematic_document::Point;
    use tiara_format_altium_schematic::{Altium, SchDoc};
    use tiara_format_ports::Import;

    pub(super) struct Picker {
        calls: AtomicUsize,
        path: PathBuf,
    }

    impl Picker {
        pub(super) fn choose(&self, filename: &str) -> Option<PathBuf> {
            assert!(filename.ends_with(".SchDoc"));
            (self.calls.fetch_add(1, Ordering::Relaxed) == 0).then(|| self.path.clone())
        }
    }

    #[test]
    fn altium_ipc_exports_divider_and_cancels_without_mutating_the_sheet()
    -> Result<(), Box<dyn std::error::Error>> {
        let path =
            std::env::temp_dir().join(format!("tiara-divider-{}.SchDoc", std::process::id()));
        let mut workspace = crate::Workspace::default();
        let sheet = serde_json::to_value(workspace.new_document(true))?;
        let source = sheet["pictureSource"].as_str().ok_or("Missing source")?;
        let app = test::mock_builder()
            .manage(Mutex::new(workspace))
            .manage(Picker {
                calls: AtomicUsize::new(0),
                path: path.clone(),
            })
            .invoke_handler(tauri::generate_handler![super::export_altium_schematic])
            .build(test::mock_context(test::noop_assets()))?;
        let window =
            WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
        let url = url::Url::parse("http://tauri.localhost")?;
        let invoke = |token: &str| {
            test::get_ipc_response(
                &window,
                InvokeRequest {
                    cmd: "export_altium_schematic".into(),
                    callback: CallbackFn(0),
                    error: CallbackFn(1),
                    url: url.clone(),
                    body: InvokeBody::Json(serde_json::json!({"source":token})),
                    headers: tauri::http::HeaderMap::new(),
                    invoke_key: test::INVOKE_KEY.to_owned(),
                },
            )
        };
        assert!(invoke("stale").is_err_and(|e| e.to_string().contains("changed")));
        let saved = invoke(source)
            .map_err(|why| why.to_string())?
            .deserialize::<Option<String>>()?;
        assert_eq!(saved, Some(path.display().to_string()));
        let bytes = std::fs::read(&path)?;
        std::fs::remove_file(&path)?;
        let doc: SchDoc = Altium.import(&bytes)?;
        let count = |kind| doc.records().iter().filter(|r| r.kind == kind).count();
        assert_eq!((count(1), count(2), count(27)), (4, 7, 7));
        assert_eq!(
            invoke(source)
                .map_err(|why| why.to_string())?
                .deserialize::<Option<String>>()?,
            None
        );
        assert!(!path.exists());
        let state = window.state::<Mutex<crate::Workspace>>();
        let mut workspace = state.lock().map_err(|_| "lock failed")?;
        assert_eq!(serde_json::to_value(workspace.snapshot())?, sheet);
        workspace.new_document(false);
        for (x1, y1, x2, y2) in [(0, 0, 6, 3), (2, 1, 2, 4)] {
            workspace.edit_schematic(
                crate::Edit::Wire {
                    from: Point::new(x1, y1),
                    to: Point::new(x2, y2),
                },
                false,
            )?;
        }
        let bad = serde_json::to_value(workspace.snapshot())?;
        drop(workspace);
        assert!(
            invoke(bad["pictureSource"].as_str().ok_or("no drawing")?)
                .is_err_and(|why| why.to_string().contains("split wires"))
        );
        assert_eq!(window.state::<Picker>().calls.load(Ordering::Relaxed), 2);
        Ok(())
    }
}
