use super::*;
use crate::editor::definition;
use tiara_circuit::schematic_document::WireKind;
use tiara_instrument_electronic_load::{Mode, Settings as LoadSettings};
use tiara_instrument_power_supply::Settings;
mod delay;
mod diagnostic;
mod limits;
mod long_time;
mod monitor;
mod program;
mod recorder;
mod sequence;
mod terminals;
mod trigger;
mod waveform;

fn circuit() -> Result<(Client, Value, Value), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    let sheet = &mut editor.sheet;
    sheet.place_pinned_with_value("R", Point::new(10, 17), definition("R").0, "100");
    let wire = sheet
        .draw_wire(Point::new(2, 17), Point::new(7, 17), WireKind::Wire)
        .ok_or("Missing resistor wire")?;
    sheet.draw_wire(Point::new(13, 17), Point::new(18, 17), WireKind::Wire);
    sheet.place_pinned_with_value("GND", Point::new(18, 17), definition("GND").0, "");
    let mut lead = voltage(wire);
    lead["number"] = json!(1);
    let owner = editor.interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let status = client.start(&owner, &json!({"type":"dc"}))?;
    Ok((client, status, json!([lead])))
}

fn add_supply(client: &Client, status: &Value, channels: &Value) -> Result<Value, String> {
    client.send(&json!({"type":"addSupply","target":target(status),"channels":channels,"settings":Settings::default()}))
}

fn control(
    client: &Client,
    status: &Value,
    instance: &Value,
    command: &Value,
) -> Result<Value, String> {
    client.send(
        &json!({"type":"supply","target":target(status),"instance":instance,"control":command}),
    )
}

fn acquire(client: &Client, status: &Value, instance: &Value) -> Result<Value, String> {
    client.send(&json!({"type":"acquire","target":target(status),"instance":instance}))
}

fn meters(client: &Client, status: &Value, channels: &Value) -> Result<Value, String> {
    let add = |current: &Value| {
        client.send(&json!({"type":"addMeter","target":target(current),"channels":channels,"settings":{"mode":"dcVolts"}}))
    };
    add(&add(status)?)
}

fn near(value: &Value, expected: f64) -> Result<(), String> {
    let actual = value.as_f64().ok_or("Missing DC reading")?;
    assert!((actual - expected).abs() < 1e-8, "{actual} vs {expected}");
    Ok(())
}

#[test]
fn ipc_load_crosses_cc_knee_with_two_independent_voltage_pairs() -> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    let sheet = &mut editor.sheet;
    for x in [10, 22] {
        sheet.place_pinned_with_value("R", Point::new(x, 17), definition("R").0, "100");
    }
    let mut connect = |a, b| -> Result<Value, String> {
        let wire = sheet
            .draw_wire(Point::new(a, 17), Point::new(b, 17), WireKind::Wire)
            .ok_or("Missing resistor wire")?;
        let mut channel = voltage(wire);
        channel["number"] = json!(1);
        Ok(channel)
    };
    let top = json!([connect(2, 7)?]);
    let mut midpoint = connect(13, 19)?;
    midpoint["port"]["leads"]
        .as_array_mut()
        .ok_or("Missing leads")?
        .reverse();
    sheet.draw_wire(Point::new(25, 17), Point::new(30, 17), WireKind::Wire);
    sheet.place_pinned_with_value("GND", Point::new(30, 17), definition("GND").0, "");
    let owner = editor.interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let ready = client.start(&owner, &json!({"type":"dc"}))?;
    let mut supply = Settings::default();
    supply.channels[0].current_limit = 0.1;
    let added = client.send(
        &json!({"type":"addSupply","target":target(&ready),"channels":top,"settings":supply}),
    )?;
    let source = &added["added"];
    let enabled = control(&client, &added, source, &json!({"all":true}))?;
    let mut settings = LoadSettings {
        mode: Mode::Cr,
        ohms: 100.0,
        ..LoadSettings::default()
    };
    let sink = client.send(
        &json!({"type":"addLoad","target":target(&enabled),"channels":top,"settings":settings}),
    )?;
    let id = &sink["added"];
    let on = client.send(
        &json!({"type":"load","target":target(&sink),"instance":id,"control":{"all":true}}),
    )?;
    let add_meter = |status: &Value, channels: &Value| {
        client.send(&json!({"type":"addMeter","target":target(status),"channels":channels,"settings":{"mode":"dcVolts"}}))
    };
    let full = add_meter(&on, &top)?;
    let reversed = add_meter(&full, &json!([midpoint]))?;
    let initial = acquire(&client, &reversed, source)?;
    let lower = (0.01_f64 + 1.0 / 10e6).recip();
    let ratio = lower / (100.0 + lower);
    let check = |frame: &Value, state: &str, volts: f64, negative: f64| -> Result<(), String> {
        let devices = &frame["status"]["devices"];
        assert_eq!(devices[0]["supply"]["readings"][0]["state"], state);
        near(&devices[2]["meter"]["reading"]["value"], volts)?;
        near(&devices[3]["meter"]["reading"]["value"], negative)
    };
    check(&initial, "cv", 5.0, -5.0 * ratio)?;
    let hold = |frame: &Value, hold: bool| {
        client.send(&json!({"type":"hold","target":target(frame),"instance":reversed["added"],"channel":1,"hold":hold}))
    };
    let frozen = hold(&initial, true)?;
    settings.ohms = 20.0;
    let heavy = client.send(&json!({"type":"load","target":target(&frozen),"instance":id,"control":{"settings":settings}}))?;
    let cc = acquire(&client, &heavy, id)?;
    let sag = 0.1 / (1.0 / 20.0 + 1.0 / 10e6 + 1.0 / (100.0 + lower));
    check(&cc, "cc", sag, -5.0 * ratio)?;
    let released = hold(&cc, false)?;
    // Both meters share the next slow conversion after releasing Hold.
    let resumed = acquire(&client, &released, source)?;
    assert_eq!(resumed["status"]["lastPs"], 800_000_000_000_u64);
    check(&resumed, "cc", sag, -sag * ratio)?;
    let off = client.send(
        &json!({"type":"load","target":target(&released),"instance":id,"control":{"all":false}}),
    )?;
    check(&acquire(&client, &off, source)?, "cv", 5.0, -5.0 * ratio)
}

