use super::*;
use crate::{ComponentLibrary, EditorPreferences, ResultPreferences, Workspace};
use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::Manager;
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

pub(super) struct Picker(pub(super) Mutex<Vec<Option<PathBuf>>>);

#[test]
fn ipc_proteus_divider() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("divider.PDSPRJ");
    let original = divider::divider()?;
    std::fs::write(&path, &original)?;
    let mut workspace = Workspace::default();
    let initial = workspace.new_document(true);
    let owner = workspace.active_mut().interactive_owner();
    let bad = dir.path().join("broken.pdsprj");
    std::fs::write(&bad, b"PK")?;
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .manage(Store::default())
        .manage(Mutex::new(ComponentLibrary::from_environment()))
        .manage(Mutex::new(ResultPreferences::new(
            tiara_core::user_settings::UserSettings::default(),
        )))
        .manage(Mutex::new(EditorPreferences::read(Path::new(""))))
        .manage(Picker(Mutex::new(vec![
            Some(path.clone()),
            Some(bad),
            None,
        ])))
        .invoke_handler(tauri::generate_handler![
            super::open_proteus,
            super::convert_proteus,
            crate::desktop::analysis_run,
            super::close_proteus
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

    let args = json!({"owner":owner});
    assert!(invoke("open_proteus", &json!({"owner":"wrong"})).is_err());
    assert!(invoke("open_proteus", &args)?.is_null());
    assert!(invoke("open_proteus", &args).is_err());
    let report = invoke("open_proteus", &args)?;
    assert_eq!(report["version"], 814);
    assert_eq!(report["issues"], json!([]));
    assert_eq!(report["nets"], json!(["", "", "GND"]));
    let battery = &report["devices"][0];
    assert_eq!(battery["model"], "VS");
    assert_eq!(battery["pins"][0], json!({"name":"-","number":"2","net":2}));
    assert_eq!(battery["pins"][1], json!({"name":"+","number":"1","net":0}));
    assert_eq!(report["devices"][2]["model"], "R");
    assert_eq!(report["devices"][2]["device"], "R_2K");
    assert_eq!(report["devices"][3]["pins"][0]["net"], 2);
    let token = json!({"session":report["session"]});
    let state = app.state::<Mutex<Workspace>>();
    assert_eq!(
        state.lock().map_err(|_| "lock")?.snapshot().document_id,
        initial.document_id
    );
    assert!(invoke("convert_proteus", &json!({"session":"stale"})).is_err());
    {
        let imported = invoke("convert_proteus", &token)?;
        assert_eq!(imported["modified"], true);
        assert_eq!(imported["canUndo"], false);
        assert_eq!(
            imported["documents"].as_array().ok_or("tabs")?.len(),
            initial.documents.len() + 1
        );
        assert!(invoke("convert_proteus", &token).is_err());
        let target = dir.path().join("divider.tsc");
        state
            .lock()
            .map_err(|_| "lock")?
            .active_mut()
            .save(&target)?;
        check_divider(&target, &state, || {
            invoke(
                "analysis_run",
                &json!({"request":{"type":"operatingPoint"}}),
            )
        })?;
    }
    invoke("close_proteus", &token)?;
    assert!(invoke("convert_proteus", &token).is_err());
    assert_eq!(std::fs::read(path)?, original);
    Ok(())
}

fn check_divider(
    path: &Path,
    state: &Mutex<Workspace>,
    solve: impl Fn() -> Result<Value, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    use tiara_circuit::{netlist, schematic_file, spice_netlist, symbol_library::SymbolLibrary};
    let document = schematic_file::read_with_symbols(path, &mut SymbolLibrary::default())?;
    let nets = netlist::nets(&document);
    assert_eq!(nets.len(), 3);
    let node = |reference: &str, pin: &str| {
        let part = document.parts().iter().find(|p| p.label == reference)?;
        let (_, point) = part
            .pin_places()
            .into_iter()
            .find(|(name, _)| *name == pin)?;
        spice_netlist::node_at(&document, point)
    };
    let output = node("R1", "2").ok_or("Missing divider midpoint")?;
    assert_eq!(node("R2", "1"), Some(output.clone()));
    assert_eq!(node("BAT1", "+"), node("R1", "1"));
    assert_eq!(node("BAT1", "-"), node("R2", "2"));
    let run = |load: f64| -> Result<(), String> {
        let result = solve()?;
        let table = &result["table"];
        let voltage = format!("V({output})");
        let index = table["columns"]
            .as_array()
            .and_then(|c| c.iter().position(|v| v == &voltage))
            .ok_or_else(|| format!("Missing {voltage} in {table}"))?;
        let actual = table["rows"][0][index]
            .as_f64()
            .ok_or("No output voltage")?;
        let expected = 9.0 * load / (1000.0 + load);
        assert!((actual - expected).abs() < 1e-9, "{table}");
        Ok(())
    };
    run(2000.)?;
    let reopened = state.lock().map_err(|_| "lock")?.active_mut().open(path)?;
    run(2000.)?;
    let load = reopened
        .parts
        .iter()
        .find(|p| p.label == "R2")
        .ok_or("Missing load")?;
    {
        let mut guard = state.lock().map_err(|_| "lock")?;
        let editor = guard.active_mut();
        editor.edit(crate::Edit::Value {
            id: load.id.number(),
            value: "1k".into(),
        })?;
        editor.save(path)?;
        editor.open(path)?;
        drop(guard);
    }
    run(1000.)?;
    Ok(())
}

#[test]
fn unresolved_projects_are_inspectable_but_never_native() -> Result<(), Box<dyn std::error::Error>>
{
    use tiara_format_pdsprj::{Package, Project};
    let project = Proteus.import(&divider::divider()?)?;
    let mut source = project.schematic()?;
    source.components[0].pins[0].name = None;
    assert!(inspect(&source)?.devices[0].model.is_err());
    let mut symbols = tiara_circuit::symbol_library::SymbolLibrary::default();
    assert!(tiara_circuit::proteus::to_native(&source, &mut symbols).is_err());
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("script.pdsprj");
    let files=vec![
        tiara_format_pdsprj::File{path:"PROJECT.XML".into(),contents:br#"<PROJECT><TIMESTAMP RELEASE="806" FILEVER="814"/><SCRIPTS><STRING>../other</STRING></SCRIPTS></PROJECT>"#.to_vec()},
        tiara_format_pdsprj::File{path:"ROOT.DSN".into(),contents:project.package().member("ROOT.DSN").ok_or("DSN")?.contents.clone()},
        tiara_format_pdsprj::File{path:"ROOT.CDB".into(),contents:project.package().member("ROOT.CDB").ok_or("CDB")?.contents.clone()},
    ];
    let changed = Project::from_package(Package::pack(&files, b"")?)?;
    std::fs::write(&path, changed.package().encode())?;
    let (report, session) = read(&path, "owner".into())?;
    assert!(!session.ready);
    assert!(report.issues.iter().any(|e| e.contains("scripts")));
    Ok(())
}

#[test]
fn external_project_review() -> Result<(), Box<dyn std::error::Error>> {
    let Some(dir) = std::env::var_os("TIARA_PROTEUS_EXAMPLES") else {
        return Ok(());
    };
    let mut count = 0;
    for file in std::fs::read_dir(dir)? {
        let path = file?.path();
        if path
            .extension()
            .is_none_or(|e| !e.eq_ignore_ascii_case("pdsprj"))
        {
            continue;
        }
        let (report, session) = read(&path, "owner".into())?;
        let source = &session.source;
        assert_eq!(
            report.devices.len(),
            source.components.len() + source.generators.len() + source.terminals.len()
        );
        assert_eq!(
            report.version,
            Proteus
                .import(&std::fs::read(&path)?)?
                .manifest()?
                .file_version
        );
        for device in &report.devices {
            assert!(
                device
                    .pins
                    .iter()
                    .all(|pin| pin.net.is_none_or(|index| index < report.nets.len()))
            );
        }
        if !source.generators.is_empty() {
            assert!(!session.ready);
        }
        eprintln!(
            "{}: {} devices, {} nets, {} unresolved",
            report.name,
            report.devices.len(),
            report.nets.len(),
            report.devices.iter().filter(|d| d.issue.is_some()).count()
        );
        count += 1;
    }
    assert!(count > 0);
    Ok(())
}

#[test]
fn external_logic_gate_project() -> Result<(), Box<dyn std::error::Error>> {
    let Some(path) = std::env::var_os("TIARA_PROTEUS_LOGIC") else {
        return Ok(());
    };
    let (report, session) = read(Path::new(&path), "owner".into())?;
    assert!(!session.ready);
    assert_eq!(report.gates.len(), 3);
    assert_eq!(report.nets.len(), 9);
    for (gate, (reference, nets, table)) in report.gates.iter().zip([
        ("U1", [0, 1, 2], [false, false, false, true]),
        ("U2", [8, 5, 3], [false, true, true, true]),
        ("U3", [6, 7, 4], [false, true, true, false]),
    ]) {
        assert_eq!(report.devices[gate.device].reference, reference);
        assert_eq!(gate.inputs, [false, true]);
        assert_eq!(gate.nets, nets);
        assert_eq!(gate.table, table);
        assert_eq!(gate.probe, table[1]);
    }
    Ok(())
}
