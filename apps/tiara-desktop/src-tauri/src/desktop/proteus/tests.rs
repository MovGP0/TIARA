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
            super::model_picker::preview_proteus_model,
            super::model_picker::set_proteus_model,
            super::model_picker::proteus_operating_point,
            super::model_picker::proteus_ac_sweep,
            super::model_picker::proteus_transient,
            super::convert_proteus,
            crate::desktop::analysis_run,
            crate::desktop::component_properties,
            crate::desktop::apply_component_properties,
            crate::desktop::digital_steps,
            super::close_proteus
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |cmd: &str, args: &Value| invoke_command(&window, &url, cmd, args);

    let args = json!({"owner":owner});
    assert!(invoke("open_proteus", &json!({"owner":"wrong"})).is_err());
    assert!(invoke("open_proteus", &args)?.is_null());
    assert!(invoke("open_proteus", &args).is_err());
    let report = invoke("open_proteus", &args)?;
    check_divider_report(&report);
    check_divider_ac(&report, invoke)?;
    check_divider_transient(&report, invoke)?;
    let token = json!({"session":report["session"]});
    let state = app.state::<Mutex<Workspace>>();
    assert_eq!(
        state.lock().map_err(|_| "lock")?.snapshot().document_id,
        initial.document_id
    );
    assert!(invoke("convert_proteus", &json!({"session":"stale"})).is_err());
    assert!(
        invoke(
            "convert_proteus",
            &json!({"session":report["session"],"logicOnly":true})
        )
        .is_err()
    );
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
    super::dc_tests::verify_sources(&state, &app.state::<Picker>(), dir.path(), invoke)?;
    super::meter_tests::verify(&state, &app.state::<Picker>(), dir.path(), invoke)?;
    super::pot_tests::verify(&state, &app.state::<Picker>(), dir.path(), invoke)?;
    super::model_picker_tests::verify(&state, &app.state::<Picker>(), dir.path(), invoke)?;
    external_imports(&state, &app.state::<Picker>(), dir.path(), invoke)
}

fn external_imports(
    state: &Mutex<Workspace>,
    picker: &Picker,
    dir: &Path,
    invoke: impl Fn(&str, &Value) -> Result<Value, String> + Copy,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(path) = std::env::var_os("TIARA_PROTEUS_CLAP") {
        picker
            .0
            .lock()
            .map_err(|_| "picker")?
            .push(Some(path.into()));
        verify_clap_models(state, picker, dir, invoke)?;
    }
    if let Some(path) = std::env::var_os("TIARA_PROTEUS_ADDER") {
        picker
            .0
            .lock()
            .map_err(|_| "picker")?
            .push(Some(path.into()));
        import_adder(state, &dir.join("adder.tsc"), invoke)?;
    }
    if let Some(logic) = std::env::var_os("TIARA_PROTEUS_LOGIC") {
        picker
            .0
            .lock()
            .map_err(|_| "picker")?
            .push(Some(logic.into()));
        edit_saved_switch(state, &dir.join("gates.tsc"), invoke)?;
    }
    Ok(())
}

fn check_divider_transient(
    report: &Value,
    invoke: impl Fn(&str, &Value) -> Result<Value, String>,
) -> Result<(), String> {
    let mut args = json!({"session":report["session"],"models":[],"dcSources":[],"wipers":[],
        "timing":{"source":0,"output":1,"stop":0.003,"intervals":12,"zeroStorage":false,
        "method":"trapezoidal","waveform":{"kind":"pulse","low":3.0,"high":6.0,
        "delay":0.0001,"rise":0.0001,"width":0.0005,"fall":0.0001,"period":0.001}}});
    let run = |request: &Value| invoke("proteus_transient", request);
    let rows = run(&args)?;
    assert_eq!(rows.as_array().ok_or("time rows")?.len(), 25);
    for row in rows.as_array().ok_or("trace")? {
        let v = row[2].as_f64().ok_or("output")?;
        assert!((v - row[1].as_f64().ok_or("input")? * 2. / 3.).abs() < 1e-10);
    }
    assert_eq!(rows[0][1], 3.);
    assert_eq!(rows[2][1], 6.);
    args["timing"]["method"] = json!("backwardEuler");
    args["timing"]["zeroStorage"] = json!(true);
    args["timing"]["waveform"] = json!({"kind":"constant","value":-3.});
    let flat = run(&args)?;
    assert!(flat[0][0].as_f64().ok_or("first time")? > 0.);
    assert!((flat[0][2].as_f64().ok_or("negative output")? + 2.).abs() < 1e-10);
    for (field, value) in [
        ("method", json!("invalid")),
        ("source", json!(2)),
        ("output", json!(2)),
        ("intervals", json!(10001)),
        ("branch", json!(0)),
        ("waveform", json!({"kind":"constant","value":2,"extra":1})),
    ] {
        let mut bad = args.clone();
        bad["timing"][field] = value;
        assert!(run(&bad).is_err());
    }
    args["session"] = json!("closed");
    assert!(run(&args).is_err());
    Ok(())
}

