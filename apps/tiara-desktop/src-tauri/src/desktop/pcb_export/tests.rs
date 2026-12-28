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
use tiara_core::macro_file;

pub(super) struct Picker {
    folder: PathBuf,
    calls: AtomicUsize,
}

impl Picker {
    pub(super) fn choose(&self, extension: &str) -> Option<PathBuf> {
        let i = self.calls.fetch_add(1, Ordering::Relaxed);
        assert_eq!(extension, ["cmp", "net", "cmp", "net", "zip"][i]);
        (i != 1).then(|| self.folder.join(format!("board.{extension}")))
    }
}

pub(in crate::desktop) fn pcb_project_fixture() -> tiara_circuit::schematic_document::Sheet {
    use tiara_circuit::{
        device_catalogue::{Identity, Kind, Symbol},
        schematic_document::{Pin, Point, Sheet, WireKind},
    };
    let mut sheet = Sheet::default();
    for x in [0, 10] {
        let numbers = vec!["1".to_owned(), "2".to_owned()];
        let part = Identity {
            catalogue: "Example.kicad_sym".into(),
            name: "Resistor".into(),
            category: String::new(),
            maker: String::new(),
            kind: Kind::Model,
            model_pins: numbers.clone(),
            symbol: Symbol::Library {
                unit: 1,
                drawing: None,
                subcircuit: None,
                fields: [("Reference", "R"), ("Value", "1k"), ("Footprint", "R_0805")]
                    .map(|(k, v)| (k.to_owned(), v.to_owned()))
                    .to_vec(),
                numbers,
                pin_names: vec!["A".into(), "B".into()],
                exclude_from_sim: true,
                include_in_bom: true,
                on_board: true,
            },
        };
        sheet.place_catalogue(
            part,
            Point::new(x, 0),
            vec![
                Pin::new("1", Point::new(0, 0)),
                Pin::new("2", Point::new(5, 0)),
            ],
        );
    }
    sheet.draw_wire(Point::new(5, 0), Point::new(10, 0), WireKind::Wire);
    sheet
}

#[test]
fn export_pcb_ipc_binds_to_active_sheet_and_collects_both_redac_paths_before_writing()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("board.tsm");
    let cmp = file.with_extension("cmp");
    let net = file.with_extension("net");
    let zip = file.with_extension("zip");
    macro_file::write(
        &file,
        &macro_file::Macro {
            circuit: pcb_project_fixture().project_document(),
            ..Default::default()
        },
    )?;
    let mut workspace = crate::Workspace::default();
    workspace.configure_pcb_library("REDAC");
    let sheet = serde_json::to_value(workspace.open(&file)?)?;
    let owner = sheet["interactiveOwner"].as_str().ok_or("Missing owner")?;
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .manage(Picker {
            calls: AtomicUsize::new(0),
            folder: dir.path().into(),
        })
        .invoke_handler(tauri::generate_handler![super::export_pcb])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |token: &str| -> Result<Option<Vec<String>>, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: "export_pcb".into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(serde_json::json!({"owner":token})),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize()
        .map_err(|why| why.to_string())
    };
    assert!(invoke("stale").is_err_and(|e| e.contains("changed")));
    assert_eq!(invoke(owner)?, None);
    assert!(!cmp.exists() && !net.exists());
    assert_eq!(
        invoke(owner)?,
        Some(vec![cmp.display().to_string(), net.display().to_string()])
    );
    assert!(std::fs::read_to_string(&cmp)?.contains("R_0805"));
    assert!(std::fs::read_to_string(&net)?.contains("N00001"));
    let state = window.state::<Mutex<crate::Workspace>>();
    {
        let mut ws = state.lock().map_err(|_| "lock failed")?;
        assert_eq!(serde_json::to_value(ws.snapshot())?, sheet);
        ws.configure_pcb_library("ALTIUM");
    }
    assert_eq!(invoke(owner)?, Some(vec![zip.display().to_string()]));
    assert!(std::fs::read(&zip)?.starts_with(b"PK"));
    state.lock().map_err(|_| "lock failed")?.new_document(false);
    assert!(invoke(owner).is_err());
    assert_eq!(window.state::<Picker>().calls.load(Ordering::Relaxed), 5);
    Ok(())
}
