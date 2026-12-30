use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    Manager, WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{self, MockRuntime},
    webview::InvokeRequest,
};

type Checked<T> = Result<T, Box<dyn std::error::Error>>;

fn check_half_adder(plot: &Value) -> Result<(), String> {
    // The XOR and carry paths settle at different times after the same pulse.
    let expected = [
        ("Input_A", vec![0.0, 200e-6, 600e-6]),
        ("Input_B", vec![0.0, 400e-6]),
        (
            "Sum",
            vec![0.0, 200e-6 + 42e-9, 400e-6 + 61e-9, 600e-6 + 68e-9],
        ),
        ("Carry", vec![0.0, 400e-6 + 27e-9, 600e-6 + 19e-9]),
    ];
    let lanes = plot["digital"].as_array().ok_or("Missing timing lanes")?;
    assert_eq!(lanes.len(), expected.len());
    for (lane, (name, times)) in lanes.iter().zip(expected) {
        assert_eq!(lane["sourceName"], name);
        let events = lane["events"].as_array().ok_or("Missing transitions")?;
        assert_eq!(events.len(), times.len(), "{name}");
        for (index, (event, time)) in events.iter().zip(times).enumerate() {
            let actual = event["time"].as_f64().ok_or("Missing edge time")?;
            assert!((actual - time).abs() < 1e-15, "{name} at {time}");
            assert_eq!(event["value"], if index % 2 == 0 { "0" } else { "1" });
        }
    }
    Ok(())
}

fn edit_plot(
    invoke: impl Fn(&str, Value) -> Result<Value, String>,
    id: &str,
    plot: &Value,
) -> Result<(), String> {
    let mut previous = plot["xFormatting"].clone();
    previous["lower"] = plot["xRange"][0].clone();
    previous["upper"] = plot["xRange"][1].clone();
    previous["title"] = plot["xLabel"].clone();
    previous["scale"] = json!("linear");
    previous["manualScale"] = json!(true);
    let mut next = previous.clone();
    next["lower"] = json!(100e-6);
    next["upper"] = json!(500e-6);
    invoke(
        "stage_result_archive_axis",
        json!({
            "pageId": id, "plot": 0, "axis": "x", "previous": previous, "presentation": next
        }),
    )?;

    let sum = &plot["digital"][2];
    let mut previous = sum["yFormatting"].clone();
    previous["lower"] = json!(0);
    previous["upper"] = json!(1);
    previous["title"] = sum["caption"].clone();
    previous["scale"] = json!("linear");
    previous["manualScale"] = json!(true);
    let mut next = previous.clone();
    next["title"] = json!("Sum output");
    next["axisFont"]["italic"] = json!(true);
    invoke(
        "stage_result_archive_axis",
        json!({
            "pageId": id, "plot": 0, "axis": { "lane": sum["yAxis"] },
            "previous": previous, "presentation": next
        }),
    )?;
    let mut previous = sum["pen"].clone();
    previous["title"] = sum["name"].clone();
    previous["visible"] = json!(true);
    previous["rangeOffset"] = Value::Null;
    previous["selectedChannels"] = json!([]);
    let mut next = previous.clone();
    next["lineWidth"] = json!(5);
    next["visible"] = json!(false);
    invoke(
        "stage_result_archive_pens",
        json!({
            "pageId": id, "plot": 0, "curves": [2], "previous": previous, "presentation": next
        }),
    )?;
    Ok(())
}

struct Client {
    app: tauri::App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
}

impl Client {
    fn new(workspace: crate::Workspace) -> Checked<Self> {
        let app = test::mock_builder()
            .manage(Mutex::new(workspace))
            .manage(Mutex::new(crate::ComponentLibrary::at(None)))
            .manage(Mutex::new(crate::AnalysisOptionsState::default()))
            .invoke_handler(tauri::generate_handler![
                super::open_digital_timing,
                super::debug_hdl,
                super::system_verilog::run_system_verilog,
                super::run_digital_timing,
                super::stage_result_archive_axis,
                super::stage_result_archive_pens,
                super::save_result_archive
            ])
            .build(test::mock_context(test::noop_assets()))?;
        let window =
            WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
        Ok(Self { app, window })
    }

