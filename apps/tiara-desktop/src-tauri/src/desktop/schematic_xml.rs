//! Native file selection is the only source of input and output paths.
use super::{EditorState, library_files, with_workspace};
use crate::Snapshot;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tiara_circuit::schematic_document::{XmlTextChange, XmlTranslation};
use tiara_circuit::{schematic_document::Document, schematic_xml::Draft};
use tiara_core::macro_file::{Macro, Tsm};
use tiara_format_ports::{Export, Import, ImportMapper};
use tiara_format_schematic_xml::{FORMAT, MAX_BYTES, Xml};

async fn choose<R: tauri::Runtime>(
    window: &tauri::Window<R>,
    filename: Option<&str>,
) -> Option<PathBuf> {
    #[cfg(all(test, feature = "ipc-tests"))]
    {
        use tauri::Manager;
        if let Some(picker) = window.try_state::<tests::Picker>() {
            return picker.choose(filename);
        }
    }
    let dialog = rfd::AsyncFileDialog::new()
        .set_parent(window)
        .add_filter(FORMAT.name, FORMAT.extensions);
    let file = if let Some(name) = filename {
        dialog
            .set_title("Export schematic XML")
            .set_file_name(name)
            .save_file()
            .await
    } else {
        dialog.set_title("Import schematic XML").pick_file().await
    };
    file.map(|file| file.path().to_owned())
}

enum Candidate {
    Draft(Box<Document>),
    Translation(Box<XmlTranslation>),
}

#[derive(Serialize)]
pub struct Preview {
    token: String,
    filename: String,
    changes: Vec<XmlTextChange>,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum Imported {
    Draft(Box<Snapshot>),
    Translation { translation: Preview },
}

fn read_candidate(path: &Path, source: &Document) -> Result<Candidate, String> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("xml"))
    {
        return Err("Choose a schematic .xml file.".into());
    }
    let bytes = library_files::read(path, MAX_BYTES)?;
    let file = Xml.import(&bytes).map_err(|why| why.to_string())?;
    if file.is_translation() {
        return XmlTranslation::prepare(source, &file)
            .map(|edit| Candidate::Translation(Box::new(edit)));
    }
    let document = Draft.to_model(&file).map_err(|why| why.to_string())?;
    // Check that the isolated candidate can be saved as an editable draft.
    let candidate = Macro {
        circuit: document,
        ..Macro::default()
    };
    Tsm.export(&candidate, &mut std::io::sink())
        .map_err(|why| why.to_string())?;
    Ok(Candidate::Draft(Box::new(candidate.circuit)))
}

#[tauri::command]
pub async fn import_schematic_xml<R: tauri::Runtime>(
    window: tauri::Window<R>,
    state: EditorState<'_>,
    owner: String,
) -> Result<Option<Imported>, String> {
    let source = with_workspace(&state, |workspace| workspace.xml_source(&owner))?;
    let Some(path) = choose(&window, None).await else {
        return Ok(None);
    };
    let stem = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let filename = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let candidate = tauri::async_runtime::spawn_blocking(move || {
        read_candidate(&path, &source).map_err(|why| format!("{}: {why}", path.display()))
    })
    .await
    .map_err(|why| format!("XML import failed: {why}"))??;
    with_workspace(&state, |workspace| match candidate {
        Candidate::Draft(document) => workspace
            .adopt_import(&owner, stem, *document)
            .map(|snapshot| Imported::Draft(Box::new(snapshot))),
        Candidate::Translation(edit) => {
            let changes = edit.changes().cloned().collect();
            let token = workspace.stage_translation(owner, *edit)?;
            Ok(Imported::Translation {
                translation: Preview {
                    token,
                    filename,
                    changes,
                },
            })
        }
    })
    .map(Some)
}

#[tauri::command]
pub fn finish_xml_translation(
    state: EditorState<'_>,
    token: String,
    apply: bool,
) -> Result<Option<Snapshot>, String> {
    with_workspace(&state, |workspace| {
        workspace.finish_translation(&token, apply)
    })
}

#[tauri::command]
pub async fn export_schematic_xml<R: tauri::Runtime>(
    window: tauri::Window<R>,
    state: EditorState<'_>,
    source: String,
) -> Result<Option<String>, String> {
    let export = with_workspace(&state, |workspace| workspace.prepare_xml(&source))?;
    let (export, bytes) =
        tauri::async_runtime::spawn_blocking(move || export.encode().map(|bytes| (export, bytes)))
            .await
            .map_err(|why| format!("XML export failed: {why}"))??;
    let Some(path) = choose(&window, Some(&export.filename)).await else {
        return Ok(None);
    };
    with_workspace(&state, |workspace| export.write(workspace, &path, &bytes))?;
    Ok(Some(path.display().to_string()))
}

#[cfg(all(test, feature = "ipc-tests"))]
mod tests {
    use super::*;
    use serde_json::{Value, json};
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

    pub(super) struct Picker {
        path: PathBuf,
        calls: AtomicUsize,
    }