fn check_divider_ac(
    report: &Value,
    invoke: impl Fn(&str, &Value) -> Result<Value, String>,
) -> Result<(), String> {
    let mut args = json!({"session":report["session"],"models":[],"dcSources":[],"wipers":[],
        "sweep":{"source":0,"output":1,"start":1.0,"stop":1000.0,"points":4,"logarithmic":true}});
    let rows = invoke("proteus_ac_sweep", &args)?;
    assert_eq!(rows.as_array().ok_or("AC rows")?.len(), 4);
    for (i, hz) in [1., 10., 100., 1000.].into_iter().enumerate() {
        let row = &rows[i];
        assert!((row[0].as_f64().ok_or("frequency")? - hz).abs() < 1e-10);
        assert!((row[1].as_f64().ok_or("real")? - 2. / 3.).abs() < 1e-12);
        assert!(row[2].as_f64().ok_or("imaginary")?.abs() < 1e-12);
    }
    for (key, value) in [
        ("source", 1),
        ("output", 2),
        ("points", 1002),
        ("start", 1000),
    ] {
        let mut bad = args.clone();
        bad["sweep"][key] = json!(value);
        assert!(invoke("proteus_ac_sweep", &bad).is_err());
    }
    args["session"] = json!("closed");
    assert!(invoke("proteus_ac_sweep", &args).is_err());
    Ok(())
}

