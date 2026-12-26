use super::limits::placed;
use super::*;

const US: u64 = 1_000_000;

fn panel(frame: &Value) -> &Value {
    &frame["status"]["devices"][1]["load"]
}

fn tick(frame: &Value) -> Result<u64, String> {
    frame["status"]["lastPs"]
        .as_u64()
        .ok_or_else(|| "Missing load tick".to_owned())
}

fn send(client: &Client, frame: &Value, id: &Value, control: &Value) -> Result<Value, String> {
    client.send(&json!({"type":"load","target":target(frame),"instance":id,"control":control}))
}

fn current(frame: &Value, expected: f64) -> Result<(), String> {
    near(&panel(frame)["readings"][0]["amperes"], expected)?;
    // The enabled 5 V supply serves both EL1 and the 100 Ω parallel branch.
    near(
        &frame["status"]["devices"][0]["supply"]["readings"][0]["amperes"],
        expected + 5. / 100.,
    )
}

#[test]
fn ipc_placed_load_transients_wait_for_events_and_slew_both_ways() -> Result<(), String> {
    for (kind, source) in [("pulsed", "bus"), ("toggled", "digital")] {
        let (client, added, id) = placed()?;
        let press = |frame: &Value, command: Value| send(&client, frame, &id, &command);
        let mut settings = panel(&added)["settings"].clone();
        settings["dynamic"] = json!(true);
        settings["amperes"] = json!(0.1);
        settings["highAmperes"] = json!(0.5);
        settings["slewAmperesPerSecond"] = json!(2000.);
        settings["program"] = json!({"kind":kind,"trigger":source,"fallAmperesPerSecond":1000.});
        let configured = press(&added, json!({"settings":settings}))?;
        let on = press(&configured, json!({"all":true}))?;
        let first = acquire(&client, &on, &id)?;
        assert!(press(&first, json!({"trigger":"manual"})).is_err());
        let waiting = acquire(&client, &first, &id)?;
        current(&waiting, 0.1)?;
        assert_eq!(panel(&waiting)["program"]["level"], "b");
        let event = press(&waiting, json!({"trigger":source}))?;
        let start = acquire(&client, &event, &id)?;
        current(&start, 0.1)?;
        let mid = acquire(&client, &start, &id)?;
        current(&mid, 0.3)?;
        let mut high = acquire(&client, &mid, &id)?;
        assert_eq!(tick(&high)? - tick(&start)?, 200 * US);
        current(&high, 0.5)?;
        assert_eq!(panel(&high)["program"]["level"], "a");
        if kind == "pulsed" {
            assert!(press(&high, json!({"trigger":source})).is_err());
            for _ in 0..10 {
                high = acquire(&client, &high, &id)?;
                current(&high, 0.5)?;
            }
            assert_eq!(tick(&high)? - tick(&start)?, 1200 * US);
        } else {
            let held = acquire(&client, &high, &id)?;
            current(&held, 0.5)?;
            let again = press(&held, json!({"trigger":source}))?;
            high = acquire(&client, &again, &id)?;
        }
        let mut low = high.clone();
        for index in 1..=4 {
            low = acquire(&client, &low, &id)?;
            current(&low, f64::from(5 - index) / 10.)?;
        }
        assert_eq!(tick(&low)? - tick(&high)?, 400 * US);
        assert_eq!(panel(&low)["program"]["state"], "armed");
        assert_eq!(panel(&low)["program"]["level"], "b");
    }
    Ok(())
}

#[test]
fn ipc_placed_load_list_cycles_on_exact_edges_then_holds_or_stops() -> Result<(), String> {
    for (mode, values, end) in [("cr", [50., 25.], "hold"), ("cp", [0.5, 1.], "off")] {
        let (client, added, id) = placed()?;
        let press = |frame: &Value, command: Value| send(&client, frame, &id, &command);
        let mut settings = panel(&added)["settings"].clone();
        settings["mode"] = json!(mode);
        settings["program"] = json!({"trigger":"manual","list":{"steps":[
            {"value":values[0],"dwellSeconds":0.00025},
            {"value":values[1],"dwellSeconds":0.0005}
        ],"cycles":2,"end":end}});
        let configured = press(&added, json!({"settings":settings}))?;
        let armed = press(&configured, json!({"all":true}))?;
        let waiting = acquire(&client, &armed, &id)?;
        current(&waiting, 0.1)?;
        assert_eq!(panel(&waiting)["program"]["state"], "armed");
        let event = press(&waiting, json!({"trigger":"manual"}))?;
        let mut frame = acquire(&client, &event, &id)?;
        let origin = tick(&frame)?;
        current(&frame, 0.1)?;
        for (dt, step, cycle, amps) in [(250, 2, 1, 0.2), (750, 1, 2, 0.1), (1000, 2, 2, 0.2)] {
            frame = acquire(&client, &frame, &id)?;
            assert_eq!(tick(&frame)?, origin + dt * US);
            assert_eq!(panel(&frame)["program"]["step"], step);
            assert_eq!(panel(&frame)["program"]["cycle"], cycle);
            current(&frame, amps)?;
        }
        let done = acquire(&client, &frame, &id)?;
        assert_eq!(tick(&done)?, origin + 1500 * US);
        assert_eq!(panel(&done)["enabled"][0], end == "hold");
        if end == "hold" {
            assert_eq!(panel(&done)["program"]["state"], "holding");
            current(&done, 0.2)?;
        } else {
            current(&done, 0.)?;
        }
    }
    Ok(())
}

#[test]
fn ipc_placed_load_cc_list_cancels_and_trips_under_slew() -> Result<(), String> {
    let (client, added, id) = placed()?;
    let press = |frame: &Value, command: Value| send(&client, frame, &id, &command);
    let mut settings = panel(&added)["settings"].clone();
    settings["ocpAmperes"] = json!(0.3);
    settings["program"] = json!({"trigger":"bus","list":{"steps":[
        {"value":0.1,"dwellSeconds":0.0005,"slewAmperesPerSecond":1000.},
        {"value":0.5,"dwellSeconds":0.0005,"slewAmperesPerSecond":2000.}
    ],"cycles":null,"end":"off"}});
    let configured = press(&added, json!({"settings":settings}))?;
    assert!(press(&configured, json!({"trigger":"digital"})).is_err());
    let live = press(&configured, json!({"trigger":"bus"}))?;
    let low = acquire(&client, &live, &id)?;
    current(&low, 0.1)?;
    let cancelled = press(&low, json!({"all":false}))?;
    let stopped = acquire(&client, &cancelled, &id)?;
    assert_eq!(panel(&stopped)["program"]["state"], "idle");
    current(&stopped, 0.)?;
    let again = press(&stopped, json!({"trigger":"bus"}))?;
    let first = acquire(&client, &again, &id)?;
    let edge = acquire(&client, &first, &id)?;
    assert_eq!(tick(&edge)? - tick(&first)?, 500 * US);
    current(&edge, 0.1)?;
    let trip = acquire(&client, &edge, &id)?;
    assert_eq!(tick(&trip)? - tick(&edge)?, 200 * US);
    assert_eq!(panel(&trip)["readings"][0]["trip"], "ocp");
    assert_eq!(panel(&trip)["program"]["state"], "idle");
    assert_eq!(panel(&trip)["enabled"][0], false);
    assert!(press(&trip, json!({"trigger":"bus"})).is_err());
    Ok(())
}
