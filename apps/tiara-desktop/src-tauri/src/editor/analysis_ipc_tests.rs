use super::{Pin, Point};
use crate::{ComponentLibrary, EditorPreferences, ResultPreferences, Workspace};
use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};
use tiara_simulation::analysis_request::{StartingPoint, TransientSettings};

fn sample(run: &Value, name: &str) -> Result<f64, String> {
    let table = &run["table"];
    let column = table["columns"]
        .as_array()
        .and_then(|values| values.iter().position(|v| v == name))
        .ok_or_else(|| format!("Missing {name} in {}", table["columns"]))?;
    table["rows"]
        .as_array()
        .and_then(|rows| rows.last())
        .and_then(|row| row[column].as_f64())
        .ok_or_else(|| format!("Missing numeric sample for {name}"))
}

#[test]
fn ipc_draft_source_preview_uses_the_active_properties_session() -> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    let editor = workspace.active_mut();
    let id = editor.sheet.part_called("V1").ok_or("Missing V1")?.number();
    editor.edit(crate::Edit::Select { id: Some(id) })?;
    let session = editor.component_properties(id)?.session;
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .invoke_handler(tauri::generate_handler![
            crate::desktop::preview_draft_source
        ])
        .build(test::mock_context(test::noop_assets()))
        .map_err(|why| why.to_string())?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
        .build()
        .map_err(|why| why.to_string())?;
    let preview = |token: &str, value: &str| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: "preview_draft_source".into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url::Url::parse("http://tauri.localhost").map_err(|why| why.to_string())?,
                body: InvokeBody::Json(json!({"session": token, "value": value, "duration": "1m"})),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize()
        .map_err(|why| why.to_string())
    };
    let card = "DC 1 PULSE(-2 4 200u 0 0 2m)";
    let result = preview(&session, card)?;
    assert_eq!(result["unit"], "V");
    let points = result["points"]
        .as_array()
        .ok_or("Missing preview points")?;
    assert_eq!(points.first(), Some(&json!([0.0, -2.0])));
    assert_eq!(points.last(), Some(&json!([0.001, 4.0])));
    assert!(preview("stale", card).is_err());
    assert!(preview(&session, "EXP(0 1 1 0 1 0)").is_err());
    Ok(())
}

fn rc_network() -> Workspace {
    // The sample divider has two 1k resistors and a 10 V source.
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    workspace.active_mut().sheet.place_pinned_with_value(
        "C",
        Point::new(44, 20),
        vec![
            Pin::new("1", Point::default()),
            Pin::new("2", Point::new(0, 6)),
        ],
        "1u",
    );
    workspace
}

