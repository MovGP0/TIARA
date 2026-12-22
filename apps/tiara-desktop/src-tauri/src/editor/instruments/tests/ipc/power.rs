use super::*;
use crate::editor::definition;
use tiara_circuit::schematic_document::WireKind;
use tiara_instrument_power_supply::Settings;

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
    assert_eq!(settled["status"]["lastPs"], 1_000_000_000);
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
