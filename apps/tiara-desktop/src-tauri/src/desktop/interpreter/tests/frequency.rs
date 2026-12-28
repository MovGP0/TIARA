use super::{Check, Document, DrawingPreferencesState, run_with_options};
use serde_json::{Value, json};
use std::f64::consts::TAU;
use std::sync::atomic::AtomicBool;

const RC: &str = "R:=1k; C:=1u; Draw(1/(1+R*C*s),Low); Draw(R*C*s/(1+R*C*s),High)";
const RL: &str =
    "R:=100; L:=1m; Function Z(u); Begin Z:=u*L+Replus(R,R+u*L); End; Draw(Z(s),Impedance)";

fn near(value: &Value, expected: f64) -> Check {
    let measured = value.as_f64().ok_or("Expected a finite sample")?;
    assert!(
        (measured - expected).abs() < 1e-10 * expected.abs().max(1.0),
        "{measured} vs {expected}"
    );
    Ok(())
}

fn setup(
    invoke: &impl Fn(&str, Value) -> Result<Value, String>,
    drawing: &str,
    limits: [&str; 2],
    unit: &str,
) -> Check {
    let info = invoke("open_interpreter_drawing", json!({}))?;
    let controls = json!({
        "drawingType":drawing, "parameterName":"s", "parameterUnit":unit,
        "resultName":"ZAbs", "resultUnit":"Ohm", "subdivisions":"2",
        "leftLimit":limits[0], "rightLimit":limits[1],
    });
    let reply = invoke(
        "change_interpreter_drawing",
        json!({
            "session":info["session"],"action":{"type":"accept","controls":controls}
        }),
    )?;
    assert!(reply["info"].is_null(), "{reply}");
    Ok(())
}

pub(super) fn verify(invoke: &impl Fn(&str, Value) -> Result<Value, String>) -> Check {
    let run = |source| invoke("run_interpreter", json!({"source":source,"evaluate":false}));
    let activate = |id: &Value| {
        invoke(
            "change_result_page",
            json!({"action":{"type":"activate","id":id}}),
        )
    };
    setup(invoke, "bode", ["500", "50000"], "Hz")?;
    let response = run(RC)?;
    let status = &response["analysis"];
    let pages = status["pages"].as_array().ok_or("No Bode pages")?;
    assert_eq!(pages.len(), 4);
    let gain = &status["result"];
    assert_eq!(gain["id"], pages[2]["id"]);
    assert_eq!(gain["title"], "Interpreter Bode amplitude");
    assert_eq!(gain["domain"], "frequency");
    assert_eq!(gain["plots"][0]["logarithmic"], true);
    assert_eq!(gain["plots"][0]["yLabel"], "Amplitude [dB]");
    assert_eq!(
        gain["table"]["columns"],
        json!(["Frequency [Hz]", "Low", "High"])
    );
    let phase = activate(&pages[3]["id"])?;
    let angle = &phase["result"];
    assert_eq!(angle["title"], "Interpreter phase");
    assert_eq!(angle["plots"][0]["yLabel"], "Phase [deg]");
    for (row, hz) in [500.0, 5000.0, 50000.0].into_iter().enumerate() {
        let wrc = TAU * hz * 0.001;
        let low = -10.0 * wrc.mul_add(wrc, 1.0).log10();
        let lag = -wrc.atan().to_degrees();
        near(&gain["table"]["rows"][row][0], hz)?;
        near(&gain["table"]["rows"][row][1], low)?;
        near(&angle["table"]["rows"][row][1], lag)?;
        near(
            &gain["plots"][0]["curves"][1]["points"][row][1],
            wrc.log10().mul_add(20.0, low),
        )?;
        near(
            &angle["plots"][0]["curves"][1]["points"][row][1],
            90.0 + lag,
        )?;
    }
    let names = invoke("interpreter_symbols", json!({}))?;
    assert!(names.as_array().is_some_and(|symbols| {
        symbols
            .iter()
            .any(|s| s["name"] == "IP_result4" && s["parameter"] == "f")
    }));
    assert_eq!(run("Draw(1,OK); Draw(1/0,Bad)")?["diagnostic"]["line"], 1);
    assert_eq!(activate(&pages[3]["id"])?["pages"], status["pages"]);
    verify_impedance(invoke)?;
    Ok(())
}

