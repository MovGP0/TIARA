use super::*;
use crate::editor::Edit;

/// A schematic EL1 wired across the measured 100 ohm branch and CH1.
pub(super) fn placed() -> Result<(Client, Value, Value), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    let placed = editor.edit(Edit::Place {
        kind: "ElectronicLoad".into(),
        at: Point::new(20, 16),
    })?;
    let id = placed
        .parts
        .last()
        .ok_or("Missing placed electronic load")?
        .id;
    let sheet = &mut editor.sheet;
    sheet.place_pinned_with_value("R", Point::new(5, 15), definition("R").0, "100");
    sheet.place_pinned_with_value("GND", Point::new(2, 17), definition("GND").0, "");
    for (x1, y1, x2, y2) in [(8, 15, 14, 15), (2, 15, 2, 17), (2, 17, 14, 17)] {
        sheet.draw_wire(Point::new(x1, y1), Point::new(x2, y2), WireKind::Wire);
    }
    assert_eq!(
        editor.snapshot().instrument_terminals[&id.number()],
        [true, true, false, false]
    );
    let pin = |name| json!({"type":"pin","value":{"part":id,"name":name}});
    let channels = json!([{"number":1,"port":{"type":"voltage","leads":[pin("+"),pin("-")]}}]);
    let owner = editor.interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let ready = client.start(&owner, &json!({"type":"dc"}))?;
    let supply = add_supply(&client, &ready, &channels)?;
    let on = control(
        &client,
        &supply,
        &supply["added"],
        &json!({"output":{"channel":1,"enabled":true}}),
    )?;
    let added = client.send(&json!({"type":"addLoad","target":target(&on),"channels":channels,"settings":LoadSettings::default()}))?;
    let instance = added["added"].clone();
    Ok((client, added, instance))
}

fn panel(frame: &Value) -> &Value {
    &frame["status"]["devices"][1]["load"]
}

#[test]
fn ipc_placed_load_ranges_lock_and_slew_rises_at_intermediate_ticks() -> Result<(), String> {
    let (client, added, id) = placed()?;
    let press = |frame: &Value, command: Value| {
        client.send(&json!({"type":"load","target":target(frame),"instance":id,"control":command}))
    };
    let mut settings = panel(&added)["settings"].clone();
    settings["range"] = json!("low");
    settings["amperes"] = json!(4.1);
    assert!(press(&added, json!({"settings":settings})).is_err());
    settings["amperes"] = json!(0.5);
    settings["staticSlew"] = json!(1000.);
    let configured = press(&added, json!({"settings":settings}))?;
    let on = press(&configured, json!({"all":true}))?;
    let mut frame = acquire(&client, &on, &id)?;
    near(&panel(&frame)["readings"][0]["amperes"], 0.)?;
    settings["range"] = json!("high");
    assert!(press(&frame, json!({"settings":settings})).is_err());
    for i in 1..=10 {
        frame = acquire(&client, &frame, &id)?;
        near(
            &panel(&frame)["readings"][0]["amperes"],
            0.05 * f64::from(i),
        )?;
        assert_eq!(frame["status"]["lastPs"], i * 50_000_000);
    }
    let off = press(&frame, json!({"all":false}))?;
    let high = press(&off, json!({"settings":settings}))?;
    assert_eq!(panel(&high)["settings"]["range"], "high");
    Ok(())
}

#[test]
fn ipc_placed_load_waits_for_von_and_clears_the_latch_on_disable() -> Result<(), String> {
    let (client, added, id) = placed()?;
    let supply = &added["status"]["devices"][0]["instance"];
    let press = |frame: &Value, command: Value| {
        client.send(&json!({"type":"load","target":target(frame),"instance":id,"control":command}))
    };
    let volts = |frame: &Value, v: f64| {
        let mut settings = Settings::default();
        settings.channels[0].volts = v;
        control(&client, frame, supply, &json!({"settings":settings}))
    };
    let mut settings = panel(&added)["settings"].clone();
    settings["vonVolts"] = json!(5.);
    settings["vonLatch"] = json!(true);
    settings["amperes"] = json!(0.1);
    let set = press(&added, json!({"settings":settings}))?;
    let on = press(&set, json!({"all":true}))?;
    let armed = acquire(&client, &on, &id)?;
    assert_eq!(panel(&armed)["enabled"][0], true);
    assert_eq!(panel(&armed)["readings"][0]["state"], "armed");
    near(&panel(&armed)["readings"][0]["amperes"], 0.)?;
    let rising = acquire(&client, &volts(&armed, 6.)?, &id)?;
    near(&panel(&rising)["readings"][0]["amperes"], 0.1)?;
    let falling = acquire(&client, &volts(&rising, 4.)?, &id)?;
    near(&panel(&falling)["readings"][0]["amperes"], 0.1)?;
    let off = press(&falling, json!({"all":false}))?;
    let again = acquire(&client, &press(&off, json!({"all":true}))?, &id)?;
    assert_eq!(panel(&again)["readings"][0]["state"], "armed");
    Ok(())
}

#[test]
fn ipc_placed_load_captures_current_or_power_before_dp832_cuts_output() -> Result<(), String> {
    for (kind, scale) in [("ocp", 1.), ("opp", 5.)] {
        let (client, added, id) = placed()?;
        let source = &added["status"]["devices"][0];
        let mut settings = source["supply"]["settings"].clone();
        // 0.05 A in the parallel resistance plus the 0.2 A second step
        // trips this output. Only EL1's own branch belongs to the test.
        settings["channels"][0]["ocpAmperes"] = json!(0.24);
        let ready = control(
            &client,
            &added,
            &source["instance"],
            &json!({"settings":settings}),
        )?;
        let press = |frame: &Value, command: Value| {
            client.send(
                &json!({"type":"load","target":target(frame),"instance":id,"control":command}),
            )
        };
        let mut config = panel(&ready)["settings"].clone();
        config["vonVolts"] = json!(2.);
        config["test"] = json!({"kind":kind,"start":0.1*scale,"step":0.1*scale,"delaySeconds":0.,
            "stepSeconds":0.001,"minimum":0.19*scale,"maximum":0.21*scale,"tripVolts":1.,"timeoutSeconds":0.01});
        let set = press(&ready, json!({"settings":config}))?;
        let on = press(&set, json!({"all":true}))?;
        let first = acquire(&client, &on, &id)?;
        near(&panel(&first)["readings"][0]["amperes"], 0.1)?;
        let second = acquire(&client, &first, &id)?;
        assert_eq!(
            second["status"]["devices"][0]["supply"]["readings"][0]["trip"],
            "ocp"
        );
        near(&panel(&second)["test"]["measured"], 0.2 * scale)?;
        assert_eq!(panel(&second)["test"]["reason"], "pass");
        assert_eq!(panel(&second)["enabled"][0], false);
    }
    Ok(())
}
