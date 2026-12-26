use super::sequence::{panel, placed};
use super::*;

fn rule() -> Value {
    json!({
        "enabled":true,
        "voltage":{"comparison":"above","value":4.},
        "current":{"comparison":"above","value":0.3},
        "power":{"comparison":"below","value":3.},
        "afterVoltage":"and","afterCurrent":"and",
        "response":{"warning":true,"beeper":false,"outputOff":false}
    })
}

#[test]
fn ipc_placed_supply_monitor_checks_three_independent_settled_outputs() -> Result<(), String> {
    let (client, added, id) = placed()?;
    let mut settings = panel(&added)["settings"].clone();
    let mut disconnect = rule();
    disconnect["current"]["comparison"] = json!("below");
    disconnect["response"] = json!({"warning":false,"beeper":true,"outputOff":true});
    disconnect["power"]["value"] = json!(16.);
    settings["monitors"] = json!([rule(), rule(), disconnect]);
    let set =
        |state: &Value, profile: &Value| control(&client, state, &id, &json!({"settings":profile}));
    assert!(set(&added, &settings).is_err());
    settings["monitors"][2]["power"]["value"] = json!(1.);
    let configured = set(&added, &settings)?;
    let on = control(&client, &configured, &id, &json!({"all":true}))?;
    let live = acquire(&client, &on, &id)?;
    let status = &panel(&live)["monitors"];
    assert_eq!(panel(&live)["enabled"], json!([true, true, false]));
    assert_eq!(status[0]["warning"], true);
    assert_eq!(status[0]["beeper"], false);
    near(&status[0]["reading"]["watts"], 25. / 10.)?;
    assert!(status[1]["reading"].is_null());
    assert_eq!(status[2]["warning"], false);
    assert_eq!(status[2]["beeper"], true);
    assert_eq!(status[2]["outputOff"], true);
    near(&status[2]["reading"]["watts"], 25. / 50.)?;
    assert_eq!(panel(&live)["readings"][2]["state"], "off");
    // A lower current limit reduces CH1 to 2 V across 10 ohms. CH2
    // should match the newly selected OR rule without touching CH3.
    settings["channels"][0]["currentLimit"] = json!(0.2);
    settings["monitors"][1]["afterCurrent"] = json!("or");
    let changed = acquire(&client, &set(&live, &settings)?, &id)?;
    let next = &panel(&changed)["monitors"];
    assert!(next[0]["reading"].is_null());
    near(&panel(&changed)["readings"][0]["volts"], 2.)?;
    assert_eq!(next[1]["warning"], true);
    near(&next[1]["reading"]["amperes"], 5. / 20.)?;
    assert_eq!(next[2], status[2]);
    Ok(())
}

#[test]
fn ipc_placed_supply_monitor_preserves_ovp_and_ocp_while_notifying() -> Result<(), String> {
    let (client, added, id) = placed()?;
    let mut settings = panel(&added)["settings"].clone();
    settings["channels"][0]["ovpVolts"] = json!(4.);
    settings["channels"][1]["ocpAmperes"] = json!(0.2);
    let mut notify = rule();
    notify["response"] = json!({"warning":true,"beeper":true,"outputOff":true});
    notify["current"]["comparison"] = json!("off");
    settings["monitors"] = json!([notify, notify, null]);
    let configured = control(&client, &added, &id, &json!({"settings":settings}))?;
    let on = control(&client, &configured, &id, &json!({"all":true}))?;
    let tripped = acquire(&client, &on, &id)?;
    assert_eq!(panel(&tripped)["enabled"], json!([false, false, true]));
    for (i, trip) in ["ovp", "ocp"].into_iter().enumerate() {
        let status = &panel(&tripped)["monitors"][i];
        assert_eq!(status["reading"]["trip"], trip);
        assert_eq!(panel(&tripped)["readings"][i]["trip"], trip);
        assert_eq!(status["warning"], true);
        assert_eq!(status["beeper"], true);
        assert_eq!(status["outputOff"], false);
    }
    assert!(control(&client, &tripped, &id, &json!({"all":true})).is_err());
    let reset = control(&client, &tripped, &id, &json!("reset"))?;
    assert!(panel(&reset)["monitors"][0]["reading"].is_null());
    Ok(())
}