#[test]
fn ipc_load_protection_observes_settled_supply_and_two_meters() -> Result<(), String> {
    let (client, start, channels) = circuit()?;
    let first = add_supply(&client, &start, &channels)?;
    let source = &first["added"];
    let mut settings = Settings::default();
    settings.channels[0].current_limit = 0.2;
    let limited = control(&client, &first, source, &json!({"settings":settings}))?;
    let on = control(&client, &limited, source, &json!({"all":true}))?;
    let load = LoadSettings {
        mode: Mode::Cr,
        ohms: 10.0,
        opp_watts: Some(1.0),
        ..LoadSettings::default()
    };
    let added = client.send(
        &json!({"type":"addLoad","target":target(&on),"channels":channels,"settings":load}),
    )?;
    let id = &added["added"];
    let pair = meters(&client, &added, &channels)?;
    let enable = |status: &Value| {
        client.send(
            &json!({"type":"load","target":target(status),"instance":id,"control":{"all":true}}),
        )
    };
    let settled = acquire(&client, &enable(&pair)?, id)?;
    let devices = &settled["status"]["devices"];
    let volts = 0.2 / (1.0 / 100.0 + 1.0 / 10.0 + 2.0 / 10e6);
    assert_eq!(devices[0]["supply"]["readings"][0]["state"], "cc");
    let input = &devices[1]["load"]["readings"][0];
    assert_eq!(input["state"], "cr");
    near(&input["watts"], volts * volts / 10.0)?;
    near(&input["amperes"], volts / 10.0)?;
    for index in 2..=3 {
        near(&devices[index]["meter"]["reading"]["value"], volts)?;
    }
    let cv = control(
        &client,
        &settled,
        source,
        &json!({"settings":Settings::default()}),
    )?;
    let tripped = acquire(&client, &cv, source)?;
    let after = &tripped["status"]["devices"];
    assert_eq!(after[1]["load"]["readings"][0]["trip"], "opp");
    near(
        &after[0]["supply"]["readings"][0]["amperes"],
        5.0 * (1.0 / 100.0 + 2.0 / 10e6),
    )?;
    assert!(enable(&tripped).is_err());
    let reset = client
        .send(&json!({"type":"load","target":target(&tripped),"instance":id,"control":"reset"}))?;
    assert_eq!(
        reset["status"]["devices"][1]["load"]["enabled"],
        json!([false])
    );
    Ok(())
}