    impl Picker {
        pub(super) fn choose(&self, filename: Option<&str>) -> Option<PathBuf> {
            let call = self.calls.fetch_add(1, Ordering::Relaxed);
            if call < 2 {
                assert!(filename.is_some_and(|name| {
                    Path::new(name)
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("xml"))
                }));
            } else {
                assert!(filename.is_none());
            }
            (!matches!(call, 0 | 2)).then(|| self.path.clone())
        }
    }

    fn exercise_translation(
        state: &Mutex<crate::Workspace>,
        invoke: &impl Fn(&str, &Value) -> Result<Value, String>,
        path: &Path,
    ) -> Result<(), Box<dyn std::error::Error>> {
        use tiara_circuit::schematic_document::{Point, Sheet};
        use tiara_circuit::schematic_file::{TscCompression, write_with_compression};
        use tiara_text::equation_text::TextFormat;

        let native = path.with_extension("tsc");
        let mut sheet = Sheet::default();
        sheet.write_native_text("Input".into(), Point::new(1, 2), TextFormat::Plain)?;
        write_with_compression(&native, &mut sheet, TscCompression::Raw)?;
        let raw = std::fs::read(&native)?;
        let start = raw
            .windows(5)
            .position(|w| w == b"Text_")
            .ok_or("missing generated text ID")?;
        let key = std::str::from_utf8(raw[start..].split(|&b| b == 0).next().ok_or("ID")?)?;
        let initial = serde_json::to_value(state.lock().map_err(|_| "lock")?.open(&native)?)?;
        let owner = json!({"owner":initial["interactiveOwner"]});
        let load = || invoke("import_schematic_xml", &owner);
        let finish = |token: &Value, apply: bool| {
            invoke(
                "finish_xml_translation",
                &json!({"token":token, "apply":apply}),
            )
        };
        let xml = |id: &str| {
            format!(r#"<schematic><circuit><text id="{id}">Eingang</text></circuit></schematic>"#)
        };
        std::fs::write(path, xml("Text_Wrong"))?;
        assert!(load().is_err_and(|e| e.contains("Text_Wrong")));
        std::fs::write(path, xml(key))?;
        let preview = load()?;
        let review = &preview["translation"];
        assert_eq!(
            review["changes"],
            json!([{"id":key,"before":"Input","after":"Eingang"}])
        );
        assert_eq!(
            review["filename"],
            json!(path.file_name().ok_or("filename")?.to_string_lossy())
        );
        assert!(finish(&review["token"], false)?.is_null());
        assert!(finish(&review["token"], true).is_err());
        assert_eq!(
            serde_json::to_value(state.lock().map_err(|_| "lock")?.snapshot())?,
            initial
        );
        let previous_tab = load()?;
        state.lock().map_err(|_| "lock")?.new_document(false);
        assert!(finish(&previous_tab["translation"]["token"], true).is_err());
        state
            .lock()
            .map_err(|_| "lock")?
            .activate(initial["documentId"].as_str().ok_or("document")?)?;
        let ready = load()?;
        assert!(finish(&review["token"], true).is_err());
        let updated = finish(&ready["translation"]["token"], true)?;
        assert_eq!(updated["documentId"], initial["documentId"]);
        assert_eq!(updated["modified"], true);
        assert!(updated["notes"].to_string().contains("Eingang"));
        assert_eq!(std::fs::read(&native)?, raw);
        std::fs::remove_file(native)?;
        Ok(())
    }

    #[test]
    fn schematic_xml_ipc_owns_the_path_and_adopts_only_complete_drafts()
    -> Result<(), Box<dyn std::error::Error>> {
        let path = std::env::temp_dir().join(format!("tiara-check-{}.XML", std::process::id()));
        let mut workspace = crate::Workspace::default();
        let initial = serde_json::to_value(workspace.new_document(true))?;
        let source = json!({"source":initial["pictureSource"]});
        let owner = json!({"owner":initial["interactiveOwner"]});
        let app = test::mock_builder()
            .manage(Mutex::new(workspace))
            .manage(Picker {
                path: path.clone(),
                calls: AtomicUsize::new(0),
            })
            .invoke_handler(tauri::generate_handler![
                super::import_schematic_xml,
                super::export_schematic_xml,
                super::finish_xml_translation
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
        let save = || invoke("export_schematic_xml", &source);
        let load = || invoke("import_schematic_xml", &owner);
        std::fs::write(&path, b"old")?;
        assert!(save()?.is_null());
        assert_eq!(std::fs::read(&path)?, b"old");
        assert_eq!(save()?, json!(path));
        let bytes = std::fs::read(&path)?;
        assert!(load()?.is_null());
        std::fs::write(
            &path,
            br#"<schematic><circuit><wire points="0,0,8,0"/><unknown/></circuit></schematic>"#,
        )?;
        assert!(load().is_err_and(|e| e.contains("unknown") && e.contains("tiara-check-")));
        let state = window.state::<Mutex<crate::Workspace>>();
        assert_eq!(
            serde_json::to_value(state.lock().map_err(|_| "lock")?.snapshot())?,
            initial
        );
        std::fs::write(&path, &bytes)?;
        let result = load()?;
        assert_ne!(result["documentId"], initial["documentId"]);
        assert_eq!(result["modified"], true);
        assert_eq!(
            result["name"],
            json!(path.file_stem().ok_or("stem")?.to_string_lossy())
        );
        assert_eq!(result["parts"], initial["parts"]);
        assert_eq!(result["wires"], initial["wires"]);
        assert!(load().is_err_and(|why| why.contains("changed")));
        assert!(save().is_err_and(|why| why.contains("changed")));
        assert_eq!(window.state::<Picker>().calls.load(Ordering::Relaxed), 5);
        assert_eq!(std::fs::read(&path)?, bytes);
        exercise_translation(&state, &invoke, &path)?;
        std::fs::remove_file(path)?;
        Ok(())
    }
}