    fn invoke(&self, cmd: &str, body: Value) -> Result<Value, String> {
        test::get_ipc_response(
            &self.window,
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
    }
}

#[test]
fn digital_archive_ipc_sn74190_publishes_count_and_carry_in_both_modes() -> Checked<()> {
    let workspace = crate::Workspace::digital_archive_fixture("sn74190-bus.tsc")?;
    let client = Client::new(workspace)?;
    for ideal in [true, false] {
        let setup = client.invoke("open_digital_timing", json!({}))?;
        let status = client.invoke(
            "run_digital_timing",
            json!({"endTime": "1800n", "ideal": ideal, "owner": setup["owner"]}),
        )?;
        let lanes = status["result"]["archive"]["plots"][0]["digital"]
            .as_array()
            .ok_or("Missing counter waveforms")?;
        let lane = |name: &str| {
            lanes
                .iter()
                .find(|lane| lane["name"] == name)
                .ok_or_else(|| format!("Missing counter output {name}"))
        };
        let word = lane("Q")?;
        assert_eq!(word["members"], json!(["Q3", "Q2", "Q1", "Q0"]));
        let terminal = lane("MAX/MIN")?;
        let carry = lane("/RCO")?;
        // Let signals settle before sampling. The disabled clock at 600 ns
        // holds 9. Direction changes at 975 ns, making 0 the terminal count.
        for (ns, count, limit, ripple) in [
            (70, "0000", "0", "1"),
            (170, "1000", "0", "1"),
            (370, "1001", "1", "1"),
            (520, "1001", "1", "1"),
            (670, "1001", "1", "1"),
            (820, "1001", "1", "0"),
            (970, "0000", "0", "1"),
            (1120, "0000", "1", "0"),
            (1270, "1001", "0", "1"),
            (1570, "1000", "0", "1"),
        ] {
            for (output, expected) in [(word, count), (terminal, limit), (carry, ripple)] {
                let event = output["events"]
                    .as_array()
                    .ok_or("Missing counter events")?
                    .iter()
                    .rev()
                    .find(|e| {
                        e["time"]
                            .as_f64()
                            .is_some_and(|t| t <= f64::from(ns) * 1e-9)
                    })
                    .ok_or("Missing counter sample")?;
                assert_eq!(
                    event["value"], expected,
                    "{} at {ns} ns, ideal={ideal}",
                    output["name"]
                );
            }
        }
    }
    Ok(())
}

#[test]
fn digital_archive_ipc_bus_output_follows_declaration_order() -> Checked<()> {
    let client = Client::new(crate::Workspace::digital_archive_fixture("bus-output.tsc")?)?;
    let setup = client.invoke("open_digital_timing", json!({}))?;
    assert_eq!(setup["repeatTiming"], false);
    let status = client.invoke(
        "run_digital_timing",
        json!({"endTime": "50n", "ideal": true, "owner": setup["owner"]}),
    )?;
    let lanes = status["result"]["archive"]["plots"][0]["digital"]
        .as_array()
        .ok_or("Missing bus output lanes")?;
    // Sources occur in Q2, Q0, Q3, Q1 order. The high bit walks from Q0
    // to Q3, then the displayed word becomes ZX01 at 40 ns.
    let expected = [
        ("Q0", &[(0, "1"), (10, "0"), (40, "1")][..]),
        ("Q1", &[(0, "0"), (10, "1"), (20, "0")][..]),
        ("Q2", &[(0, "0"), (20, "1"), (30, "0"), (40, "X")][..]),
        ("Q3", &[(0, "0"), (30, "1"), (40, "Z")][..]),
    ];
    let (word, bits) = lanes.split_last().ok_or("Missing grouped word")?;
    assert_eq!(bits.len(), expected.len());
    for (lane, (name, edges)) in bits.iter().zip(expected) {
        assert_eq!(lane["sourceName"], name);
        assert_eq!(lane["name"], name);
        let events = lane["events"].as_array().ok_or("Missing bus transitions")?;
        assert_eq!(events.len(), edges.len(), "{name}");
        for (event, &(ns, level)) in events.iter().zip(edges) {
            let actual = event["time"].as_f64().ok_or("Missing edge time")?;
            assert!(
                f64::from(ns).mul_add(-1e-9, actual).abs() < 1e-15,
                "{name} at {ns} ns"
            );
            assert_eq!(event["value"], level, "{name} at {ns} ns");
        }
    }
    assert_eq!(word["name"], "Q");
    assert_eq!(word["members"], json!(["Q3", "Q2", "Q1", "Q0"]));
    let events = word["events"].as_array().ok_or("Missing word events")?;
    let words = ["0001", "0010", "0100", "1000", "ZX01"];
    assert_eq!(events.len(), words.len());
    for (event, (tick, value)) in events.iter().zip((0..).zip(words)) {
        assert_eq!(event["value"], value);
        assert!(
            f64::from(tick)
                .mul_add(-10e-9, event["time"].as_f64().ok_or("Missing word time")?)
                .abs()
                < 1e-15
        );
    }
    let id = status["result"]["id"]
        .as_str()
        .ok_or("Missing timing page")?;
    save_filtered_word(&client, id, word)?;
    Ok(())
}

fn save_filtered_word(client: &Client, id: &str, word: &Value) -> Checked<()> {
    let mut previous = word["pen"].clone();
    previous["title"] = word["name"].clone();
    previous["visible"] = json!(true);
    previous["rangeOffset"] = Value::Null;
    previous["selectedChannels"] = json!([]);
    previous["bus"] = word["bus"].clone();
    let mut next = previous.clone();
    next["bus"] = json!({"numbers":2,"checked":[true,false,true,false]});
    client.invoke(
        "stage_result_archive_pens",
        json!({
            "pageId":id, "plot":0, "curves":[4], "previous":previous, "presentation":next
        }),
    )?;
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("bus-output.tdr");
    {
        let state = client.app.state::<Mutex<crate::Workspace>>();
        let mut workspace = state.lock().map_err(|why| why.to_string())?;
        let prepared = workspace.active_mut().prepare_result_archive_save(id)?;
        workspace.finish_result_archive_save(&prepared, &path)?;
    }
    let mut workspace = crate::Workspace::default();
    let editor = workspace.active_mut();
    let (owner, pages) = editor.prepare_result_archive().read(path)?;
    let reopened = serde_json::to_value(editor.finish_result_archive(&owner, pages)?)?;
    let saved = &reopened["result"]["archive"]["plots"][0]["digital"][4];
    assert_eq!(saved["bus"], next["bus"]);
    assert_eq!(saved["members"], word["members"]);
    assert_eq!(saved["events"], word["events"]);
    Ok(())
}

#[test]
fn digital_archive_ipc_preserves_all_edges_after_zoom_and_hide() -> Checked<()> {
    let client = Client::new(crate::Workspace::digital_archive_fixture("adder.tsc")?)?;
    let invoke = |cmd: &str, body| client.invoke(cmd, body);
    let setup = invoke("open_digital_timing", json!({}))?;
    assert_eq!(setup["repeatTiming"], false);
    assert!(setup["endTime"].is_string());
    assert!(
        invoke(
            "run_digital_timing",
            json!({"endTime":"2m","ideal":true,"owner":"stale"})
        )
        .is_err()
    );
    assert_eq!(invoke("open_digital_timing", json!({}))?, setup);
    let status = invoke(
        "run_digital_timing",
        json!({"endTime": "1m", "ideal": false,"owner":setup["owner"]}),
    )?;
    assert_eq!(status["repeatTiming"], false);
    let id = status["result"]["id"]
        .as_str()
        .ok_or("Missing timing page")?;
    let original = &status["result"]["archive"]["plots"][0];
    check_half_adder(original)?;
    assert_eq!(original["digital"][2]["name"], "Sum");
    assert_eq!(original["xRange"], json!([0.0, 0.001]));

    // Supply the first Save As destination without opening a native file picker.
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("half-adder.tdr");
    {
        let state = client.app.state::<Mutex<crate::Workspace>>();
        let mut workspace = state.lock().map_err(|why| why.to_string())?;
        let prepared = workspace.active_mut().prepare_result_archive_save(id)?;
        workspace.finish_result_archive_save(&prepared, &path)?;
        let next = workspace.active_mut().prepare_result_archive_save(id)?;
        drop(workspace);
        assert_eq!(next.path(), Some(path.as_path()));
    }
    edit_plot(invoke, id, original)?;
    let saved = invoke(
        "save_result_archive",
        json!({"pageId": id, "saveAs": false}),
    )?;

    // Reopen in a fresh workspace via the same read and publish path as Open.
    let mut workspace = crate::Workspace::default();
    let editor = workspace.active_mut();
    let (owner, pages) = editor.prepare_result_archive().read(path)?;
    let reopened = serde_json::to_value(editor.finish_result_archive(&owner, pages)?)?;
    for status in [&saved, &reopened] {
        let plot = &status["result"]["archive"]["plots"][0];
        check_half_adder(plot)?;
        assert_eq!(plot["digital"][2]["name"], "Sum output");
        assert_eq!(plot["digital"][2]["captionFont"]["italic"], true);
        for index in [0, 1, 3] {
            assert_eq!(plot["digital"][index], original["digital"][index]);
        }
        assert_eq!(plot["xRange"], json!([100e-6, 500e-6]));
        assert_eq!(plot["savedHidden"], json!([2]));
        assert_eq!(plot["digital"][2]["pen"]["lineWidth"], 5);
    }
    Ok(())
}

#[test]
fn system_verilog_publishes_counter_and_rejects_stale_requests() -> Checked<()> {
    let mut workspace = crate::Workspace::default();
    let owner = workspace.active_mut().interactive_owner();
    let client = Client::new(workspace)?;
    let source = include_str!("../../../examples/system-verilog/Counter.sv");
    let run = |target: &str, text: &str, end: &str| {
        client.invoke(
            "run_system_verilog",
            json!({"owner":target,"source":text,"top":"","endTime":end}),
        )
    };
    assert!(run("another", source, "80n").is_err());
    assert!(run(&owner, source, "invalid").is_err());
    assert!(
        run(&owner, "module bad; logic a; initial a=x; endmodule", "80n")
            .is_err_and(|e| e.contains("SystemVerilog line") && e.contains('x'))
    );
    let reply = run(&owner, source, "80n")?;
    let report = reply["report"].as_str().ok_or("Missing report")?;
    assert!(report.contains("1 passed, 0 failed"));
    for n in 1..=6 {
        assert!(
            report.contains(&format!("{} count={n}", 6000 + n * 10_000)),
            "{report}"
        );
    }
    let plot = &reply["analysis"]["result"]["archive"]["plots"][0];
    let lanes = plot["digital"].as_array().ok_or("No digital waveforms")?;
    assert_eq!(lanes.len(), 5);
    for bit in 0..3 {
        let name = format!("count[{bit}]");
        let events = lanes
            .iter()
            .find(|lane| lane["sourceName"] == name)
            .and_then(|l| l["events"].as_array())
            .ok_or("Missing counter bit")?;
        for n in 0..=6 {
            let sample = f64::from(6 + n * 10) * 1e-9;
            let level = events
                .iter()
                .rev()
                .find(|event| event["time"].as_f64().is_some_and(|t| t <= sample))
                .ok_or("Missing counter sample")?;
            assert_eq!(level["value"], if n & (1 << bit) == 0 { "0" } else { "1" });
        }
    }
    let failed = run(&owner, &source.replace("3'd6", "3'd7"), "80n")?;
    assert!(
        failed["report"]
            .as_str()
            .is_some_and(|report| report.contains("0 passed, 1 failed")
                && report.contains("Expected six rising edges"))
    );
    Ok(())
}

#[test]
fn debug_hdl_publishes_plain_timing_without_hdl_and_rejects_another_document() -> Checked<()> {
    let mut workspace = crate::Workspace::digital_archive_fixture("adder.tsc")?;
    let owner = workspace.active_mut().interactive_owner();
    let client = Client::new(workspace)?;
    let request = json!({"owner":owner, "endTime":"1m", "ideal":false});
    let reply = client.invoke("debug_hdl", request.clone())?;
    assert_eq!(reply.get("trace"), Some(&Value::Null));
    check_half_adder(&reply["analysis"]["result"]["archive"]["plots"][0])?;
    let state = client.app.state::<Mutex<crate::Workspace>>();
    state
        .lock()
        .map_err(|why| why.to_string())?
        .new_document(false);
    let error = client
        .invoke("debug_hdl", request)
        .err()
        .ok_or("Accepted the old owner")?;
    assert!(error.contains("active circuit changed"), "{error}");
    Ok(())
}

fn check_trace(trace: &Value) -> Checked<()> {
    let modules = trace["modules"].as_array().ok_or("Missing HDL instances")?;
    assert_eq!(modules.len(), 4);
    for language in ["vhdl", "verilog"] {
        assert_eq!(
            modules
                .iter()
                .filter(|module| module["language"] == language)
                .count(),
            2
        );
    }
    for module in modules {
        for field in ["path", "name", "source"] {
            assert!(
                module[field].as_str().is_some_and(|s| !s.is_empty()),
                "{field}"
            );
        }
        let signals = module["signals"].as_array().ok_or("Missing signals")?;
        assert!(!signals.is_empty());
        for signal in signals {
            assert!(
                signal["name"].is_string() && signal["kind"].is_string() && signal["net"].is_u64()
            );
        }
        let statements = module["statements"]
            .as_array()
            .ok_or("Missing statements")?;
        assert!(!statements.is_empty());
        for statement in statements {
            assert!(statement["line"].is_u64() && statement["column"].is_u64());
            assert!(
                signals
                    .iter()
                    .any(|signal| signal["net"] == statement["net"])
            );
        }
    }
    let changes = trace["changes"].as_array().ok_or("Missing net changes")?;
    assert!(!changes.is_empty());
    for change in changes {
        assert!(change["net"].is_u64() && change["value"].is_string());
    }
    let events = trace["events"].as_array().ok_or("Missing HDL events")?;
    assert!(!events.is_empty());
    for event in events {
        let module = usize::try_from(event["module"].as_u64().ok_or("Missing event module")?)?;
        let statement = usize::try_from(
            event["statement"]
                .as_u64()
                .ok_or("Missing event statement")?,
        )?;
        assert!(modules[module]["statements"][statement].is_object());
        let time = event["timePs"].as_u64().ok_or("Missing event time")?;
        assert!(time <= 800_000);
        let due = event.get("duePs").ok_or("Missing due time")?;
        assert!(due.is_null() || due.as_u64().is_some_and(|ps| ps >= time));
        assert!(event["delta"].is_u64() && event["value"].is_string());
        assert!(
            usize::try_from(event["cursor"].as_u64().ok_or("Missing cursor")?)? <= changes.len()
        );
    }
    Ok(())
}

#[test]
fn debug_hdl_captures_both_languages_without_changing_timing() -> Checked<()> {
    let mut workspace = crate::Workspace::default();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../examples/verilog/CompareAdders.tsm");
    let editor = workspace.active_mut();
    editor.open(&path)?;
    let owner = editor.interactive_owner();
    let client = Client::new(workspace)?;
    for ideal in [false, true] {
        let reply = client.invoke(
            "debug_hdl",
            json!({"owner":owner, "endTime":"800n", "ideal":ideal}),
        )?;
        assert_eq!(reply["trace"]["endPs"], 800_000);
        assert_eq!(reply["trace"]["ideal"], ideal);
        check_trace(&reply["trace"])?;
        // The two Verilog half adders share source but have independent drivers.
        // Find their first sum transitions by source location, irrespective of
        // the order the scheduler visits unrelated gates at the same tick.
        let trace = &reply["trace"];
        let events = trace["events"].as_array().ok_or("Missing events")?;
        let delay = if ideal { 0 } else { 3_000 };
        for (path, stage) in [("U4#", 0), ("U5#", 1)] {
            let event = events
                .iter()
                .find(|event| {
                    let Some(module) = event["module"]
                        .as_u64()
                        .and_then(|i| usize::try_from(i).ok())
                    else {
                        return false;
                    };
                    let unit = &trace["modules"][module];
                    unit["path"].as_str().is_some_and(|p| p.starts_with(path))
                        && unit["statements"][0]["line"] == 4
                        && event["statement"] == 0
                        && event["timePs"] == 100_000 + stage * delay
                })
                .ok_or("No sum evaluation at expected time")?;
            assert_eq!(event["delta"], if ideal { stage } else { 0 });
            assert_eq!(event["value"], "1");
            assert_eq!(event["duePs"], 100_000 + (stage + 1) * delay);
        }
        let ordinary = client.invoke(
            "run_digital_timing",
            json!({"endTime":"800n", "ideal":ideal}),
        )?;
        let lanes = &reply["analysis"]["result"]["archive"]["plots"][0]["digital"];
        assert!(lanes.as_array().is_some_and(|lanes| !lanes.is_empty()));
        assert_eq!(lanes, &ordinary["result"]["archive"]["plots"][0]["digital"]);
    }
    Ok(())
}
