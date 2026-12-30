use super::*;
use tiara_core::interpreter::run_with_options;
type Check = Result<(), Box<dyn std::error::Error>>;

#[cfg(feature = "ipc-tests")]
mod frequency;

#[cfg(feature = "ipc-tests")]
mod format;

#[test]
fn edit_keeps_line_endings_bom_and_original_configuration_but_never_overwrites_a_newer_file()
-> Check {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("divider.ipr");
    let source = "\u{feff}Vin := 10;\r\nVin =\r\n";
    let config = "@ Configuration begin\r\n; numerical format\r\n0\r\n1\r\n0\r\n1\r\n4\r\n; math\r\n 1E-0002\r\n10\r\n2e-5\r\n5\r\n; drawing\r\n0\r\ns\r\nV\r\nt\r\nU\r\n\r\n0\r\n1\r\n50\r\n.@ Configuration end\r\n";
    let initial = format!("{source}{config}");
    std::fs::write(&path, &initial)?;
    let mut doc = Document::open(path.clone())?;
    doc.save(&path, "Vin := 10;\nVin =\n")?;
    assert_eq!(std::fs::read_to_string(&path)?, initial);
    doc.save(&path, "Vin := 12;\nVin =\n")?;
    assert_eq!(
        std::fs::read_to_string(&path)?,
        initial.replace("Vin := 10", "Vin := 12")
    );
    let saved = doc.program.clone();
    std::fs::write(&path, b"remote edit")?;
    assert!(doc.save(&path, "U := 5;").is_err());
    assert_eq!(std::fs::read(&path)?, b"remote edit");
    assert_eq!(doc.program, saved);
    let next = dir.path().join("other.ipr");
    assert!(doc.save(&next, "@ Configuration begin").is_err());
    assert!(!next.exists());
    doc.save(&next, "U := 5;")?;
    assert!(std::fs::read_to_string(&next)?.ends_with(config));
    assert_eq!(doc.path, Some(next));
    Ok(())
}

#[test]
fn a_pending_operation_owns_the_interpreter_and_stop_resets_between_runs() -> Check {
    let session = Session::default();
    let exit = ExitPending::default();
    let guard = session.begin(&exit)?;
    assert!(session.busy());
    assert!(session.begin(&exit).is_err());
    session.cancelled.store(true, Ordering::Release);
    assert!(
        matches!(run_with_options("1+2", true, &session.cancelled, &Options::default()), Err(why) if why.message.contains("stopped"))
    );
    drop(guard);
    assert!(!session.busy());
    exit.0.store(true, Ordering::Release);
    assert!(session.begin(&exit).is_err());
    assert!(!session.busy());
    exit.0.store(false, Ordering::Release);
    let _next = session.begin(&exit)?;
    assert!(
        matches!(run_with_options("1+2", true, &session.cancelled, &Options::default()), Ok(report) if report.output == "3")
    );
    Ok(())
}

