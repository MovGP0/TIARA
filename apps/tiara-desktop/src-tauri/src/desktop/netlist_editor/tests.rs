//! Exercise the registered command, including the asynchronous analysis
//! worker and the serialized revision, diagnostic and result payloads.
use super::{ExitPending, NetlistEditorState};
use crate::{AnalysisOptionsState, EditorPreferences, Workspace};
use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

const CABLE: &str = "50 Ω cascade
Vin in 0 DC 0 PULSE(0 2 1n 0 0 20n 40n)
Rs in a 50
T1 a 0 x 0 Z0=50 TD=1n
O1 x 0 y 0 copper
Y1 y 0 b 0 cable LEN=.5
.model copper LTRA(R=10 L=250n C=100p LEN=1)
.model cable TXL(R=5 L=250n G=2m C=100p LENGTH=3)
Rload b 0 50
.tran .25n 11n 0 .125n
.end";

fn check_fronts(reply: &Value, fixed: bool) -> Result<(), String> {
    let report = &reply["compilation"];
    assert_eq!(report["success"], true, "{}", report["message"]);
    let table = &report["transfer"];
    assert_eq!(table["type"], "transientResults");
    let columns = table["columns"].as_array().ok_or("missing columns")?;
    let rows = table["rows"].as_array().ok_or("missing rows")?;
    assert_eq!(columns[0], "time");
    if fixed {
        assert_eq!(rows.len(), 45);
        for (i, row) in rows.iter().enumerate() {
            let time = row[0].as_f64().ok_or("missing sample time")?;
            let expected = f64::from(u32::try_from(i).map_err(|e| e.to_string())?) * 0.25e-9;
            assert!((time - expected).abs() < 1e-21);
        }
    } else {
        // Accepted steps must include points between the old report times.
        assert!(rows.len() > 45);
        assert!(rows.windows(2).all(|pair| {
            matches!((pair[0][0].as_f64(), pair[1][0].as_f64()),
                (Some(a), Some(b)) if a < b && b - a <= 0.125e-9 + 1e-21)
        }));
    }

    // The matched 50 Ω source launches 1 V. The ideal flight takes 1 ns.
    // The dispersive front takes 5 ns with exp(-R/2Z) attenuation. The
    // final distortionless section uses the Y instance length, adding
    // 2.5 ns and exp(-.05) attenuation. The tail has not reached each
    // observation point at the instant we read its first arrival.
    for (signal, arrival, amplitude) in [
        ("V(x)", 2e-9, 1.),
        ("V(y)", 7e-9, (-0.1_f64).exp()),
        ("V(b)", 9.5e-9, (-0.15_f64).exp()),
    ] {
        let col = columns.iter().position(|v| v == signal).ok_or(signal)?;
        let front = rows
            .iter()
            .position(|row| {
                row[0]
                    .as_f64()
                    .is_some_and(|time| (time - arrival).abs() < 1e-21)
            })
            .ok_or_else(|| format!("{signal}: missing arrival at {arrival}"))?;
        assert!(front > 0);
        for row in &rows[..front] {
            assert!(
                row[col].as_f64().ok_or(signal)?.abs() < 1e-10,
                "{signal}: {row}"
            );
        }
        let measured = rows[front][col].as_f64().ok_or(signal)?;
        assert!(
            (measured - amplitude).abs() < 1e-9,
            "{signal}: {measured} vs {amplitude}"
        );
    }
    Ok(())
}

#[test]
fn mixed_line_fronts_diagnostics_and_retry_cross_the_desktop_command()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let app = test::mock_builder()
        .manage(Mutex::new(NetlistEditorState::default()))
        .manage(Mutex::new(Workspace::default()))
        .manage(Mutex::new(EditorPreferences::read(
            &dir.path().join("editor.json"),
        )))
        .manage(Mutex::new(AnalysisOptionsState::default()))
        .manage(ExitPending::default())
        .invoke_handler(tauri::generate_handler![super::netlist_editor_dialog])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |action: Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: "netlist_editor_dialog".into(),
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
    };
    let change = |state: &Value, command: Value| {
        invoke(json!({"type":"change", "session":state["session"],
            "revision":state["revision"], "command":command}))
    };
    let edit = |state: &Value, text: &str| change(state, json!({"type":"text", "text":text}));
    let run = |state: &Value| {
        change(
            state,
            json!({"type":"transient",
        "text":state["text"], "generation":state["generation"], "settings":null}),
        )
    };
    let opened = invoke(json!({"type":"open"}))?;
    let fixed = run(&edit(&opened, CABLE)?)?;
    assert_eq!(fixed["modified"], true);
    check_fronts(&fixed, true)?;

    let invalid = CABLE.replace("LEN=1)", "LEN=1 REL=2)");
    let draft = edit(&fixed, &invalid)?;
    assert!(draft["compilation"].is_null());
    assert!(run(&fixed).is_err());
    let rejected = run(&draft)?;
    let report = &rejected["compilation"];
    assert_eq!(report["success"], false);
    assert!(report["transfer"].is_null());
    assert!(
        report["message"]
            .as_str()
            .is_some_and(|msg| msg.contains("Unknown lossy line model parameter"))
    );
    let start = invalid.find("REL").ok_or("missing parameter")?;
    assert_eq!(rejected["selection"], json!({"start":start,"end":start+3}));

    let adaptive = CABLE.replace(".tran .25n", ".tran 0");
    let recovered = run(&edit(&rejected, &adaptive)?)?;
    check_fronts(&recovered, false)?;
    let repeated = run(&recovered)?;
    assert_eq!(repeated["compilation"], recovered["compilation"]);
    Ok(())
}