#[test]
fn ipc_linear_analysis_uses_the_built_in_rc_network_and_repeats() -> Result<(), String> {
    let folder = tempfile::tempdir().map_err(|why| why.to_string())?;
    let export = folder.path().join("Currents.tsv");
    let app = test::mock_builder()
        .manage(crate::desktop::TableDestination(Mutex::new(Some(
            export.clone(),
        ))))
        .manage(Mutex::new(rc_network()))
        .manage(Mutex::new(crate::AnalysisOptionsState::default()))
        .manage(Mutex::new(ComponentLibrary::default()))
        .manage(Mutex::new(ResultPreferences::new(
            tiara_core::user_settings::UserSettings::default(),
        )))
        .manage(Mutex::new(EditorPreferences::read(std::path::Path::new(
            "",
        ))))
        .invoke_handler(tauri::generate_handler![
            crate::desktop::analysis_run,
            crate::desktop::save_nodal_table,
            crate::desktop::analysis_options_dialog,
            crate::desktop::cancel_analysis_run,
            crate::desktop::validate_result_print
        ])
        .build(test::mock_context(test::noop_assets()))
        .map_err(|why| why.to_string())?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
        .build()
        .map_err(|why| why.to_string())?;
    let command = |cmd: &str, body: Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url::Url::parse("http://tauri.localhost").map_err(|why| why.to_string())?,
                body: InvokeBody::Json(body),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize()
        .map_err(|why| why.to_string())
    };
    let invoke = |request: Value| -> Result<Value, String> {
        let run = command("analysis_run", json!({"request": request}))?;
        assert_eq!(run["engine"], "Built-in solver");
        Ok(run)
    };
    let dc = invoke(json!({"type":"operatingPoint"}))?;
    assert!((sample(&dc, "V(2)")? - 5.0).abs() < 1e-12);
    assert!((sample(&dc, "I(V1)")? + 10.0 / 2000.0).abs() < 1e-12);

    // Static diagrams omit sampleRevision in the webview request.
    let print = |page: &Value| {
        command(
            "validate_result_print",
            json!({"id": page["id"], "name": page["title"]}),
        )
    };
    print(&dc)?;
    assert!(
        command(
            "validate_result_print",
            json!({"id": dc["id"], "name": dc["title"], "sampleRevision": "stale"})
        )
        .is_err()
    );

    let ac = invoke(json!({"type":"acNodal", "frequency":"1k"}))?;
    assert!(print(&dc).is_err());
    print(&ac)?;
    let tau = 500.0 * 1e-6;
    let wt = std::f64::consts::TAU * 1000.0 * tau;
    assert!((sample(&ac, "V(2)")? - 5.0 / wt.hypot(1.0)).abs() < 1e-10);
    assert!((sample(&ac, "P(2)")? + wt.atan().to_degrees()).abs() < 1e-10);

    let settings = TransientSettings {
        end_display: "500u".into(),
        starting_point: StartingPoint::ZeroInitialValues,
        ..TransientSettings::default()
    };
    let transient = invoke(json!({"type":"transient", "settings":settings}))?;
    assert!((sample(&transient, "time")? - tau).abs() < 1e-14);
    // Thousand backward Euler intervals over one time constant.
    let expected = 5.0 * (1.0 - (1.0_f64 + 1.0 / 1000.0).powi(-1000));
    assert!((sample(&transient, "V(2)")? - expected).abs() < 1e-10);
    let repeat = invoke(json!({"type":"repeat"}))?;
    assert_eq!(repeat["table"], transient["table"]);

    // Five hidden backward Euler steps per output interval, without
    // changing table length or the previous settings on failed validation.
    let mut limited = settings;
    limited.max_step = Some("100n".into());
    let fine = invoke(json!({"type":"transient", "settings":limited}))?;
    assert_eq!(
        fine["table"]["rows"].as_array().ok_or("no rows")?.len(),
        1001
    );
    let expected = 5.0 * (1.0 - (1.0_f64 + 1.0 / 5000.0).powi(-5000));
    assert!((sample(&fine, "V(2)")? - expected).abs() < 1e-10);
    limited.max_step = Some("-1p".into());
    assert!(invoke(json!({"type":"transient", "settings":limited})).is_err());
    let repeated = invoke(json!({"type":"repeat"}))?;
    assert_eq!(repeated["table"], fine["table"]);
    check_nodal_tables(&command, &export)?;
    check_thread_commands(&app, command)?;
    Ok(())
}

fn check_nodal_tables(
    command: &impl Fn(&str, Value) -> Result<Value, String>,
    export: &std::path::Path,
) -> Result<(), String> {
    let run = |request: Value| command("analysis_run", json!({"request":request}));
    let ac = run(json!({"type":"acTable","frequency":"1k"}))?;
    assert_eq!(ac["nodalTable"]["frequency"], 1000.0);
    assert_eq!(ac["plots"], json!([]));
    let dc = run(json!({"type":"dcTable"}))?;
    let rows = dc["nodalTable"]["rows"]
        .as_array()
        .ok_or("Missing DC rows")?;
    let source = rows
        .iter()
        .find(|r| r["name"] == "V1" && r["category"] == "current")
        .ok_or("Missing current")?;
    assert!(
        (source["value"].as_f64().ok_or("Missing signed current")? + 10.0 / 2000.0).abs() < 1e-12
    );
    assert!(source.get("phase").is_none());
    let save = |page: &Value, categories: Value| {
        command(
            "save_nodal_table",
            json!({"resultId":page["id"],"categories":categories}),
        )
    };
    assert!(save(&ac, json!(["current"])).is_err());
    assert!(save(&dc, json!(["unknown"])).is_err());
    assert!(save(&dc, json!([])).is_err());
    assert_eq!(save(&dc, json!(["current"]))?, json!(export));
    let text = std::fs::read_to_string(export).map_err(|why| why.to_string())?;
    assert!(text.contains("Currents\tV1"));
    assert!(!text.contains("Other voltages"));
    assert!(save(&dc, json!(["node"]))?.is_null());
    let again = run(json!({"type":"repeat"}))?;
    assert_eq!(again["nodalTable"], dc["nodalTable"]);
    Ok(())
}

