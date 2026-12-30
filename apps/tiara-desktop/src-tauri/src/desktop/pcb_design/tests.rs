use super::*;
use serde_json::{Value, json};
use std::{collections::VecDeque, fs};
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};
use tiara_core::macro_file;
use tiara_format_ports::Export;

mod annotation;
mod autosave;
mod legends;
mod migration;
mod routing;
mod templates;

type Test<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[derive(Default)]
pub(super) struct Paths(Mutex<VecDeque<Option<PathBuf>>>);

impl Paths {
    pub(super) fn choose(&self, picker: &Picker) -> Option<PathBuf> {
        let path = self.0.lock().ok()?.pop_front()?.as_ref()?.clone();
        let extension = path.extension()?.to_str()?;
        match picker {
            Picker::Template => assert!(matches!(extension, "tpc" | settings::TEMPLATE)),
            Picker::Open(_, ext) | Picker::Save(_, ext, _) => assert_eq!(extension, *ext),
        }
        Some(path)
    }
}

fn template() -> Test<Vec<u8>> {
    use tiara_format_tpc::{self as t, Field, Layout as Tpc, Value as V};
    let n = |tag, v| Field {
        tag,
        value: V::Number(v),
    };
    let points = [[0., 0.], [2000., 0.], [2000., 1000.], [0., 1000.]];
    let outline = vec![
        n(t::LEFT, 0.),
        n(t::TOP, 0.),
        n(t::RIGHT, 2000.),
        n(t::BOTTOM, 1000.),
        Field {
            tag: t::VERTICES,
            value: V::Rows(points.map(|[x, y]| vec![n(t::X, x), n(t::Y, y)]).into()),
        },
    ];
    let model = Tpc {
        document_name: b"BOARD".to_vec(),
        fields: vec![
            Field {
                tag: 15_013,
                value: V::Text(Vec::new()),
            },
            Field {
                tag: t::OUTLINES,
                value: V::Rows(vec![outline]),
            },
            n(20_043, 1.),
        ],
    };
    let mut bytes = Vec::new();
    t::Tpc.export(&model, &mut bytes)?;
    Ok(bytes)
}

const MODULE: &str = r#"(footprint "R_0805" (version 20240108) (generator "tiara")
(layer "F.Cu")
(pad "2" smd rect (at 1 0) (size 1 1.4) (layers "F.Cu" "F.Paste" "F.Mask"))
(pad "1" smd rect (at -1 0) (size 1 1.4) (layers "F.Cu" "F.Paste" "F.Mask")))"#;

fn request(view: &Value, mut body: Value) -> Value {
    body["session"] = view["session"].clone();
    body["revision"] = view["revision"].clone();
    body
}

fn start() -> Value {
    json!({"kind":"start","project":null,"unit":"inch","width":2.0,"height":1.0,
        "template":true,"autoPlace":true,"autoRoute":true})
}

