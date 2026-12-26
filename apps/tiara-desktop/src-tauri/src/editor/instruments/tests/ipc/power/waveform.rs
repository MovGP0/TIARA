use super::limits::placed;
use super::*;

fn panel(frame: &Value) -> &Value {
    &frame["status"]["devices"][1]["load"]
}

fn trace(frame: &Value) -> &Value {
    &panel(frame)["waveform"]
}

#[test]
fn ipc_placed_load_waveform_pause_keeps_regulating_and_breaks_the_trace() -> Result<(), String> {
    let (client, added, id) = placed()?;
    let press = |frame: &Value, command: Value| {
        client.send(&json!({"type":"load","target":target(frame),"instance":id,"control":command}))
    };
    assert_eq!(trace(&added)["enabled"], false);
    let enabled = press(&added, json!({"display":{"enabled":true}}))?;
    let fast = json!({"display":{"view":{"mode":"fast","seconds":0.005,"quantity":"current"}}});
    assert!(press(&enabled, fast.clone()).is_err());
    let mut settings = panel(&added)["settings"].clone();
    settings["dynamic"] = json!(true);
    settings["amperes"] = json!(0.1);
    settings["highAmperes"] = json!(0.5);
    settings["slewAmperesPerSecond"] = json!(1000.);
    let configured = press(&enabled, json!({"settings":settings}))?;
    let running = press(&configured, fast)?;
    let on = press(&running, json!({"all":true}))?;
    let first = acquire(&client, &on, &id)?;
    let second = acquire(&client, &first, &id)?;
    let samples = &trace(&second)["samples"];
    assert_eq!(samples.as_array().map(Vec::len), Some(2));
    assert_eq!(samples[0]["atPs"], 0);
    assert_eq!(samples[1]["atPs"], 100_000_000);
    near(&samples[0]["volts"], 5.)?;
    near(&samples[0]["amperes"], 0.1)?;
    let mut frozen = press(&second, json!({"display":{"paused":true}}))?;
    for _ in 0..14 {
        frozen = acquire(&client, &frozen, &id)?;
        assert_eq!(&trace(&frozen)["samples"], samples);
    }
    assert_eq!(frozen["status"]["lastPs"], 1_500_000_000);
    near(&panel(&frozen)["readings"][0]["amperes"], 0.5)?;
    near(
        &frozen["status"]["devices"][0]["supply"]["readings"][0]["amperes"],
        0.5 + 5. / 100.,
    )?;
    let resume = press(&frozen, json!({"display":{"paused":false}}))?;
    let live = acquire(&client, &resume, &id)?;
    let latest = &trace(&live)["samples"][2];
    assert_eq!(latest["gap"], true);
    assert_eq!(latest["atPs"], 1_600_000_000);
    near(&latest["amperes"], 0.5)?;
    let zoom = press(
        &live,
        json!({"display":{"view":{"mode":"fast","seconds":0.0005,"quantity":"voltage"}}}),
    )?;
    assert_eq!(trace(&zoom)["samples"], json!([latest]));
    assert_eq!(trace(&zoom)["quantity"], "voltage");
    let closed = press(&zoom, json!({"display":{"enabled":false}}))?;
    assert_eq!(trace(&closed)["samples"], json!([]));
    assert_eq!(panel(&closed)["enabled"][0], true);
    Ok(())
}
