use super::{Settings, fixture, json, level, rf, switch, target};

#[test]
fn ipc_placed_dsg815_train_drives_the_carrier_through_unequal_intervals() -> Result<(), String> {
    let (client, start, input, _) = fixture(false)?;
    let first = rf(&client, &start, &input, Settings::default())?;
    let id = &first["added"];
    let mut settings = json!(Settings::default());
    settings["frequencyHz"] = json!(1e6);
    settings["levelDbm"] = json!(-10.);
    settings["modulation"] = json!("pulse");
    settings["modulationEnabled"] = json!(true);
    settings["pulse"]["output"] = json!(true);
    settings["train"] = json!({"enabled":true,"rows":[
        {"onSeconds":500e-9,"offSeconds":500e-9,"repeat":2},
        {"onSeconds":1e-6,"offSeconds":2e-6,"repeat":1}
    ]});
    let programmed = switch(&client, &first, id, &json!({"settings":settings}))?;
    let mut invalid = settings.clone();
    invalid["train"]["rows"][1]["repeat"] = json!(0);
    assert!(switch(&client, &programmed, id, &json!({"settings":invalid})).is_err());

    let on = switch(&client, &programmed, id, &json!({"output":true}))?;
    let data = client.send(&json!({"type":"read","target":target(&on),"ticks":[
        250_000,750_000,1_250_000,1_750_000,2_250_000,2_750_000,3_250_000,4_750_000,5_250_000
    ]}))?;
    // A matched 50 Ω load at -10 dBm sees ±0.1 V at the quarter-cycle samples.
    // Two 0.5 µs pulses, one 1 µs pulse, a 2 µs gap, then the train restarts.
    for (i, volts) in [0.1, 0., 0.1, 0., 0.1, -0.1, 0., 0., 0.1]
        .into_iter()
        .enumerate()
    {
        level(&data["frames"][i]["readings"][0]["volts"], volts, 1e-8)?;
    }
    let status = client.send(&json!({"type":"status","owner":on["status"]["owner"]}))?;
    let radio = &status["status"]["devices"][0]["rf"];
    assert_eq!(radio["settings"]["train"], settings["train"]);
    assert_eq!(radio["pulse"]["output"], true);
    Ok(())
}