fn ipc(
    window: &tauri::WebviewWindow<test::MockRuntime>,
) -> Test<impl Fn(Value) -> Result<Value, String> + '_> {
    let url = url::Url::parse("http://tauri.localhost")?;
    Ok(move |action: Value| {
        test::get_ipc_response(
            window,
            InvokeRequest {
                cmd: "pcb_design".into(),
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
    })
}

#[test]
fn pcb_design_ipc_owns_the_layout_and_saves_verified_connections() -> Test {
    let dir = tempfile::tempdir()?;
    let schematic = dir.path().join("board.tsm");
    let file = schematic.with_extension(project::EXTENSION);
    let output = schematic.with_extension("kicad_pcb");
    let setup = schematic.with_extension("json");
    let board = schematic.with_extension("tpc");
    let copy = dir.path().join("rescued.tiara-pcb");
    let package = dir.path().join("R_0805.kicad_mod");
    let ink = r#"
        (fp_rect (start -1.6 -0.8) (end 1.6 0.8) (stroke (width 0.1) (type solid)) (fill none) (layer "F.Fab"))
        (fp_line (start -1 -1.1) (end 1 -1.1) (width 0.15) (layer "F.SilkS"))
        (fp_circle (center 0 0) (end 2 0) (width 0.2) (layer "F.CrtYd"))"#;
    let body = MODULE
        .strip_suffix(')')
        .ok_or("missing footprint terminator")?;
    fs::write(&package, format!("{body}{ink})"))?;
    fs::write(&board, template()?)?;
    fs::copy(&board, dir.path().join("backup-autosave.tpc"))?;
    let fixture = crate::desktop::pcb_export::tests::pcb_project_fixture();
    macro_file::write(
        &schematic,
        &macro_file::Macro {
            circuit: fixture.project_document(),
            ..Default::default()
        },
    )?;
    let mut workspace = Workspace::default();
    let original = serde_json::to_value(workspace.open(&schematic)?)?;
    let open = json!({"kind":"open","owner":original["interactiveOwner"]});
    let choices = VecDeque::from([
        None,
        Some(board.clone()),
        Some(package),
        None,
        Some(file.clone()),
        Some(output.clone()),
        Some(file.clone()),
        Some(file.clone()),
        Some(copy.clone()),
    ]);
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .manage(Store::new(setup.clone()))
        .manage(parts::Store::new(dir.path().join("parts")))
        .manage(ExitPending::default())
        .manage(Paths(Mutex::new(choices)))
        .invoke_handler(tauri::generate_handler![super::pcb_design])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let invoke = ipc(&window)?;
    assert!(invoke(json!({"kind":"open","owner":"stale"})).is_err());
    let initial = invoke(open.clone())?;
    assert_eq!(
        initial["projects"],
        json!([{"name":"board.tpc","matching":true,"format":"tpc"}])
    );
    assert_eq!(
        invoke(request(&initial, json!({"kind":"browse"})))?,
        initial
    );
    assert!(invoke(request(&initial, json!({"kind":"close"})))?.is_null());
    assert!(!setup.exists() && !file.exists());
    let wizard = invoke(open.clone())?;
    let saved = exercise_wizard(&invoke, &wizard, &setup, &file, &output)?;
    let graphics = &saved["layout"]["parts"][0]["graphics"];
    assert_eq!(graphics.as_array().ok_or("missing artwork")?.len(), 2);
    assert_eq!(graphics[0]["layer"], "F.Fab");
    assert_eq!(graphics[1]["layer"], "F.SilkS");
    assert_eq!(graphics[0]["drawing"]["points"][0], json!([-1.6, -0.8]));
    let export = fs::read_to_string(&output)?;
    assert!(export.contains("(fp_rect ") && export.contains("(fp_line "));
    assert!(!export.contains("(fp_circle "));
    assert!(fs::read_to_string(&file)?.starts_with(r#"{"format":"TIARA-PCB-3""#));
    let state = window.state::<Mutex<Workspace>>();
    assert_eq!(
        serde_json::to_value(state.lock().map_err(|_| "lock failed")?.snapshot())?,
        original
    );
    let bytes = fs::read(&file)?;
    exercise_reopen(&invoke, &open, &saved, &file)?;
    fs::write(&file, &bytes)?;
    let last = invoke(open)?;
    state.lock().map_err(|_| "lock failed")?.new_document(false);
    assert!(invoke(request(&last, start())).is_err_and(|e| e.contains("changed")));
    let owner = original["documentId"].as_str().ok_or("missing tab")?;
    state.lock().map_err(|_| "lock failed")?.activate(owner)?;
    let linked = invoke(request(&last, reopen_project(&last)?))?;
    state.lock().map_err(|_| "lock failed")?.new_document(false);
    assert!(invoke(request(&linked, json!({"kind":"save"}))).is_err_and(|e| e.contains("changed")));
    let rescue = request(&linked, json!({"kind":"saveAs"}));
    assert!(invoke(rescue.clone()).is_err_and(|e| e.contains("new file")));
    let rescued = invoke(rescue)?;
    assert_eq!(fs::read(&file)?, bytes);
    assert_eq!(fs::read(&copy)?, bytes);
    assert!(invoke(request(&rescued, json!({"kind":"close"})))?.is_null());
    assert_eq!(fs::read(board)?, template()?);
    Ok(())
}

fn exercise_wizard(
    invoke: &impl Fn(Value) -> Result<Value, String>,
    wizard: &Value,
    setup: &Path,
    file: &Path,
    output: &Path,
) -> Test<Value> {
    let mut invalid = start();
    invalid["width"] = json!(-1);
    assert!(invoke(request(wizard, invalid)).is_err());
    let mut native = start();
    native["project"] = json!(0);
    assert!(invoke(request(wizard, native)).is_err_and(|e| e.contains("TPC")));
    let chosen = invoke(request(wizard, json!({"kind":"browse"})))?;
    assert!(
        (chosen["template"]["width"]
            .as_f64()
            .ok_or("missing width")?
            - 50.8)
            .abs()
            < 1e-8
    );
    assert!(invoke(request(&chosen, start())).is_err_and(|e| e.contains("kicad_mod")));
    assert!(!setup.exists());
    let ready = invoke(request(
        &chosen,
        json!({"kind":"footprint","name":"R_0805"}),
    ))?;
    assert!(invoke(request(&chosen, start())).is_err_and(|e| e.contains("changed")));
    let placed = invoke(request(&ready, start()))?;
    assert_eq!(placed["dirty"], true);
    assert_eq!(placed["issues"], json!([]));
    let tracks = &placed["layout"]["tracks"];
    assert_eq!(tracks[0]["net"], "N00001");
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(setup)?)?["width_mils"],
        2000.0
    );
    let empty = invoke(request(
        &placed,
        json!({"kind":"edit","edit":{"kind":"clearTracks"}}),
    ))?;
    assert_ne!(empty["issues"], json!([]));
    assert_eq!(empty["diagnostics"][0]["kind"], "unrouted");
    assert_eq!(empty["diagnostics"][0]["net"], "N00001");
    assert_eq!(empty["diagnostics"][0]["message"], empty["issues"][0]);
    let restored = invoke(request(&empty, json!({"kind":"undo"})))?;
    assert_eq!(restored["diagnostics"], json!([]));
    assert_eq!(&restored["layout"]["tracks"], tracks);
    assert_eq!(
        invoke(request(&restored, json!({"kind":"save"})))?,
        restored
    );
    assert!(!file.exists());
    let saved = invoke(request(&restored, json!({"kind":"save"})))?;
    assert_eq!(saved["dirty"], false);
    let exported = invoke(request(&saved, json!({"kind":"export"})))?;
    assert!(fs::read_to_string(output)?.contains("N00001"));
    assert!(invoke(request(&exported, json!({"kind":"close"})))?.is_null());
    Ok(saved)
}

fn reopen_project(again: &Value) -> Test<Value> {
    let projects = again["projects"].as_array().ok_or("no projects")?;
    let index = projects
        .iter()
        .position(|p| p["format"] == "tiara")
        .ok_or("missing TIARA project")?;
    let mut action = start();
    action["project"] = json!(index);
    Ok(action)
}

fn exercise_reopen(
    invoke: &impl Fn(Value) -> Result<Value, String>,
    open: &Value,
    saved: &Value,
    file: &Path,
) -> Test {
    let again = invoke(open.clone())?;
    let action = reopen_project(&again)?;
    let restored = invoke(request(&again, action.clone()))?;
    assert_eq!(saved["layout"], restored["layout"]);
    let data = fs::read_to_string(file)?;
    fs::write(file, data.replace("N00001", "OTHER"))?;
    assert!(
        invoke(request(&restored, json!({"kind":"save"})))
            .is_err_and(|e| e.contains("changed on disk"))
    );
    assert!(invoke(request(&restored, json!({"kind":"close"})))?.is_null());
    fs::write(file, &data)?;
    let invalid_pad = invoke(open.clone())?;
    let (header, body) = data.split_once('\n').ok_or("Missing saved layout")?;
    let mut broken: Value = serde_json::from_str(body)?;
    let mut loose = broken["parts"][0]["pads"][0].clone();
    loose["number"] = json!("");
    loose["net"] = Value::Null;
    broken["parts"][0]["pads"]
        .as_array_mut()
        .ok_or("Missing pads")?
        .push(loose);
    fs::write(file, format!("{header}\n{broken}"))?;
    assert!(
        invoke(request(&invalid_pad, action.clone())).is_err_and(|e| e.contains("Unassigned pad"))
    );
    assert!(invoke(request(&invalid_pad, json!({"kind":"close"})))?.is_null());
    fs::write(file, &data)?;
    let listing = invoke(open.clone())?;
    // The association can change between discovery and the user clicking Start.
    let renamed = data.replacen(r#""schematic":"board""#, r#""schematic":"foreign""#, 1);
    assert_ne!(renamed, data);
    fs::write(file, renamed)?;
    let copy = invoke(request(&listing, action.clone()))?;
    assert_eq!(copy["dirty"], true);
    assert!(
        invoke(request(&copy, json!({"kind":"save"})))
            .is_err_and(|e| e.contains("another schematic"))
    );
    assert!(invoke(request(&copy, json!({"kind":"close"})))?.is_null());
    fs::write(file, data.replace("N00001", "OTHER"))?;
    let other = invoke(open.clone())?;
    assert!(invoke(request(&other, action)).is_err_and(|e| e.contains("mismatch")));
    assert!(invoke(request(&other, json!({"kind":"close"})))?.is_null());
    Ok(())
}