#[cfg(feature = "ipc-tests")]
#[test]
fn editor_translates_the_whole_equation_then_the_interpreter_runs_it_only_on_request() -> Check {
    use serde_json::{Value, json};
    use tauri::{
        Manager, WebviewWindowBuilder,
        ipc::{CallbackFn, InvokeBody},
        test,
        webview::InvokeRequest,
    };
    let folder = tempfile::tempdir()?;
    let design = folder.path().join("design-numerical.json");
    let app = test::mock_builder()
        .manage(Mutex::new(crate::Workspace::default()))
        .manage(Session::with_design_path(design.clone()))
        .manage(ExitPending::default())
        .invoke_handler(tauri::generate_handler![
            super::open_interpreter_drawing,
            super::change_interpreter_drawing,
            super::numerical::open_numerical_format,
            super::numerical::change_numerical_format,
            super::apply_interpreter_values,
            super::discard_interpreter_values,
            super::super::design_tool::design_tool_open,
            super::super::design_tool::design_tool_preview,
            super::translate_equation,
            super::run_interpreter,
            super::super::change_result_page,
            super::interpreter_symbols,
            super::test_interpreter_signal,
            super::stop_interpreter,
            super::new_interpreter,
            super::interpreter_dirty
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |cmd: &str, body: Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(body),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize::<Value>()
        .map_err(|why| why.to_string())
    };
    let session = app.state::<Session>();
    let original = "R=3\nU=12\nI=\\f(U,R)\n@ Interpreter configuration\nignored";
    let source = invoke("translate_equation", json!({"source":original}))?;
    assert!(
        source
            .as_str()
            .is_some_and(|s| s.contains("12") && !s.contains("ignored"))
    );
    assert!(!session.busy() && !session.dirty());
    assert!(session.lock()?.program.source.is_empty());
    invoke("new_interpreter", json!({}))?;
    invoke("interpreter_dirty", json!({"dirty":true}))?;
    assert!(session.dirty());
    let result = invoke("run_interpreter", json!({"source":source,"evaluate":false}))?;
    assert_eq!(
        result["output"].as_str().map(str::trim),
        Some("I = [4]"),
        "{result}"
    );
    assert!(result.get("diagnostic").is_none());
    let bad = invoke(
        "run_interpreter",
        json!({"source":"R := 10;\nU := UndefinedName;","evaluate":false}),
    )?;
    assert_eq!(bad["diagnostic"]["line"], 2);
    assert_eq!(bad["output"], "");
    assert!(!session.busy() && session.dirty());
    verify_drawing(&invoke)?;
    frequency::verify(&invoke)?;
    let workspace = app.state::<Mutex<crate::Workspace>>();
    verify_bound_commands(&invoke, workspace.clone())?;
    format::verify(&invoke, &session, &workspace, &design)
}

#[cfg(feature = "ipc-tests")]
fn verify_bound_commands(
    invoke: &impl Fn(&str, serde_json::Value) -> Result<serde_json::Value, String>,
    state: EditorState<'_>,
) -> Check {
    use serde_json::json;
    let symbols = invoke("interpreter_symbols", json!({}))?;
    assert!(symbols.as_array().is_some_and(|items| {
        items
            .iter()
            .any(|s| s["name"] == "IP_result1" && s["parameter"] == "t" && s.get("value").is_none())
    }));
    let sample = invoke(
        "run_interpreter",
        json!({"source":"IP_result2(0)", "evaluate":true}),
    )?;
    assert_eq!(sample["output"], "1");
    let token = super::super::with_editor(&state, |editor| {
        let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/filter.tsc");
        let circuit = editor.open(&path)?;
        let vin = circuit
            .parts
            .iter()
            .find(|p| p.label == "Vin")
            .ok_or("Missing Vin")?;
        editor.edit(crate::Edit::Select {
            id: Some(vin.id.number()),
        })?;
        Ok(editor.component_properties(vin.id.number())?.session)
    })?;
    verify_signal(invoke, &token)?;
    super::super::with_editor(&state, |editor| {
        editor.cancel_component_properties(&token);
        Ok(())
    })?;
    let cancelled_request = json!({
        "source":"Function Signal(t); Begin Signal:=t End;",
        "session":token, "start":0, "end":1, "subdivisions":4
    });
    assert!(
        invoke("test_interpreter_signal", cancelled_request)
            .is_err_and(|e| e.contains("no longer active"))
    );
    Ok(())
}

#[cfg(feature = "ipc-tests")]
fn verify_signal(
    invoke: &impl Fn(&str, serde_json::Value) -> Result<serde_json::Value, String>,
    token: &str,
) -> Check {
    use serde_json::json;
    let symbols = invoke("interpreter_symbols", json!({}))?;
    let items = symbols.as_array().ok_or("Missing symbol list")?;
    assert!(!items.iter().any(|s| s["name"] == "IP_result1"));
    let vin = items
        .iter()
        .find(|s| s["name"] == "Vin")
        .and_then(|s| s["value"].as_f64())
        .ok_or("Missing Vin bias")?;
    let signal = |source: &str| {
        invoke(
            "test_interpreter_signal",
            json!({"source":source, "session":token,"start":0,"end":1,"subdivisions":2}),
        )
    };
    let samples = signal("Function Signal(t); Begin Signal:=Vin+t*t; End;")?;
    assert_eq!(
        samples,
        json!([[0.0, vin], [0.5, vin + 0.25], [1.0, vin + 1.0]])
    );
    assert!(
        signal("Function Signal(t); Begin Signal:=missing; End;")
            .is_err_and(|e| e.contains("Line 1"))
    );
    Ok(())
}

#[cfg(feature = "ipc-tests")]
fn verify_drawing(
    invoke: &impl Fn(&str, serde_json::Value) -> Result<serde_json::Value, String>,
) -> Check {
    use serde_json::json;
    let run = |source| {
        invoke(
            "run_interpreter",
            json!({"source":source, "evaluate":false}),
        )
    };
    let report = run("R:=1k; C:=2n; Draw(1-exp(-t/(R*C)), Rise); Draw(exp(-t/(R*C)), Decay)")?;
    let result = &report["analysis"]["result"];
    assert_eq!(result["domain"], "time");
    assert_eq!(
        result["table"]["columns"],
        json!(["t [s]", "Rise", "Decay"])
    );
    assert_eq!(result["plots"][0]["yLabel"], "Out [V]");
    let rows = result["table"]["rows"]
        .as_array()
        .ok_or("Missing samples")?;
    assert_eq!(rows.len(), 101);
    let at_tau = &rows[10];
    let expected = 1.0 - (-1.0_f64).exp();
    assert!((at_tau[1].as_f64().ok_or("Missing rise")? - expected).abs() < 1e-12);
    assert_eq!(at_tau[2], result["plots"][0]["curves"][1]["points"][10][1]);
    let failed = run("Draw(t,Valid); Draw(1/t,Invalid)")?;
    assert!(failed.get("analysis").is_none());
    assert_eq!(failed["diagnostic"]["line"], 1);
    let info = invoke("open_interpreter_drawing", json!({}))?;
    let mut controls = info["controls"].clone();
    controls["leftLimit"] = json!("1");
    controls["rightLimit"] = json!("100");
    controls["parameterName"] = json!("x");
    controls["parameterUnit"] = json!("Hz");
    controls["resultName"] = json!("Gain");
    controls["resultUnit"] = json!("");
    controls["drawingType"] = json!("logarithmicLinear");
    controls["subdivisions"] = json!("2");
    let reply = invoke(
        "change_interpreter_drawing",
        json!({
            "session":info["session"],"action":{"type":"accept","controls":controls}
        }),
    )?;
    assert!(reply["info"].is_null());
    let second = run("Sys A,B; A+B=6; A-B=2; End; Draw(A*x+B,Test); D(sin(0))=")?;
    assert_eq!(
        second["analysis"]["pages"]
            .as_array()
            .ok_or("No pages")?
            .len(),
        2
    );
    let plot = &second["analysis"]["result"]["plots"][0];
    assert_eq!(plot["xLabel"], "x [Hz]");
    assert_eq!(plot["yLabel"], "Gain");
    assert_eq!(plot["logarithmic"], true);
    let y = plot["curves"][0]["points"][1][1]
        .as_f64()
        .ok_or("No log midpoint")?;
    assert!((y - 42.0).abs() < 1e-12);
    // Saving drawing preferences creates an IPR configuration with SCL 4.
    let slope = 0.01_f64.sin() / 0.01;
    let display = tiara_formats::numeric_format::format_display_value(slope, 4);
    assert_eq!(second["output"], format!("D(sin(0)) = [{display}]"));
    Ok(())
}

#[test]
fn drawing_settings_round_trip_without_changing_math_or_the_other_editor() -> Check {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("curves.ipr");
    let mut doc = Document::default();
    let mut original = doc.drawing.configuration(None);
    original.differentiation_step = 0.125;
    original.integration_subdivisions = 81;
    original.curve_label = "Previously stored label".into();
    original.precision = 8;
    doc.program.configuration = Some(original.clone());
    doc.drawing = DrawingPreferencesState::for_program(Some(&original))?;
    let info = doc.drawing.open();
    let mut controls = info.controls;
    controls.left_limit = "NaN".into();
    let invalid = doc
        .drawing
        .change_program(&info.session, DrawingPreferencesAction::Accept { controls })?;
    assert!(invalid.error.is_some());
    let mut controls = invalid
        .info
        .ok_or("Dialog closed on invalid input")?
        .controls;
    controls.left_limit = "1".into();
    controls.right_limit = "21".into();
    controls.parameter_name = "u".into();
    controls.result_unit = "mV".into();
    doc.drawing
        .change_program(&info.session, DrawingPreferencesAction::Accept { controls })?;
    doc.program.configuration = Some(doc.drawing.configuration(Some(&original)));
    doc.save(&path, "Draw(3*u,Y)")?;
    let reopened = Document::open(path)?;
    let options = reopened.options();
    let mut expected = original;
    expected.left_limit = 1.0;
    expected.right_limit = 21.0;
    expected.parameter_name = "u".into();
    expected.result_unit = "mV".into();
    assert_eq!(reopened.program.configuration.as_ref(), Some(&expected));
    let report = run_with_options(
        &reopened.program.source,
        false,
        &AtomicBool::new(false),
        &options,
    )
    .map_err(|why| why.message)?;
    let points = &report.traces[0].points;
    assert_eq!(points[0][1].to_bits(), 3.0_f64.to_bits());
    assert_eq!(points[100][1].to_bits(), 63.0_f64.to_bits());
    assert_eq!(options.differentiation_step.to_bits(), 0.125_f64.to_bits());
    assert_eq!(options.integration_subdivisions, 81);
    assert_eq!(
        DrawingPreferencesState::default()
            .open()
            .controls
            .parameter_name,
        "t"
    );
    Ok(())
}

#[test]
fn draw_cannot_publish_to_another_circuit() -> Check {
    let mut workspace = crate::Workspace::default();
    let owner = workspace.active_mut().interactive_owner();
    let _snapshot = workspace.new_document(false);
    let target = workspace.active_mut();
    let doc = Document::default();
    let cfg = doc.drawing.configuration(None);
    let drawing = doc.options().drawing.ok_or("Missing drawing settings")?;
    let traces = vec![tiara_core::interpreter::Trace {
        label: "Error".into(),
        points: vec![[0.0, 1.0], [1.0, 2.0]],
        phase_degrees: None,
    }];
    assert!(
        target
            .publish_interpreter(&owner, &cfg, &drawing, traces)
            .is_err()
    );
    assert!(target.analysis_status().pages.is_empty());
    Ok(())
}
