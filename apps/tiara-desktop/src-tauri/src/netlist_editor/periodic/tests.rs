use super::*;
use serde_json::{Value, json};
use tiara_core::netlist_editor::NetlistEditorDocument;

const TONE: &str = "Tone\nV1 in 0 SIN(1 4 1k)\nR1 in out 1k\nR2 out 0 1k\n.tran 1u 1m\n.end";
const RC: &str = "Charge\nV1 in 0 5\nR1 in out 1k\nC1 out 0 1u\n.end";

fn capture(
    text: &str,
    settings: &Settings,
) -> Result<(NetlistEditorDocument, AnalysisRun), String> {
    let mut doc = NetlistEditorDocument::default();
    doc.load("editor.cir".into(), text.into());
    let run = AnalysisRun::capture(&doc, settings.command(), doc.reset_generation, text.into())?;
    Ok((doc, run))
}

fn execute(text: &str, request: Value) -> Result<Report, String> {
    let settings = serde_json::from_value(request).map_err(|why| why.to_string())?;
    let (_, run) = capture(text, &settings)?;
    solve(&run, &settings)
        .map(|p| p.1)
        .map_err(|why| why.message)
}

fn near(value: Option<f64>, expected: f64, tolerance: f64) {
    assert!(
        value.is_some_and(|v| (v - expected).abs() < tolerance),
        "{value:?} vs {expected}"
    );
}

#[test]
fn series_of_edited_divider_tracks_the_fundamental_and_rejects_bad_harmonics() -> Result<(), String>
{
    let mut request = json!({"kind":"fourierSeries","series":{"output":"V(out)","samples":128,"harmonics":4,"baseFrequency":"1k","format":"sineCosine"}});
    for (resistance, gain) in [("1k", 0.5), ("3k", 0.75)] {
        let deck = TONE.replace("R2 out 0 1k", &format!("R2 out 0 {resistance}"));
        let report = execute(&deck, request.clone())?;
        let trace = report.result.ok_or("Missing series")?;
        assert_eq!(trace.rows.len(), 5);
        near(trace.rows[0][1], gain, 1e-6);
        near(trace.rows[1][0], 1000., 1e-8);
        near(trace.rows[1][2], 4. * gain, 2e-5);
        near(trace.thd_percent, 0., 0.001);
    }
    request["series"]["harmonics"] = json!(65);
    assert!(execute(TONE, request).is_err());
    Ok(())
}

#[test]
fn spectrum_uses_edited_transient_and_provider_units() -> Result<(), String> {
    let mut request = json!({"kind":"fourierSpectrum","spectrum":{"output":"V(out)","samples":128,"mode":"spectrum","phaseCorrection":false}});
    let table = execute(TONE, request.clone())?
        .result
        .ok_or("Missing spectrum")?;
    // The complex bin of a 4 V peak sine through an equal divider is 1 V.
    near(table.rows[1][1], 1., 1e-5);
    near(table.rows[1][4], -1., 1e-5);
    request["spectrum"]["mode"] = json!("spectralDensity");
    let table = execute(TONE, request.clone())?
        .result
        .ok_or("Missing density")?;
    near(table.rows[1][1], 0.001, 1e-8);
    assert!(table.columns[1].contains("V/Hz"));
    request["spectrum"]["output"] = json!("V(missing)");
    assert!(execute(TONE, request).is_err());
    Ok(())
}

#[test]
fn formula_setup_does_not_override_authored_timing_or_reuse_a_replaced_draft() -> Result<(), String>
{
    for kind in ["fourierSeries", "fourierSpectrum"] {
        let setup = execute(RC, json!({"kind":kind}))?;
        assert!(setup.result.is_none());
        let reply = serde_json::to_value(setup).map_err(|e| e.to_string())?;
        assert_eq!(reply["kind"], kind);
        let request = json!({"kind":kind,"transient":{"startDisplay":"0","endDisplay":"1m","startingPoint":"zeroInitialValues","drawExcitation":false,"useSwitchModel":false}});
        assert!(execute(RC, request.clone())?.result.is_some());
        assert!(execute(TONE, request).is_err());
        assert!(execute("Broken\nR1 a 0 invalid\n.end", json!({"kind":kind})).is_err());
    }
    for kind in ["fourierSeries", "fourierSpectrum", "steadyState"] {
        let settings = serde_json::from_value(json!({"kind":kind})).map_err(|e| e.to_string())?;
        let (mut doc, run) = capture(TONE, &settings)?;
        doc.load("other.cir".into(), TONE.into());
        assert!(!run.is_current(&doc));
        let other = if kind == "steadyState" {
            "fourierSeries"
        } else {
            "steadyState"
        };
        let wrong = serde_json::from_value(json!({"kind":other})).map_err(|e| e.to_string())?;
        assert!(solve(&run, &wrong).is_err());
    }
    Ok(())
}

#[test]
fn steady_state_tracks_the_edited_rc_and_refuses_unavailable_drives() -> Result<(), String> {
    let setup = execute(RC, json!({"kind":"steadyState"}))?;
    assert!(setup.result.is_none());
    let mut request = json!({"kind":"steadyState","steady":{"values":["0","10m","20m","1"],
        "transientControl":"zeroInitialValues","drawExcitation":false,
        "integrationMethod":"trapezoidal","integrationOrder":2,"method":"transient"}});
    for voltage in [2., 5.] {
        let deck = RC.replace("0 5", &format!("0 {voltage}"));
        let trace = execute(&deck, request.clone())?
            .result
            .ok_or("Missing convergence")?;
        let index = trace
            .columns
            .iter()
            .position(|name| name == "V(out)")
            .ok_or("Missing output")?;
        near(trace.rows[0][index], 0., 1e-9);
        let last = trace.rows.last().ok_or("Missing final row")?;
        near(last[0], 0.02, 1e-10);
        near(last[index], voltage * (1. - (-20.0_f64).exp()), 1e-5);
    }
    assert!(execute(TONE, request.clone()).is_err());
    let options = RC.replace(".end", ".options RELTOL=1e-4\n.end");
    let Err(why) = execute(&options, request.clone()) else {
        return Err("Steady State accepted unsupported solver overrides.".into());
    };
    assert!(why.contains(".OPTIONS"));
    for kind in ["fourierSeries", "fourierSpectrum"] {
        let deck = TONE.replace(".end", ".options RELTOL=1e-4\n.end");
        assert!(execute(&deck, json!({"kind":kind}))?.result.is_some());
    }
    request["steady"]["values"][1] = json!("30m");
    assert!(execute(RC, request).is_err());
    Ok(())
}