fn check_thread_commands(
    app: &tauri::App<tauri::test::MockRuntime>,
    command: impl Fn(&str, Value) -> Result<Value, String>,
) -> Result<(), String> {
    use tauri::Manager;
    use tiara_simulation::analysis_request::{AcTransferSettings, Spacing};

    let state = app.state::<Mutex<Workspace>>();
    let workspace = || state.lock().map_err(|why| why.to_string());
    let options = |action| command("analysis_options_dialog", json!({"action": action}));
    let settings = AcTransferSettings {
        start_frequency: "10".into(),
        end_frequency: "1k".into(),
        sweep_type: Spacing::Linear,
        points: "31".into(),
        ..AcTransferSettings::default()
    };
    let mut baseline = None;
    for (index, value) in [1, 0, u16::MAX].into_iter().enumerate() {
        let opened = options(json!({"type":"open"}))?;
        let session = &opened["info"]["session"];
        let change = |count| {
            options(json!({
                "type":"change", "session": session, "message":{"type":"maximumThreadsChanged","value": count}
            }))
        };
        assert!(change(65_536).is_err());
        change(u32::from(value))?;
        let compile = index != 0;
        options(json!({
            "type":"change", "session": session, "message":{"type":"matrixCompilationToggled","value":compile}
        }))?;
        let accepted = options(json!({"type":"accept","session":session,"glitch":"50"}))?;
        assert_eq!(accepted["committed"], true);
        assert_eq!(workspace()?.analysis_workers.preference, value);
        assert_eq!(workspace()?.analysis_workers.matrix_compilation, compile);
        let id = format!("sweep-{index}");
        let run = command(
            "analysis_run",
            json!({
                "runId":id, "request":{"type":"acTransfer","settings": settings}
            }),
        )?;
        assert_eq!(run["engine"], "Built-in solver");
        let route = if compile {
            "Compiled matrix operations"
        } else {
            "Direct matrix operations"
        };
        assert!(
            run["summary"].as_str().is_some_and(|s| s.ends_with(route)),
            "{run}"
        );
        let wt = std::f64::consts::TAU * 1000.0 * 500.0 * 1e-6;
        assert!((sample(&run, "V(2)")? - 5.0 / wt.hypot(1.0)).abs() < 1e-10);
        let first = baseline.get_or_insert_with(|| run["table"].clone());
        assert_eq!(*first, run["table"]);
        assert_eq!(command("cancel_analysis_run", json!({"runId":id}))?, false);
    }

    let active = workspace()?.analysis_workers.begin(Some("busy".into()))?;
    assert_eq!(
        command("cancel_analysis_run", json!({"runId":"stale"}))?,
        false
    );
    assert_eq!(
        command("cancel_analysis_run", json!({"runId":"busy"}))?,
        true
    );
    assert_eq!(active.check(), Err("Analysis cancelled.".into()));
    Ok(())
}

fn frequency_ipc(
    workspace: Workspace,
    valid: &Value,
    invalid: &Value,
    why: &str,
    name: &str,
    gain: f64,
) -> Result<(), String> {
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .manage(Mutex::new(ComponentLibrary::default()))
        .manage(Mutex::new(ResultPreferences::new(
            tiara_core::user_settings::UserSettings::default(),
        )))
        .manage(Mutex::new(EditorPreferences::read(std::path::Path::new(
            "",
        ))))
        .invoke_handler(tauri::generate_handler![
            crate::desktop::analysis_run,
            crate::desktop::validate_result_print
        ])
        .build(test::mock_context(test::noop_assets()))
        .map_err(|why| why.to_string())?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
        .build()
        .map_err(|why| why.to_string())?;
    let command = |cmd: &str, body: Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url::Url::parse("http://tauri.localhost").map_err(|why| why.to_string())?,
                body: InvokeBody::Json(body),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize()
        .map_err(|why| why.to_string())
    };
    let invoke = |request: Value| -> Result<Value, String> {
        let run = command("analysis_run", json!({"request": request}))?;
        assert_eq!(run["engine"], "Built-in solver");
        Ok(run)
    };

    let result = invoke(json!({"type":"frequency","settings":valid}))?;
    assert!((sample(&result, name)? - gain).abs() < 1e-8);
    assert_eq!(result["domain"], "frequency");
    assert_eq!(result["plots"][0]["title"], "Bode amplitude");
    let error = invoke(json!({"type":"frequency","settings":invalid}))
        .err()
        .ok_or("Invalid request succeeded")?;
    assert!(error.contains(why), "{error}");
    let repeat = invoke(json!({"type":"repeat"}))?;
    assert_eq!(result["table"], repeat["table"]);
    if valid["kind"] == "network" {
        check_smith_pi_pad(&invoke, valid.clone())?;
    }
    Ok(())
}

