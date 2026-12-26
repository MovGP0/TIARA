use super::{Settings, Value, fixture, json, level, rf, switch, target};

#[test]
fn ipc_dsg815_flatness_changes_matched_power_while_units_preserve_the_setpoint()
-> Result<(), String> {
    let (client, start, input, _) = fixture(false)?;
    let first = rf(&client, &start, &input, Settings::default())?;
    let id = &first["added"];
    let second = rf(&client, &first, &input, Settings::default())?;
    let mut live = switch(&client, &second, id, &json!({"output":true}))?;
    let mut settings = json!(Settings::default());
    let edit =
        |state: &Value, settings: &Value| switch(&client, state, id, &json!({"settings":settings}));
    let mut tick = 250_000;
    let mut check = |state: &Value, watts: f64| {
        let data = client.send(&json!({"type":"read","target":target(state),"ticks":[tick]}))?;
        tick += 1_000_000;
        // A 1 MHz sine peaks at each of these timestamps. Vpk²/(2 R) gives
        // average power in the fixture's single matched 50 Ω termination.
        level(
            &data["frames"][0]["readings"][0]["volts"],
            (100.0 * watts).sqrt(),
            1e-8,
        )
    };
    check(&live, 1e-4)?;
    for unit in ["dbmv", "dbuv", "volts", "watts", "dbm"] {
        settings["level"] = json!({"unit":unit,"enabled":false,"rows":[
            {"frequencyHz":500_000.0,"correctionDb":5.0},
            {"frequencyHz":1_500_000.0,"correctionDb":15.0}
        ]});
        live = edit(&live, &settings)?;
        assert_eq!(
            live["status"]["devices"][0]["rf"]["settings"]["level"],
            settings["level"]
        );
        check(&live, 1e-4)?;
    }
    settings["level"]["enabled"] = json!(true);
    live = edit(&live, &settings)?;
    let devices = &live["status"]["devices"];
    assert_eq!(devices[0]["rf"]["levelDbm"], -10.0);
    assert_eq!(devices[0]["rf"]["settings"]["levelDbm"], -10.0);
    assert_eq!(devices[0]["rf"]["settings"]["level"]["enabled"], true);
    assert_eq!(devices[1]["rf"]["settings"]["level"]["enabled"], false);
    assert_eq!(devices[1]["rf"]["settings"]["level"]["rows"], json!([]));
    check(&live, 1e-3)?;

    let mut invalid = settings.clone();
    invalid["level"]["rows"][1]["frequencyHz"] = json!(500_000.0);
    assert!(edit(&live, &invalid).is_err());
    invalid = settings.clone();
    invalid["levelDbm"] = json!(15.0);
    assert!(edit(&live, &invalid).is_err());
    check(&live, 1e-3)?;
    settings["level"]["enabled"] = json!(false);
    check(&edit(&live, &settings)?, 1e-4)
}