fn check_divider_report(report: &Value) {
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
    assert!(!session.conversion.ready);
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
            assert!(!session.conversion.ready);
        }
        if ["TIARA_PROTEUS_CLAP", "TIARA_PROTEUS_LDR"]
            .into_iter()
            .filter_map(std::env::var_os)
            .any(|p| path == Path::new(&p))
        {
            let [dc] = report.dc.as_slice() else {
                return Err("Missing DC review".into());
            };
            assert_ne!(dc.output, dc.ground);
            assert_eq!(report.nets[dc.ground], "GND");
            assert_eq!(
                report.devices[dc.device].value,
                if dc.inline { "9" } else { "3.3" }
            );
            assert!(!session.conversion.review_available);
            assert_eq!(report.wipers.len(), if dc.inline { 3 } else { 0 });
            if dc.inline {
                let meter = report
                    .devices
                    .iter()
                    .find_map(|p| p.meter.as_ref())
                    .ok_or("DC voltmeter")?;
                assert_eq!(meter.shunt.as_ref().map(|s| s.1.as_str()), Some("100M"));
            }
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
    assert!(session.conversion.ready, "{:?}", report.issues);
    run_gate_vectors(&session.source)?;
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

fn vectors() -> impl Iterator<Item = ([bool; 6], [bool; 3])> {
    (0_u8..64).map(|bits| {
        let inputs: [bool; 6] = std::array::from_fn(|i| (bits >> i) & 1 == 1);
        let [a1, b1, a2, b2, a3, b3] = inputs;
        (inputs, [a1 && b1, a2 || b2, a3 != b3])
    })
}

fn run_gate_vectors(source: &Schematic) -> Result<(), Box<dyn std::error::Error>> {
    use tiara_circuit::{schematic_document::Sheet, schematic_file, symbol_library::SymbolLibrary};
    use tiara_simulation::digital_solver::timing;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("gates.tsc");
    let mut symbols = SymbolLibrary::default();
    let mut sheet = Sheet::holding(tiara_circuit::proteus::to_native(source, &mut symbols)?);
    schematic_file::write(&path, &mut sheet)?;
    for (inputs, expected) in vectors() {
        let mut edited = Sheet::holding(schematic_file::read_with_symbols(&path, &mut symbols)?);
        for (i, high) in inputs.into_iter().enumerate() {
            let name = format!("U{}_D{}", 1 + i / 2, i % 2);
            let id = edited
                .document()
                .parts()
                .iter()
                .find(|p| p.label == name)
                .ok_or("missing switch")?
                .id;
            edited.set_switch_state(id, name, high)?;
        }
        schematic_file::write(&path, &mut edited)?;
        let doc = schematic_file::read_with_symbols(&path, &mut symbols)?;
        let nets = tiara_circuit::netlist::nets(&doc);
        assert_eq!(nets.len(), 9);
        let run = timing::analyze(&doc, &|_| None, 1e-6, false)?;
        assert_eq!(run.inputs.len(), 6);
        assert_eq!(run.lanes.len(), 3);
        for (i, high) in inputs.into_iter().enumerate() {
            let name = format!("U{}_D{}", 1 + i / 2, i % 2);
            let part = doc
                .parts()
                .iter()
                .find(|p| p.label == name)
                .ok_or("missing saved switch")?;
            assert_eq!(part.native_switch_high(), Some(high));
            let gate = doc
                .parts()
                .iter()
                .find(|p| p.label == format!("U{}", 1 + i / 2))
                .ok_or("gate")?;
            assert!(
                nets.iter()
                    .any(|net| net.pins.contains(&(part.id, "3".into()))
                        && net.pins.contains(&(gate.id, (i % 2).to_string())))
            );
        }
        for (i, high) in expected.into_iter().enumerate() {
            let name = format!("U{}_Q", i + 1);
            let probe = run
                .lanes
                .iter()
                .find(|lane| lane.name == name)
                .ok_or("missing probe")?;
            let actual = run
                .nets
                .get(&probe.net)
                .and_then(|edges| edges.last())
                .ok_or("empty probe")?;
            assert_eq!(
                actual.level,
                timing::PulseLevel::from(high),
                "{name} with {inputs:?}"
            );
        }
    }
    Ok(())
}

fn edit_saved_switch(
    state: &Mutex<Workspace>,
    path: &Path,
    invoke: impl Fn(&str, &Value) -> Result<Value, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let owner = state
        .lock()
        .map_err(|_| "lock")?
        .active_mut()
        .interactive_owner();
    let report = invoke("open_proteus", &json!({"owner":owner}))?;
    assert_eq!(report["issues"], json!([]));
    let native = invoke("convert_proteus", &json!({"session":report["session"]}))?;
    assert_eq!(native["parts"].as_array().ok_or("parts")?.len(), 12);
    let id = {
        let mut guard = state.lock().map_err(|_| "lock")?;
        let editor = guard.active_mut();
        editor.save(path)?;
        let saved = editor.open(path)?;
        let id = saved
            .parts
            .iter()
            .find(|p| p.label == "U1_D1")
            .ok_or("switch")?
            .id
            .number();
        editor.edit(crate::Edit::Select { id: Some(id) })?;
        drop(guard);
        id
    };
    let properties = invoke("component_properties", &json!({"id":id}))?;
    assert_eq!(properties["switch_high"], true);
    let edit =
        json!({"session":properties["session"],"label":"U1_D1","value":"","switchHigh":false});
    invoke("apply_component_properties", &edit)?;
    assert!(invoke("apply_component_properties", &edit).is_err());
    let owner = {
        let mut guard = state.lock().map_err(|_| "lock")?;
        let editor = guard.active_mut();
        editor.save(path)?;
        let reopened = editor.open(path)?;
        let part = reopened
            .parts
            .iter()
            .find(|p| p.label == "U1_D1")
            .ok_or("switch")?;
        assert_eq!(part.native_switch_high(), Some(false));
        let owner = editor.interactive_owner();
        drop(guard);
        owner
    };
    let page = invoke("digital_steps", &json!({"owner":owner,"changes":{}}))?;
    let nodes = page["nodes"].as_array().ok_or("nodes")?;
    assert_eq!(nodes.len(), 9);
    assert_eq!(nodes.iter().filter(|n| n["input"] == true).count(), 6);
    Ok(())
}

fn invoke_command(
    window: &tauri::WebviewWindow<test::MockRuntime>,
    url: &url::Url,
    cmd: &str,
    args: &Value,
) -> Result<Value, String> {
    test::get_ipc_response(
        window,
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
}

#[test]
fn external_adder_native_arithmetic() -> Result<(), Box<dyn std::error::Error>> {
    use tiara_circuit::{schematic_document::Sheet, schematic_file, symbol_library::SymbolLibrary};
    use tiara_simulation::digital_solver::timing;
    let Some(path) = std::env::var_os("TIARA_PROTEUS_ADDER") else {
        return Ok(());
    };
    let (_, session) = read(Path::new(&path), "owner".into())?;
    assert!(!session.conversion.ready);
    let mut symbols = SymbolLibrary::default();
    let mut sheet = Sheet::holding(tiara_circuit::proteus::to_logic_drawing(
        &session.source,
        &mut symbols,
    )?);
    let dir = tempfile::tempdir()?;
    let output = dir.path().join("adder.tsc");
    for bits in (0u8..8).rev() {
        for (i, name) in ["SW11", "SW12", "SW13"].into_iter().enumerate() {
            let part = sheet
                .document()
                .parts()
                .iter()
                .find(|p| p.label == name)
                .ok_or("Missing switch")?;
            if bits == 7 {
                assert_eq!(part.native_switch_high(), Some(true));
            }
            sheet.set_switch_state(part.id, name.into(), bits & (1 << i) != 0)?;
        }
        schematic_file::write(&output, &mut sheet)?;
        let doc = schematic_file::read_with_symbols(&output, &mut symbols)?;
        assert_eq!(tiara_circuit::netlist::nets(&doc).len(), 8);
        let run = timing::analyze(&doc, &|_| None, 1e-6, false)?;
        assert_eq!(run.inputs.len(), 3);
        assert_eq!(run.lanes.len(), 2);
        // Sum and carry are the two binary digits of the count of asserted inputs.
        let sum = bits.count_ones();
        for (name, mask) in [("D1", 1), ("D2", 2)] {
            let lane = run
                .lanes
                .iter()
                .find(|l| l.name == name)
                .ok_or("Missing indicator")?;
            let level = run
                .nets
                .get(&lane.net)
                .and_then(|edges| edges.last())
                .ok_or("No logic level")?
                .level;
            assert_eq!(
                level,
                timing::PulseLevel::from(sum & mask != 0),
                "{name} with {bits:03b}"
            );
        }
        sheet = Sheet::holding(doc);
    }
    Ok(())
}

fn import_adder(
    state: &Mutex<Workspace>,
    path: &Path,
    invoke: impl Fn(&str, &Value) -> Result<Value, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let owner = state
        .lock()
        .map_err(|_| "lock")?
        .active_mut()
        .interactive_owner();
    let report = invoke("open_proteus", &json!({"owner":owner}))?;
    assert_eq!(report["issues"], json!([]));
    let plan = report["drawing"]
        .as_array()
        .ok_or("Missing logic projection")?;
    assert_eq!(plan.len(), 10);
    for name in ["SW11", "SW12", "SW13"] {
        let switch = plan.iter().find(|p| p["name"] == name).ok_or("switch")?;
        assert_eq!(switch["high"], true);
    }
    for name in ["D1", "D2"] {
        let led = plan.iter().find(|p| p["name"] == name).ok_or("indicator")?;
        assert_eq!(
            led["omitted"],
            "VF=2.2V · IMAX=10mA · BV=4V · RS=3 · ROFF=100k · TLITMIN=0.1ms"
        );
    }
    let token = &report["session"];
    assert!(invoke("convert_proteus", &json!({"session":token})).is_err());
    assert!(
        invoke(
            "convert_proteus",
            &json!({"session":token,"logicOnly":false})
        )
        .is_err()
    );
    let args = json!({"session":token,"logicOnly":true});
    let native = invoke("convert_proteus", &args)?;
    assert_eq!(native["parts"].as_array().ok_or("parts")?.len(), 10);
    assert!(invoke("convert_proteus", &args).is_err());
    let active = {
        let mut guard = state.lock().map_err(|_| "lock")?;
        let editor = guard.active_mut();
        editor.save(path)?;
        editor.open(path)?;
        let active = editor.interactive_owner();
        drop(guard);
        active
    };
    let page = invoke("digital_steps", &json!({"owner":active,"changes":{}}))?;
    let nodes = page["nodes"].as_array().ok_or("nodes")?;
    assert_eq!(nodes.len(), 8);
    assert_eq!(nodes.iter().filter(|n| n["input"] == true).count(), 3);
    Ok(())
}

fn verify_clap_models(
    state: &Mutex<Workspace>,
    picker: &Picker,
    dir: &Path,
    invoke: impl Fn(&str, &Value) -> Result<Value, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let owner = state
        .lock()
        .map_err(|_| "lock")?
        .active_mut()
        .interactive_owner();
    let report = invoke("open_proteus", &json!({"owner":owner}))?;
    let groups = report["requirements"].as_array().ok_or("requirements")?;
    assert_eq!(groups.len(), 3);
    let units =
        |name: &str, origin: &str, key: &str, count: usize| -> Result<&Vec<Value>, String> {
            let group = groups.iter().find(|g| g["name"] == name).ok_or("model")?;
            assert_eq!(
                group["source"],
                if origin == "kind" { "proteus" } else { "spice" }
            );
            assert_eq!(group[origin], key);
            let units = group["units"].as_array().ok_or("units")?;
            assert_eq!(units.len(), count);
            for unit in units {
                let device = unit["device"].as_u64().ok_or("device")?;
                assert_eq!(
                    report["devices"][usize::try_from(device).map_err(|e| e.to_string())?]["issue"],
                    "External model required"
                );
            }
            Ok(units)
        };
    for unit in units("LX_NPN_SSHF", "kind", "BIPOLAR", 6)? {
        assert_eq!(unit["declaredOrder"], false);
        assert_eq!(unit["primitive"], "ANALOGUE,NPN");
        assert_eq!(unit["package"], "TO18");
        assert_eq!(unit["pins"][0]["role"], "B");
    }
    bind_clap_devices(&report, picker, dir, &invoke)?;
    for unit in units("1N4001", "library", "DIODESINC", 2)? {
        assert_eq!(unit["pins"][1]["role"], "K");
        assert_eq!(unit["package"], "DO41");
    }
    let mut connections = std::collections::BTreeMap::new();
    for unit in units("LM358/NS", "library", "NATOA", 2)? {
        let d = &report["devices"][usize::try_from(unit["device"].as_u64().ok_or("device")?)?];
        let reference = d["reference"].as_str().ok_or("reference")?;
        let numbers = match reference {
            "U2:A" => ["3", "2", "8", "4", "1"],
            "U2:B" => ["5", "6", "8", "4", "7"],
            _ => return Err("unexpected LM358 unit".into()),
        };
        assert_eq!(unit["declaredOrder"], true);
        for (i, (role, n)) in ["+IP", "-IP", "V+", "V-", "OP"]
            .into_iter()
            .zip(numbers)
            .enumerate()
        {
            let pin = &unit["pins"][i];
            assert_eq!(pin["role"], role);
            assert_eq!(pin["shared"], matches!(role, "V+" | "V-"));
            let contact = &d["pins"][usize::try_from(pin["contact"].as_u64().ok_or("pin")?)?];
            assert_eq!(contact["number"], n);
            assert_eq!(contact["name"], role);
            assert!(contact["net"].is_number());
            connections.insert((reference, role), &contact["net"]);
        }
        assert_eq!(connections[&(reference, "V+")], &report["dc"][0]["output"]);
        assert_eq!(connections[&(reference, "V-")], &report["dc"][0]["ground"]);
    }
    assert_eq!(connections[&("U2:A", "OP")], connections[&("U2:B", "+IP")]);
    let wipers = report["wipers"]
        .as_array()
        .ok_or("wipers")?
        .iter()
        .map(|w| json!({"device":w["device"],"basisPoints":5000}))
        .collect::<Vec<_>>();
    let token = &report["session"];
    let args = json!({"session":token,"dcSources":[{"device":report["dc"][0]["device"],"drive":"voltage"}],"wipers":wipers});
    assert!(invoke("convert_proteus", &args).is_err());
    invoke("close_proteus", &json!({"session":token}))?;
    assert_eq!(
        state
            .lock()
            .map_err(|_| "lock")?
            .active_mut()
            .interactive_owner(),
        owner
    );
    Ok(())
}

/// Verify real contacts with synthetic cards. Missing amplifier and other
/// components must still block a partial solve.
fn bind_clap_devices(
    report: &Value,
    picker: &Picker,
    dir: &Path,
    invoke: impl Fn(&str, &Value) -> Result<Value, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let session = &report["session"];
    let groups = report["requirements"].as_array().ok_or("groups")?;
    let mut tokens = Vec::new();
    for (name, card, order) in [
        (
            "LX_NPN_SSHF",
            ".model 2N2222 NPN(IS=2f BF=125 BR=3)",
            json!([["C", "C"], ["B", "B"], ["E", "E"]]),
        ),
        (
            "1N4001",
            ".model 1N4001 D(IS=10n N=1.5 RS=3)",
            json!([["A", "A"], ["K", "K"]]),
        ),
    ] {
        let group = groups
            .iter()
            .position(|g| g["name"] == name)
            .ok_or("model group")?;
        let file = dir.join("DIODESINC.lib");
        std::fs::write(&file, card)?;
        picker.0.lock().map_err(|_| "picker")?.push(Some(file));
        let preview = invoke(
            "preview_proteus_model",
            &json!({"session":session,"group":group}),
        )?;
        assert_eq!(preview["terminals"], order);
        assert_eq!(preview["differentLibrary"], false);
        let token = &preview["token"];
        invoke(
            "set_proteus_model",
            &json!({"session":session,"group":group,"token":token,"action":"confirm"}),
        )?;
        tokens.push(token.clone());
    }
    assert!(
        invoke(
            "proteus_operating_point",
            &json!({"session":session,"models":tokens,"dcSources":[],"wipers":[]})
        )
        .is_err()
    );
    Ok(())
}