fn verify_impedance(invoke: &impl Fn(&str, Value) -> Result<Value, String>) -> Check {
    for (mode, unit, log, middle) in [
        ("logarithmicLinear", "f", true, 100_000.0),
        ("linearLinear", "Hz", false, 505_000.0),
        ("amplitudeAndPhase", "Hz", false, 505_000.0),
    ] {
        setup(invoke, mode, ["10000", "1000000"], unit)?;
        let response = invoke("run_interpreter", json!({"source":RL,"evaluate":false}))?;
        let status = &response["analysis"];
        let gain = &status["result"];
        assert_eq!(gain["plots"][0]["logarithmic"], log, "{response}");
        assert_eq!(gain["plots"][0]["yLabel"], "ZAbs [Ohm]");
        let page = status["pages"]
            .as_array()
            .and_then(|pages| pages.last())
            .ok_or("No phase")?;
        let phase = invoke(
            "change_result_page",
            json!({"action":{"type":"activate","id":page["id"]}}),
        )?;
        let x = TAU * middle * 0.001;
        let denominator = x.mul_add(x, 40_000.0);
        let real = 100.0 * x.mul_add(x, 20_000.0) / denominator;
        let imag = x * (1.0 + 10_000.0 / denominator);
        near(&gain["table"]["rows"][1][0], middle)?;
        near(&gain["table"]["rows"][1][1], real.hypot(imag))?;
        near(
            &phase["result"]["table"]["rows"][1][1],
            imag.atan2(real).to_degrees(),
        )?;
    }
    setup(invoke, "bode", ["1", "100"], "Hz")?;
    let response = invoke(
        "run_interpreter",
        json!({"source":"Draw(0,NullGain)","evaluate":false}),
    )?;
    let status = &response["analysis"];
    assert_eq!(status["result"]["table"]["rows"][0], json!([1.0, "−∞"]));
    assert_eq!(
        status["result"]["plots"][0]["curves"][0]["points"],
        json!([null, null, null])
    );
    let page = status["pages"]
        .as_array()
        .and_then(|pages| pages.last())
        .ok_or("No phase")?;
    let phase = invoke(
        "change_result_page",
        json!({"action":{"type":"activate","id":page["id"]}}),
    )?;
    assert_eq!(
        phase["result"]["table"]["rows"][0],
        json!([1.0, "Undefined"])
    );
    Ok(())
}

#[test]
fn reopened_bode_program_keeps_the_complex_parameter() -> Check {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("low_pass.ipr");
    let mut doc = Document::default();
    let mut cfg = DrawingPreferencesState::default().configuration(None);
    cfg.drawing_type = 2;
    cfg.parameter_name = "s".into();
    cfg.parameter_unit = "Hz".into();
    cfg.result_unit = "dB|deg".into();
    cfg.left_limit = 500.0;
    cfg.right_limit = 50000.0;
    cfg.subdivisions = 2;
    doc.program.configuration = Some(cfg);
    doc.save(&path, RC)?;
    let reopened = Document::open(path)?;
    let report = run_with_options(
        &reopened.program.source,
        false,
        &AtomicBool::new(false),
        &reopened.options(),
    )
    .map_err(|why| why.message)?;
    let phase = report.traces[0]
        .phase_degrees
        .as_ref()
        .ok_or("Missing phase")?;
    assert!((phase[1] + (TAU * 5.0).atan().to_degrees()).abs() < 1e-10);
    Ok(())
}