#[test]
fn ipc_load_dynamic_steps_use_the_shared_clock_and_stop_on_disconnect() -> Result<(), String> {
    let (client, start, channels) = circuit()?;
    let first = add_supply(&client, &start, &channels)?;
    let on = control(&client, &first, &first["added"], &json!({"all":true}))?;
    let settings = LoadSettings {
        dynamic: true,
        amperes: 0.02,
        high_amperes: 0.04,
        ..LoadSettings::default()
    };
    let added = client.send(
        &json!({"type":"addLoad","target":target(&on),"channels":channels,"settings":settings}),
    )?;
    let id = &added["added"];
    let enabled=client.send(&json!({"type":"load","target":target(&added),"instance":id,"control":{"output":{"channel":1,"enabled":true}}}))?;
    let mut frame = acquire(&client, &enabled, id)?;
    near(
        &frame["status"]["devices"][1]["load"]["readings"][0]["amperes"],
        0.02,
    )?;
    for _ in 0..11 {
        frame = acquire(&client, &frame, &first["added"])?;
    }
    assert_eq!(frame["status"]["lastPs"], 1_100_000_000);
    near(
        &frame["status"]["devices"][1]["load"]["readings"][0]["amperes"],
        0.04,
    )?;
    let open = client
        .send(&json!({"type":"update","target":target(&frame),"instance":id,"channels":[]}))?;
    assert_eq!(open["status"]["devices"][1]["load"]["enabled"][0], false);
    let unloaded = acquire(&client, &open, &first["added"])?;
    near(
        &unloaded["status"]["devices"][0]["supply"]["readings"][0]["amperes"],
        5.0 / 100.0,
    )
}

#[test]
fn ipc_supply_serves_two_meters_regulates_and_trips_before_publish() -> Result<(), String> {
    let (client, start, channels) = circuit()?;
    let added = add_supply(&client, &start, &channels)?;
    let id = &added["added"];
    let pair = meters(&client, &added, &channels)?;
    let enable = json!({"output":{"channel":1,"enabled":true}});
    let on = control(&client, &pair, id, &enable)?;
    assert!(control(&client, &pair, id, &enable).is_err());
    let live = acquire(&client, &on, id)?;
    let panels = &live["status"]["devices"];
    let source = &panels[0]["supply"]["readings"][0];
    assert_eq!(source["state"], "cv");
    let conductance = 1.0 / 100.0 + 2.0 / 10e6;
    near(&source["amperes"], 5.0 * conductance)?;
    for index in 1..=2 {
        near(&panels[index]["meter"]["reading"]["value"], 5.0)?;
    }
    let mut settings = Settings::default();
    settings.channels[0].current_limit = 0.02;
    let limit = control(&client, &live, id, &json!({"settings":settings}))?;
    let settled = acquire(&client, &limit, &panels[1]["instance"])?;
    // The static solver jumps directly to the slow meter's 400 ms trigger.
    assert_eq!(settled["status"]["lastPs"], 400_000_000_000_u64);
    let output = &settled["status"]["devices"];
    assert_eq!(output[0]["supply"]["readings"][0]["state"], "cc");
    for index in 1..=2 {
        near(
            &output[index]["meter"]["reading"]["value"],
            0.02 / conductance,
        )?;
    }
    settings.channels[0].ocp_amperes = Some(0.01);
    let protection = control(&client, &settled, id, &json!({"settings":settings}))?;
    let tripped = acquire(&client, &protection, id)?;
    let after = &tripped["status"]["devices"];
    assert_eq!(after[0]["supply"]["readings"][0]["trip"], "ocp");
    assert_eq!(after[0]["supply"]["enabled"][0], false);
    near(&after[1]["meter"]["reading"]["value"], 0.0)?;
    assert!(control(&client, &tripped, id, &enable).is_err());
    let cleared = control(&client, &tripped, id, &json!("reset"))?;
    let restarted = control(&client, &cleared, id, &enable)?;
    let open = client
        .send(&json!({"type":"update","target":target(&restarted),"instance":id,"channels":[]}))?;
    assert_eq!(open["status"]["devices"][0]["supply"]["enabled"][0], false);
    Ok(())
}

#[test]
fn ipc_supply_conflict_preserves_last_clock_and_reading() -> Result<(), String> {
    let (client, start, channels) = circuit()?;
    let first = add_supply(&client, &start, &channels)?;
    let on = control(&client, &first, &first["added"], &json!({"all":true}))?;
    let live = acquire(&client, &on, &first["added"])?;
    let second = add_supply(&client, &live, &channels)?;
    let id = &second["added"];
    let both = control(&client, &second, id, &json!({"all":true}))?;
    assert!(acquire(&client, &both, id).is_err());
    let off = control(&client, &both, id, &json!({"all":false}))?;
    assert_eq!(off["status"]["lastPs"], live["status"]["lastPs"]);
    assert_eq!(off["status"]["devices"][0], live["status"]["devices"][0]);
    let again = acquire(&client, &off, &first["added"])?;
    assert_eq!(again["status"]["lastPs"], 1_000_000_000);
    Ok(())
}
