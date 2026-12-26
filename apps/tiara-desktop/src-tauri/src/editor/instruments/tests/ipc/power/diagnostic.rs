use super::limits::placed;
use super::*;

fn panel(reply: &Value) -> &Value {
    &reply["status"]["devices"][1]["load"]
}

fn press(client: &Client, state: &Value, id: &Value, command: &Value) -> Result<Value, String> {
    client.send(&json!({"type":"load","target":target(state),"instance":id,"control":command}))
}

fn start(client: &Client, state: &Value, id: &Value, test: &Value) -> Result<Value, String> {
    let mut settings = panel(state)["settings"].clone();
    settings["test"] = test.clone();
    settings["mode"] = if test["kind"] == "factory" {
        test["mode"].clone()
    } else if test["kind"] == "opp" {
        json!("cp")
    } else {
        json!("cc")
    };
    settings["vonVolts"] = json!(0.5);
    let set = press(client, state, id, &json!({"settings":settings}))?;
    let armed = press(client, &set, id, &json!({"all":true}))?;
    acquire(client, &armed, id)
}

#[test]
fn ipc_placed_load_factory_reports_live_voltage_current_and_load_protection() -> Result<(), String>
{
    let (client, added, id) = placed()?;
    let mut settings = panel(&added)["settings"].clone();
    settings["range"] = json!("low");
    settings["ovpVolts"] = json!(7.);
    let configured = press(&client, &added, &id, &json!({"settings":settings}))?;
    let mut test = json!({"kind":"factory","mode":"cc","value":0.2,"minimum":4.75,"maximum":5.25,
        "passTip":true,"failTip":false,"passSound":false,"failSound":true});
    let mut state = start(&client, &configured, &id, &test)?;
    assert_eq!(panel(&state)["test"]["reason"], "pass");
    assert_eq!(panel(&state)["settings"]["test"], test);
    for (volts, reason) in [(4., "below"), (6., "above"), (5., "pass")] {
        state = acquire(&client, &source_voltage(&client, &state, volts)?, &id)?;
        let load = panel(&state);
        assert_eq!(load["enabled"][0], true);
        assert_eq!(load["test"]["reason"], reason);
        near(&load["test"]["measured"], volts)?;
        near(&load["readings"][0]["amperes"], 0.2)?;
    }
    let protected = acquire(&client, &source_voltage(&client, &state, 8.)?, &id)?;
    assert_eq!(panel(&protected)["test"]["reason"], "protection");
    assert_eq!(panel(&protected)["enabled"][0], false);
    assert!(panel(&protected)["test"]["measured"].is_null());
    let reset = press(&client, &protected, &id, &json!("reset"))?;
    let normal = source_voltage(&client, &reset, 5.)?;
    test["mode"] = json!("cv");
    test["value"] = json!(16.);
    assert!(start(&client, &normal, &id, &test).is_err());
    // At 6 V the 5 V supply is below the CV setpoint. Check the actual
    // current window, which excludes the resulting zero-current sample.
    test["value"] = json!(6.);
    test["minimum"] = json!(0.1);
    test["maximum"] = json!(0.5);
    let cv = start(&client, &normal, &id, &test)?;
    assert_eq!(panel(&cv)["test"]["reason"], "below");
    near(&panel(&cv)["test"]["measured"], 0.)
}

fn source_voltage(client: &Client, state: &Value, volts: f64) -> Result<Value, String> {
    let source = &state["status"]["devices"][0];
    let mut settings = source["supply"]["settings"].clone();
    settings["channels"][0]["volts"] = json!(volts);
    control(
        client,
        state,
        &source["instance"],
        &json!({"settings":settings}),
    )
}

