use super::sequence::{panel, placed};
use super::*;

fn program(added: &Value) -> Value {
    let mut settings = panel(added)["settings"].clone();
    settings["delays"][0] = json!({"cycles":2,"end":"off","groups":[
        {"enabled":false,"seconds":0.00025},
        {"enabled":true,"seconds":0.003}
    ]});
    settings["programs"][2] = json!({"cycles":1,"end":"last","groups":[
        {"volts":4.,"currentLimit":1.,"seconds":0.001}
    ]});
    settings
}

#[test]
fn ipc_placed_supply_delayer_visits_exact_edges_and_excludes_all_timers() -> Result<(), String> {
    let (client, added, id) = placed()?;
    let press = |reply: &Value, command: Value| control(&client, reply, &id, &command);
    let mut settings = program(&added);
    let set = press(&added, json!({"settings":settings}))?;
    let timer = json!({"timer":{"channel":3,"enabled":true}});
    let delay = json!({"delayer":{"channel":1,"enabled":true}});
    let armed = press(&set, timer.clone())?;
    assert!(press(&armed, delay.clone()).is_err());
    let free = press(&armed, json!({"timer":{"channel":3,"enabled":false}}))?;
    let mut frame = press(&free, delay)?;
    assert!(press(&frame, timer).is_err());
    settings["delays"][0]["cycles"] = json!(1);
    assert!(press(&frame, json!({"settings":settings})).is_err());

    for (us, on, cycle, group) in [
        (0, false, 1, 0),
        (250, true, 1, 1),
        (3250, false, 2, 0),
        (3500, true, 2, 1),
        (6500, false, 2, 1),
    ] {
        frame = acquire(&client, &frame, &id)?;
        assert_eq!(frame["status"]["lastPs"], us * 1_000_000_u64);
        let supply = panel(&frame);
        assert_eq!(supply["enabled"], json!([on, false, false]));
        assert_eq!(supply["delayers"][0]["cycle"], cycle);
        assert_eq!(supply["delayers"][0]["group"], group);
        assert_eq!(supply["settings"]["channels"], settings["channels"]);
        near(
            &supply["readings"][0]["amperes"],
            if on { 5. / 10. } else { 0. },
        )?;
    }
    assert_eq!(panel(&frame)["delayers"][0]["stop"], "finished");
    Ok(())
}

#[test]
fn ipc_placed_supply_delayer_stops_early_on_measured_power() -> Result<(), String> {
    let (client, added, id) = placed()?;
    let press = |reply: &Value, command: Value| control(&client, reply, &id, &command);
    let mut settings = program(&added);
    settings["delays"][0]["cycles"] = Value::Null;
    settings["delays"][0]["condition"] =
        json!({"quantity":"power","comparison":"above","value":2.});
    let set = press(&added, json!({"settings":settings}))?;
    let live = press(&set, json!({"delayer":{"channel":1,"enabled":true}}))?;
    let waiting = acquire(&client, &live, &id)?;
    assert_eq!(panel(&waiting)["delayers"][0]["enabled"], true);
    // 5 V across 10 Ω is 2.5 W. Open the output and re-solve at that edge.
    let stopped = acquire(&client, &waiting, &id)?;
    assert_eq!(stopped["status"]["lastPs"], 250_000_000);
    let supply = panel(&stopped);
    assert_eq!(supply["delayers"][0]["stop"], "condition");
    assert_eq!(supply["delayers"][0]["nextPs"], Value::Null);
    assert_eq!(supply["enabled"][0], false);
    assert_eq!(supply["readings"][0]["state"], "off");
    near(&supply["settings"]["channels"][0]["volts"], 5.)
}
