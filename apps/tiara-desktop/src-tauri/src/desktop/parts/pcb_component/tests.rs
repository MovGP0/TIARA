use super::super::{Store, native, placement, tests::fpl};
use super::output::Paths;
use serde_json::{Value, json};
use std::{fs, path::PathBuf, sync::Mutex};
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};
use tiara_circuit::{device_catalogue::Symbol, macro_symbol};

type Test = Result<(), Box<dyn std::error::Error>>;

#[derive(Default)]
pub(super) struct Picker(Mutex<Vec<Option<PathBuf>>>);
impl Picker {
    pub(super) fn choose(&self) -> Option<PathBuf> {
        self.0.lock().ok()?.pop().flatten()
    }
}

#[test]
fn command_registers_an_independent_shape_and_preserves_every_terminal() -> Test {
    use tauri::Manager;
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    let symbols = root.join("Shapes.DDB");
    let footprints = root.join("Sockets.FpL");
    fs::write(&symbols, native::tests::device()?)?;
    fpl::example(&footprints)?;
    let store = Store::new(root.join("store"));
    let shape = store.import(&symbols, None)?;
    let first = store.import(&footprints, None)?;
    fs::remove_file(symbols)?;
    let mut workspace = crate::Workspace::default();
    workspace.new_document(false);
    let initial = serde_json::to_value(workspace.active_mut().snapshot())?;
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .manage(Picker::default())
        .manage(store.clone())
        .invoke_handler(tauri::generate_handler![super::save_pcb_component])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse(crate::desktop::TEST_WEBVIEW_ORIGIN)?;
    let invoke = |request: &Value, paths: Vec<Option<PathBuf>>| -> Result<Value, String> {
        *app.state::<Picker>().0.lock().map_err(|e| e.to_string())? =
            paths.into_iter().rev().collect();
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: "save_pcb_component".into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(json!({"request":request,"path":"ignored.tsm"})),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize::<Value>()
        .map_err(|why| why.to_string())
    };
    let file = root.join("Board jack.tsm");
    let registry = file.with_extension("tcr");
    let mut args = json!({"shape":shape,"group":"Board connectors","name":"Board jack","appendRegistry":false,"footprint":first});
    assert!(invoke(&args, vec![])?.is_null());
    assert!(
        invoke(&args, vec![Some(file.clone())]).is_err_and(|e| e.contains("Multiple footprints"))
    );
    assert!(!file.exists() && !registry.exists());
    args["footprint"] = json!(first + 2);
    let saved = invoke(&args, vec![Some(file.clone())])?;
    assert_eq!(saved["name"], "Board connectors");
    let slot = serde_json::from_value(saved["id"].clone())?;
    check(&store, slot)?;
    let text = check_files(&file, &registry)?;
    let second = root.join("J2.tsm");
    args["revision"] = json!(slot);
    args["appendRegistry"] = json!(true);
    args["name"] = json!("Board jack 2");
    assert!(invoke(&args, vec![Some(second.clone()), None])?.is_null());
    assert!(!second.exists());
    assert_eq!(fs::read_to_string(&registry)?, text);
    invoke(&args, vec![Some(second), Some(registry.clone())])?;
    let db = store.symbols()?;
    check(
        &store,
        db.lookup("Board connectors", "Board jack")?
            .ok_or("Lost first component")?,
    )?;
    check(
        &store,
        db.lookup("Board connectors", "Board jack 2")?
            .ok_or("Lost second component")?,
    )?;
    assert_eq!(
        fs::read_to_string(&registry)?
            .matches(",57,TMacroHandler,")
            .count(),
        2
    );
    assert!(
        invoke(&args, vec![Some(root.join("stale.tsm")), Some(registry)])
            .is_err_and(|e| e.contains("Library changed"))
    );
    assert!(!root.join("stale.tsm").exists());
    let state = app.state::<Mutex<crate::Workspace>>();
    assert_eq!(
        serde_json::to_value(
            state
                .lock()
                .map_err(|e| e.to_string())?
                .active_mut()
                .snapshot()
        )?,
        initial
    );
    Ok(())
}

fn check_files(
    file: &std::path::Path,
    registry: &std::path::Path,
) -> Result<String, Box<dyn std::error::Error>> {
    let drawing = macro_symbol::read(file).ok_or("Missing saved native DDB")?;
    assert_eq!(
        drawing
            .pins
            .iter()
            .map(|pin| pin.name.as_str())
            .collect::<Vec<_>>(),
        ["A", "B"]
    );
    let text = fs::read_to_string(registry)?;
    assert!(text.contains(&format!("Board jack,57,TMacroHandler,{},0", file.display())));
    Ok(text)
}

fn check(store: &Store, slot: usize) -> Test {
    let entry = placement(&store.item(slot)?, 1, 1)?;
    let Symbol::Library {
        fields,
        numbers,
        pin_names,
        on_board,
        exclude_from_sim,
        ..
    } = entry.symbol
    else {
        return Err("Missing library drawing".into());
    };
    assert!(on_board && exclude_from_sim);
    assert_eq!(numbers, ["1", "2"]);
    assert_eq!(pin_names, ["A", "B"]);
    assert!(fields.contains(&("Footprint".into(), "Sockets.FpL:Pair".into())));
    Ok(())
}

#[test]
fn registration_failure_and_publication_failure_leave_both_files_untouched() -> Test {
    let folder = tempfile::tempdir()?;
    let file = folder.path().join("test.tsm");
    let registry = file.with_extension("tcr");
    let original = b"; Original\r\n[!Headers]\r\n;Keep this\r\n";
    for append in [false, true] {
        if append {
            fs::write(&registry, original)?;
        }
        let paths = Paths::new(file.clone(), registry.clone(), append)?;
        assert_eq!(
            paths.publish("Headers", "Pair", b"data", || Err("storage failure".into())),
            Err("storage failure".into())
        );
        assert!(!file.exists());
        if append {
            assert_eq!(fs::read(&registry)?, original);
        } else {
            assert!(!registry.exists());
        }
    }
    let paths = Paths::new(file.clone(), registry.clone(), true)?;
    fs::write(&registry, b"; changed")?;
    assert!(paths.publish("Headers", "Pair", b"data", || Ok(1)).is_err());
    assert_eq!(fs::read(&registry)?, b"; changed");
    assert!(!file.exists());
    fs::write(&file, b"another macro")?;
    assert!(paths.publish("Headers", "Pair", b"data", || Ok(1)).is_err());
    assert_eq!(fs::read(&file)?, b"another macro");
    Ok(())
}
