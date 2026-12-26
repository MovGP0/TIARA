use super::{Settings, Value, fixture, json, level, rf, switch, target};

fn panel(reply: &Value) -> &Value {
    &reply["status"]["devices"][0]["rf"]
}

#[test]
fn ipc_rf_scan_gates_hold_and_advance_a_live_matched_load() -> Result<(), String> {
    let (client, start, input, _) = fixture(false)?;
    let first = rf(&client, &start, &input, Settings::default())?;
    let id = &first["added"];
    let mut settings = json!(Settings::default());
    settings["frequencyHz"] = json!(10_000.);
    settings["stopHz"] = json!(30_000.);
    settings["sweep"] = json!(true);
    settings["program"] = json!({"manner":"frequency","down":false,"triangle":false,
        "sequence":{"type":"step","points":3,"dwellSeconds":0.02,"stopDbm":-10.,"logarithmic":false}});
    settings["scan"] = json!({"mode":"single","sweep":"key","point":"bus","falling":false});
    let configured = switch(&client, &first, id, &json!({"settings":settings}))?;
    let press = |state: &Value, event: &str| switch(&client, state, id, &json!({"scan":event}));
    assert!(press(&configured, "single").is_err());
    let on = switch(&client, &configured, id, &json!({"output":true}))?;
    assert_eq!(panel(&on)["scan"]["phase"], "single");
    assert!(press(&on, "key").is_err());
    let ready = press(&on, "single")?;
    assert_eq!(panel(&ready)["scan"]["phase"], "sweep");
    assert!(press(&ready, "bus").is_err());
    let armed = press(&ready, "key")?;
    assert_eq!(
        panel(&armed)["scan"],
        json!({"phase":"point","cycle":1,"point":null})
    );
    let one = press(&armed, "bus")?;
    assert_eq!(panel(&one)["point"], 1);
    let sample = |state: &Value, tick: u64, expected| {
        let data = client.send(&json!({"type":"read","target":target(state),"ticks":[tick]}))?;
        level(&data["frames"][0]["readings"][0]["volts"], expected, 1e-8)
    };
    // One automatic dwell plus 1/4 cycle at 10 kHz. A gated point
    // stays at 10 kHz. The new 20 kHz carrier inherits that quarter turn.
    // Keep each separate read within the waveform integration budget.
    sample(&one, 25_000_000, 0.1)?;
    sample(&one, 10_025_000_000, 0.1)?;
    let tick = 20_025_000_000;
    sample(&one, tick, 0.1)?;
    let two = press(&one, "bus")?;
    assert_eq!(panel(&two)["frequencyHz"], 20_000.);
    sample(&two, tick + 12_500_000, 0.)?;
    let three = press(&two, "bus")?;
    assert_eq!(panel(&three)["frequencyHz"], 30_000.);
    assert_eq!(
        panel(&three)["scan"],
        json!({"phase":"complete","cycle":1,"point":3})
    );
    assert!(press(&three, "bus").is_err());
    let reset = press(&three, "reset")?;
    assert_eq!(panel(&reset)["scan"]["phase"], "single");
    assert_eq!(panel(&reset)["frequencyHz"], 10_000.);
    assert_eq!(panel(&reset)["enabled"], true);
    Ok(())
}

#[test]
fn ipc_rf_scan_edge_polarity_and_single_are_local_to_each_generator() -> Result<(), String> {
    let (client, start, input, _) = fixture(false)?;
    let first = rf(&client, &start, &input, Settings::default())?;
    let second = rf(&client, &first, &input, Settings::default())?;
    let id = &first["added"];
    let mut settings = json!(Settings::default());
    settings["sweep"] = json!(true);
    settings["scan"] =
        json!({"mode":"continuous","sweep":"external","point":"auto","falling":true});
    let updated = switch(&client, &second, id, &json!({"settings":settings}))?;
    let on = switch(&client, &updated, id, &json!({"output":true}))?;
    let press = |state: &Value, event: &str| switch(&client, state, id, &json!({"scan":event}));
    assert!(press(&on, "rising").is_err());
    let launched = press(&on, "falling")?;
    assert_eq!(panel(&launched)["scan"]["phase"], "running");
    let single = press(&launched, "single")?;
    assert_eq!(panel(&single)["settings"]["scan"]["mode"], "single");
    assert_eq!(panel(&single)["scan"]["phase"], "sweep");
    let other = &single["status"]["devices"][1]["rf"];
    assert_eq!(other["scan"]["phase"], "idle");
    assert_eq!(other["settings"]["sweep"], false);
    assert_eq!(panel(&single)["pulse"]["triggerIn"], false);
    Ok(())
}
