use super::*;
use tiara_instrument_spectrum_analyzer::{TraceMath, TraceMode};

#[test]
fn ipc_spectrum_video_single_stays_armed_and_zero_span_restores_swept_mode() -> Result<(), String> {
    let (client, start, input, output) = fixture(true)?;
    let generator = rf(&client, &start, &input, Settings::default())?;
    let source = &generator["added"];
    let added = spectrum(&client, &generator, &json!([output]), Spectrum::default())?;
    let id = &added["added"];
    let control = |state: &Value, request: Value| {
        client.send(&json!({
            "type":"spectrum", "target":target(state), "instance":id, "control":{"zeroSpan":request}
        }))
    };
    let mut setup = json!({
        "centerHz":1e6, "sweepSeconds":64e-6, "videoDbm":-30.0, "detector":"rms",
        "markersSeconds":[10e-6, 48e-6]
    });
    assert!(control(&added, setup.clone()).is_err());
    setup["detector"] = json!("peak");
    let entered = control(&added, setup.clone())?;
    let waiting = capture(&client, &entered, id)?;
    let panel = &waiting["status"]["devices"][1]["spectrum"];
    assert_eq!(panel["mode"], "single");
    assert_eq!(panel["envelope"]["waiting"], true);
    assert!(panel["envelope"]["sweep"].is_null());
    let on = switch(&client, &waiting, source, &json!({"output":true}))?;
    let mut done = client.send(&json!({"type":"acquire","target":target(&on),"instance":id}))?;
    if done["status"]["devices"][1]["spectrum"]["mode"] == "single" {
        done = client.send(&json!({"type":"acquire","target":target(&done),"instance":id}))?;
    }
    let panel = &done["status"]["devices"][1]["spectrum"];
    assert_eq!(panel["mode"], "stop");
    let sweep = &panel["envelope"]["sweep"];
    level(&sweep["markers"][1]["seconds"], 48e-6, 1e-12)?;
    level(&sweep["markers"][1]["dbm"], -10.0 + gain_db(1e6), 0.1)?;
    setup["markersSeconds"] = json!([20e-6, 40e-6]);
    let moved = control(&done, setup)?;
    assert_eq!(moved["status"]["lastPs"], done["status"]["lastPs"]);
    let edited = &moved["status"]["devices"][1]["spectrum"]["envelope"]["sweep"];
    assert_eq!(edited["points"], sweep["points"]);
    level(&edited["markers"][0]["seconds"], 20e-6, 1e-12)?;
    let swept = control(&moved, Value::Null)?;
    let actual = capture(&client, &swept, id)?;
    let panel = &actual["status"]["devices"][1]["spectrum"];
    assert!(panel["envelope"].is_null());
    level(&panel["trace"]["peak"]["frequencyHz"], 1e6, 5.0)?;
    Ok(())
}

#[test]
fn ipc_spectrum_trace_math_uses_immutable_frozen_bins_and_independent_power_history()
-> Result<(), String> {
    let (client, start, input, output) = fixture(true)?;
    let generator = rf(&client, &start, &input, Settings::default())?;
    let source = &generator["added"];
    let on = switch(&client, &generator, source, &json!({"output":true}))?;
    let mut settings = Spectrum {
        secondary: [TraceMode::Live, TraceMode::PowerAverage],
        averages: [100, 100, 2],
        ..Spectrum::default()
    };
    let added = spectrum(&client, &on, &json!([output]), settings)?;
    let id = &added["added"];
    let edit = |status: &Value, options: Spectrum| {
        client.send(&json!({
            "type":"spectrum", "target":target(status), "instance":id, "control":{"settings":options}
        }))
    };
    let first = capture(&client, &added, id)?;
    let saved = &first["status"]["devices"][1]["spectrum"]["secondary"][0];
    let reference = saved["markers"][0]["dbm"].as_f64().ok_or("Missing T2")?;
    settings.secondary[0] = TraceMode::Freeze;
    settings.math = TraceMath::Difference { a: 1, b: 2 };
    let frozen = edit(&first, settings)?;
    let carrier = Settings {
        level_dbm: -20.0,
        ..Settings::default()
    };
    let quiet = switch(&client, &frozen, source, &json!({"settings":carrier}))?;
    let second = capture(&client, &quiet, id)?;
    let panel = &second["status"]["devices"][1]["spectrum"];
    assert_eq!(panel["secondary"][0], *saved);
    assert_eq!(panel["averageCounts"], json!([0, 0, 2]));
    level(&panel["mathTrace"]["markers"][0]["dbm"], -10.0, 0.1)?;
    level(
        &panel["secondary"][1]["markers"][0]["dbm"],
        10.0_f64.mul_add(0.55_f64.log10(), reference),
        0.1,
    )?;
    settings.math = TraceMath::Offset { a: 2, db: -6.0 };
    let shifted = edit(&second, settings)?;
    assert_eq!(shifted["status"]["lastPs"], second["status"]["lastPs"]);
    let math = &shifted["status"]["devices"][1]["spectrum"]["mathTrace"];
    level(&math["markers"][0]["dbm"], reference - 6.0, 1e-8)?;
    settings.stop_hz = 1.5e6;
    let cleared = edit(&shifted, settings)?;
    let panel = &cleared["status"]["devices"][1]["spectrum"];
    assert!(panel["trace"].is_null());
    assert_eq!(panel["secondary"], json!([null, null]));
    assert!(panel["mathTrace"].is_null());
    Ok(())
}