#[test]
fn ipc_placed_load_ocp_and_opp_capture_the_trip_or_timeout_on_the_live_clock() -> Result<(), String>
{
    for kind in ["ocp", "opp"] {
        for (min, max, trip, expected) in [
            (0.21, 0.3, true, "below"),
            (0.19, 0.21, true, "pass"),
            (0.1, 0.19, true, "above"),
            (0.19, 0.21, false, "timeout"),
        ] {
            let (client, added, id) = placed()?;
            let test = json!({"kind":kind, "delaySeconds":0.00025, "start":0.1,
                "step":0.1, "stepSeconds":0.0005, "tripVolts":4.,
                "minimum":min, "maximum":max, "timeoutSeconds":0.0008});
            let delay = start(&client, &added, &id, &test)?;
            assert_eq!(panel(&delay)["test"]["phase"], "delay");
            let first = acquire(&client, &delay, &id)?;
            assert_eq!(first["status"]["lastPs"], 250_000_000);
            let unit = if kind == "ocp" { "amperes" } else { "watts" };
            near(&panel(&first)["readings"][0][unit], 0.1)?;
            // Program a reproducible drop at the second step, independent
            // of the load's own OCP/OPP cutoffs.
            let source = if trip {
                source_voltage(&client, &first, 3.)?
            } else {
                first
            };
            let second = acquire(&client, &source, &id)?;
            assert_eq!(second["status"]["lastPs"], 750_000_000);
            let result = if trip {
                near(&panel(&second)["test"]["measured"], 0.2)?;
                second
            } else {
                let expired = acquire(&client, &second, &id)?;
                assert_eq!(expired["status"]["lastPs"], 1_050_000_000);
                assert!(panel(&expired)["test"]["measured"].is_null());
                expired
            };
            let load = panel(&result);
            assert_eq!(load["enabled"][0], false);
            assert!(load["readings"][0]["trip"].is_null());
            assert_eq!(load["test"]["reason"], expected);
            near(&load["test"]["target"], 0.2)?;
            // The final sample must already reflect the disabled load.
            let resistor = &result["status"]["devices"][0]["supply"]["readings"][0];
            near(
                &resistor["amperes"],
                if trip { 3. / 100. } else { 5. / 100. },
            )?;
        }
    }
    Ok(())
}

#[test]
fn ipc_placed_load_battery_stops_on_each_cutoff_and_clears_the_counter() -> Result<(), String> {
    for (field, value, reason, duration) in [
        ("stopVolts", 5.1, "voltage", 0.),
        ("stopSeconds", 0.002, "time", 0.002),
        ("stopMah", 0.01, "capacity", 0.072),
    ] {
        let (client, added, id) = placed()?;
        let mut test = json!({"kind":"battery","amperes":0.5});
        test[field] = json!(value);
        let first = start(&client, &added, &id, &test)?;
        let stopped = if duration > 0. {
            near(&panel(&first)["readings"][0]["amperes"], 0.5)?;
            acquire(&client, &first, &id)?
        } else {
            first
        };
        let finished = panel(&stopped);
        assert_eq!(finished["test"]["reason"], reason);
        assert_eq!(finished["enabled"][0], false);
        near(&finished["test"]["mah"], duration * 0.5 / 3.6)?;
        near(&finished["test"]["elapsedSeconds"], duration)?;
        let on = press(&client, &stopped, &id, &json!({"all":true}))?;
        let reset = &panel(&on)["test"];
        assert!(reset["reason"].is_null());
        near(&reset["mah"], 0.)?;
        near(&reset["elapsedSeconds"], 0.)?;
    }
    Ok(())
}

#[test]
fn ipc_placed_load_charger_latches_cv_until_input_is_interrupted() -> Result<(), String> {
    let (client, added, id) = placed()?;
    let test = json!({"kind":"charger","amperes":0.1,"volts":6.});
    let first = start(&client, &added, &id, &test)?;
    assert_eq!(panel(&first)["test"]["phase"], "cc");
    near(&panel(&first)["readings"][0]["amperes"], 0.1)?;
    let rise = source_voltage(&client, &first, 6.)?;
    let cv = acquire(&client, &rise, &id)?;
    assert_eq!(panel(&cv)["test"]["phase"], "cv");
    near(&panel(&cv)["readings"][0]["volts"], 6.)?;
    let fall = source_voltage(&client, &cv, 5.)?;
    let latched = acquire(&client, &fall, &id)?;
    assert_eq!(panel(&latched)["test"]["phase"], "cv");
    let off = press(&client, &latched, &id, &json!({"all":false}))?;
    assert_eq!(panel(&off)["test"]["reason"], "interrupted");
    let on = press(&client, &off, &id, &json!({"all":true}))?;
    let restarted = acquire(&client, &on, &id)?;
    assert_eq!(panel(&restarted)["test"]["phase"], "cc");
    near(&panel(&restarted)["test"]["elapsedSeconds"], 0.)
}
