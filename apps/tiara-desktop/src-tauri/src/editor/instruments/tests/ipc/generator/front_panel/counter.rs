use super::*;

// Loop the first loaded output into the left-hand pair of the second
// generator via virtual wire labels, leaving both its outputs disabled.
fn bench() -> Result<(Client, Value, Value, Value), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    let outputs = place_generator(editor, 0)?;
    let mut receiver = place_generator(editor, 80)?;
    let part = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|p| p.kind == "FunctionGenerator" && p.at.x == 110)
        .ok_or("Missing second generator")?;
    let label = part.label.clone();
    let part_id = receiver[0]["port"]["leads"][0]["value"]["part"].clone();
    let mut leads = Vec::new();
    for (x, name) in [(7, "CNT+"), (13, "CNT-")] {
        let id = editor
            .sheet
            .draw_wire(Point::new(x, 10), Point::new(x, 15), WireKind::Wire)
            .ok_or("Missing counter branch")?;
        editor
            .sheet
            .set_virtual_label(ConnectionEnd { id, pin: None }, &format!("{label}:{name}"))?;
        leads.push(json!({"type":"pin","value":{"part":part_id,"name":name}}));
    }
    receiver
        .as_array_mut()
        .ok_or("Missing receiver ports")?
        .push(json!({"number":3,"port":{"type":"voltage","leads":leads}}));
    let owner = editor.interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(&owner, &json!({"type":"waveform"}))?;
    let mut settings = Settings::default();
    let ch = &mut settings.channels[0];
    ch.shape = Shape::Square;
    ch.load_ohms = Some(50.);
    ch.frequency_hz = 4000.;
    ch.amplitude_vpp = 2.;
    ch.duty_percent = 25.;
    let source = add(&client, &start, &outputs, &settings)?;
    let live = control(&client, &source, &source["added"], &enable(1))?;
    let added = add(&client, &live, &receiver, &Settings::default())?;
    let configured = control(
        &client,
        &added,
        &added["added"],
        &json!({"counterSettings":{
            "coupling":"dc", "gateSeconds":0.001, "statistics":true
        }}),
    )?;
    Ok((client, configured, outputs, receiver))
}

fn counter(status: &Value) -> &Value {
    &status["status"]["devices"][1]["generator"]["counter"]
}

fn receive(client: &Client, status: &Value, action: &str) -> Result<Value, String> {
    let id = &status["status"]["devices"][1]["instance"];
    control(client, status, id, &json!({"counter":action}))
}

#[test]
fn ipc_generator_counter_measures_a_separate_placed_source() -> Result<(), String> {
    let (client, start, _, inputs) = bench()?;
    assert_eq!(generator(&start)["counter"]["connected"], false);
    assert_eq!(counter(&start)["connected"], true);
    let id = &start["status"]["devices"][1]["instance"];
    let acquire = |status: &Value| {
        client.send(&json!({"type":"acquire","target":target(status),"instance":id}))
    };
    assert!(acquire(&start).is_err());
    let single = receive(&client, &start, "single")?;
    let held = acquire(&single)?;
    assert_eq!(counter(&held)["state"], "stop");
    assert_eq!(counter(&held)["atPs"], 1_000_000_000);
    let reading = &counter(&held)["reading"];
    near(&reading["frequencyHz"], 4000.)?;
    near(&reading["periodSeconds"], 1. / 4000.)?;
    near(&reading["dutyPercent"], 25.)?;
    near(&reading["positiveSeconds"], 0.25 / 4000.)?;
    near(&reading["negativeSeconds"], 0.75 / 4000.)?;
    let running = receive(&client, &held, "run")?;
    let live = acquire(&running)?;
    let stopped = receive(&client, &live, "stop")?;
    assert_eq!(counter(&stopped)["statistics"]["count"], 2);
    near(&counter(&stopped)["statistics"]["mean"], 4000.)?;
    let clear = receive(&client, &stopped, "clear")?;
    assert!(counter(&clear)["statistics"].is_null());
    assert_eq!(counter(&clear)["reading"], *reading);
    let update = client.send(
        &json!({"type":"update","target":target(&clear),"instance":id,
        "channels":[inputs[0], inputs[1]]}),
    )?;
    assert_eq!(counter(&update)["state"], "off");
    assert_eq!(counter(&update)["connected"], false);
    assert!(counter(&update)["reading"].is_null());
    assert!(receive(&client, &update, "run").is_err());
    assert_eq!(generator(&update)["enabled"], json!([true, false]));
    assert_eq!(
        update["status"]["devices"][1]["generator"]["enabled"],
        json!([false, false])
    );
    Ok(())
}

#[test]
fn ipc_generator_counter_does_not_load_the_measured_output() -> Result<(), String> {
    let (client, start, outputs, _) = bench()?;
    let running = receive(&client, &start, "run")?;
    let volts = measure(&client, &running, &outputs, &[25_000_000, 125_000_000])?;
    for (value, expected) in volts.iter().zip([1., -1.]) {
        assert!((value[0] - expected).abs() < 1e-10, "{value:?}");
        assert!(value[1].abs() < 1e-10);
    }
    Ok(())
}
