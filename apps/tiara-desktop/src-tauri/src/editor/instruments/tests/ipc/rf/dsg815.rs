use super::{Settings, Value, fixture, json, level, rf, switch, target};

#[test]
fn ipc_dsg815_step_and_list_apply_levels_on_the_live_clock() -> Result<(), String> {
    let (client, start, input, _) = fixture(false)?;
    let first = rf(&client, &start, &input, Settings::default())?;
    let id = &first["added"];
    let configure = |state: &Value, seq: Value| {
        let mut settings = json!(Settings::default());
        settings["frequencyHz"] = json!(10_000.);
        settings["stopHz"] = json!(20_000.);
        settings["sweep"] = json!(true);
        settings["program"] = json!({"manner":"both","down":false,"triangle":false,"sequence":seq});
        switch(&client, state, id, &json!({"settings":settings}))
    };
    let rows = json!({"type":"list","rows":[
        {"frequencyHz":10000.,"levelDbm":-10.,"dwellSeconds":0.02},
        {"frequencyHz":20000.,"levelDbm":0.,"dwellSeconds":0.03}
    ]});
    let mut invalid = rows.clone();
    invalid["rows"][1]["frequencyHz"] = json!(1.6e9);
    assert!(configure(&first, invalid).is_err());
    let stepped = configure(
        &first,
        json!({"type":"step","points":2,"dwellSeconds":0.02,"stopDbm":0.,"logarithmic":true}),
    )?;
    assert_eq!(stepped["status"]["devices"][0]["rf"]["point"], 1);
    let list = configure(&stepped, rows)?;
    let on = switch(&client, &list, id, &json!({"output":true}))?;
    let data = client.send(
        &json!({"type":"read","target":target(&on),"ticks":[25_000_000,20_012_500_000_u64]}),
    )?;
    for (i, watts) in [0.0001_f64, 0.001].into_iter().enumerate() {
        level(
            &data["frames"][i]["readings"][0]["volts"],
            (100. * watts).sqrt(),
            1e-8,
        )?;
    }
    let status = client.send(&json!({"type":"status","owner":on["status"]["owner"]}))?;
    let radio = &status["status"]["devices"][0]["rf"];
    assert_eq!(radio["point"], 2);
    assert_eq!(radio["frequencyHz"], 20_000.);
    level(&radio["levelDbm"], 0., 1e-9)
}

#[test]
fn ipc_dsg815_external_am_and_pulse_connectors_are_instance_local() -> Result<(), String> {
    let (client, start, input, _) = fixture(false)?;
    let first = rf(&client, &start, &input, Settings::default())?;
    let id = &first["added"];
    let second = rf(&client, &first, &input, Settings::default())?;
    let mut settings = json!(Settings::default());
    settings["modulationEnabled"] = json!(true);
    settings["analog"] = json!({"waveform":"square","external":null});
    settings["modulationHz"] = json!(20_001.);
    let edit = |state: &Value, s: &Value| switch(&client, state, id, &json!({"settings":s}));
    assert!(edit(&second, &settings).is_err());
    settings["modulationHz"] = json!(20_000.);
    settings["analog"]["external"] = json!({"waveform":"square","frequencyHz":1000.,"voltsPp":0.5,"offsetVolts":0.25,"coupling":"dc"});
    let am = edit(&second, &settings)?;
    let on = switch(&client, &am, id, &json!({"output":true}))?;
    let read = |state: &Value, ticks: Value| {
        client.send(&json!({"type":"read","target":target(state),"ticks":ticks}))
    };
    let peak = 0.1;
    level(
        &read(&on, json!([250_000]))?["frames"][0]["readings"][0]["volts"],
        1.5 * peak,
        1e-8,
    )?;
    settings["modulation"] = json!("pulse");
    settings["pulse"] = json!({"external":false,"periodSeconds":1e-6,"widthSeconds":300e-9,"trigger":"external","delaySeconds":10e-9,"inverse":false,"output":true});
    let armed = edit(&on, &settings)?;
    let fired = switch(&client, &armed, id, &json!({"event":{"triggerIn":true}}))?;
    let device = &fired["status"]["devices"];
    assert_eq!(device[0]["rf"]["pulse"]["triggerIn"], true);
    assert_eq!(device[0]["rf"]["pulse"]["output"], false);
    assert_eq!(device[1]["rf"]["pulse"]["triggerIn"], false);
    assert_eq!(device[1]["rf"]["settings"]["modulationEnabled"], false);
    assert!(switch(&client, &fired, &second["added"], &json!({"event":"key"})).is_err());
    let result = read(&fired, json!([500_000, 750_000]))?;
    level(&result["frames"][1]["readings"][0]["volts"], 0., 1e-8)?;
    settings["pulse"]["external"] = json!(true);
    let external = edit(&fired, &settings)?;
    let high = switch(&client, &external, id, &json!({"event":{"pulseIn":true}}))?;
    assert_eq!(high["status"]["devices"][0]["rf"]["pulse"]["gate"], true);
    level(
        &read(&high, json!([1_250_000]))?["frames"][0]["readings"][0]["volts"],
        peak,
        1e-8,
    )
}