fn check_smith_pi_pad(
    invoke: &impl Fn(Value) -> Result<Value, String>,
    mut settings: Value,
) -> Result<(), String> {
    settings["smith"] = json!(true);
    settings["sweep"]["diagrams"] = json!([]);
    let result = invoke(json!({"type":"frequency","settings":settings}))?;
    assert_eq!(result["domain"], "smith");
    let plot = &result["plots"][0];
    assert_eq!(plot["title"], "Smith");
    assert_eq!(plot["curves"][0]["name"], "S11");
    assert_eq!(plot["curves"][1]["name"], "S22");
    let rows = result["table"]["rows"].as_array().ok_or("Missing matrix")?;
    assert_eq!(rows.len(), 11);
    // The symmetric pad presents 100 Ω in parallel with (100 Ω + 100 Ω || 50 Ω).
    let z0 = 50.;
    let shunt = 1. / (1. / 100. + 1. / z0);
    let input = 1. / (1. / 100. + 1. / (100. + shunt));
    let reflection = (input - z0) / (input + z0);
    let transmission = (1. + reflection) * shunt / (100. + shunt);
    for (i, row) in (0..=10).zip(rows) {
        let hz = row[0].as_f64().ok_or("Missing frequency")?;
        let fraction = f64::from(i) / 10.;
        assert!((hz / (1e3 * 1e3_f64.powf(fraction)) - 1.).abs() < 1e-10);
        for (j, re) in [reflection, transmission, transmission, reflection]
            .into_iter()
            .enumerate()
        {
            assert!((row[1 + 2 * j].as_f64().ok_or("Missing real part")? - re).abs() < 1e-10);
            assert!(
                row[2 + 2 * j]
                    .as_f64()
                    .ok_or("Missing imaginary part")?
                    .abs()
                    < 1e-10
            );
        }
    }
    settings["mode"] = json!("z");
    let error = invoke(json!({"type":"frequency","settings":settings}))
        .err()
        .ok_or("Smith chart accepted a Z matrix")?;
    assert!(error.contains("S parameters"), "{error}");
    let repeat = invoke(json!({"type":"repeat"}))?;
    assert_eq!(result["table"], repeat["table"]);
    assert_eq!(result["plots"], repeat["plots"]);
    Ok(())
}

#[test]
fn ipc_frequency_multisine_measures_a_divider_and_keeps_repeat() -> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    workspace
        .active_mut()
        .sheet
        .place_analysis_marker(
            tiara_circuit::schematic_document::NoteKind::Output,
            Point::new(44, 20),
            Point::new(44, 26),
        )
        .ok_or("Missing output")?;
    let settings = json!({"kind":"multisine","sweep":{"startFrequency":"1k","endFrequency":"4k","points":"4","sweepType":"linear","diagrams":["bode"],"loopGainOnly":false},"amplitude":"0.1","source":"V1","cycles":2,"settling":"0","startingPoint":"zeroInitialValues","impulseWidth":null});
    let mut invalid = settings.clone();
    invalid["settling"] = json!("-1");
    let probe =
        tiara_circuit::spice_netlist::voltage_outputs(workspace.active_mut().sheet.document())?
            .remove(0);
    frequency_ipc(
        workspace,
        &settings,
        &invalid,
        "steady-state",
        &format!("H({})", probe.name),
        0.5,
    )
}

#[test]
fn ipc_frequency_network_uses_both_placed_ports_and_keeps_repeat() -> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let sheet = &mut workspace.active_mut().sheet;
    let a = Point::new(6, -1);
    let b = Point::new(-6, -1);
    let g = Point::new(6, 1);
    let h = Point::new(-6, 1);
    sheet.place_pinned_with_designator(
        "NetworkAnalyzer",
        Point::default(),
        vec![
            Pin::new("P1+", a),
            Pin::new("P1-", g),
            Pin::new("P2+", b),
            Pin::new("P2-", h),
        ],
        "",
        Some("VNA"),
    );
    for pin in [a, b, g, h] {
        let dx = if pin.x > 0 { 3 } else { -3 };
        sheet.draw_wire(pin, pin.moved(dx, 0), crate::editor::WireKind::Wire);
    }
    sheet.place("GND", g);
    sheet.place("GND", h);
    for (p, n) in [(a, g), (a, b), (b, h)] {
        sheet.place_pinned_with_value(
            "R",
            Point::default(),
            vec![Pin::new("1", p), Pin::new("2", n)],
            "100",
        );
    }
    let settings = json!({"kind":"network","sweep":{"startFrequency":"1k","endFrequency":"1meg","points":"11","sweepType":"logarithmic","diagrams":["bode"],"loopGainOnly":false},"analyzer":"VNA1","mode":"s","entry":2,"reference":"50"});
    let mut invalid = settings.clone();
    invalid["analyzer"] = json!("missing");
    frequency_ipc(
        workspace,
        &settings,
        &invalid,
        "Network analyzer",
        "H(S21)",
        4.0 / 15.0,
    )
}
