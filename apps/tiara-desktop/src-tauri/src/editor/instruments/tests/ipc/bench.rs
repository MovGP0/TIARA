use super::*;

fn start(mut workspace: Workspace, mode: &str) -> Result<(Client, Value), String> {
    let owner = workspace.active_mut().interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let status = client.start(&owner, &json!({"type":mode}))?;
    Ok((client, status))
}

fn add(client: &Client, status: &Value, channels: &Value, mode: &str) -> Result<Value, String> {
    client.send(&json!({"type":"addMeter","target":target(status),"settings":{"mode":mode},"channels":channels}))
}

fn acquire(client: &Client, status: &Value, instance: &Value) -> Result<Value, String> {
    client.send(&json!({"type":"acquire","target":target(status),"instance":instance}))
}

fn reading(status: &Value, index: usize) -> &Value {
    &status["status"]["devices"][index]["meter"]["reading"]
}

fn near(reading: &Value, unit: &str, expected: f64) -> Result<(), String> {
    assert_eq!(reading["type"], "value");
    assert_eq!(reading["unit"], unit);
    let actual = reading["value"]
        .as_f64()
        .ok_or("Missing multimeter value")?;
    assert!((actual - expected).abs() < 1e-8, "{actual} vs {expected}");
    Ok(())
}

#[test]
fn ipc_ideal_bench_input_observes_only_the_other_meters_load() -> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    let mut terminal = voltage(output(workspace.active_mut())?);
    terminal["number"] = json!(1);
    let (client, initial) = start(workspace, "waveform")?;
    let ideal = client.send(&json!({"type":"addMeter","target":target(&initial),
        "settings":{"mode":"dcVolts","ideal":true},"channels":[terminal]}))?;
    let first = acquire(&client, &ideal, &ideal["added"])?;
    near(reading(&first, 0), "V", 5.)?;
    let loaded = add(&client, &first, &json!([terminal]), "dcVolts")?;
    let pair = acquire(&client, &loaded, &ideal["added"])?;
    let parallel = (0.001_f64 + 1. / 10e6).recip();
    let expected = 10. * parallel / (1000. + parallel);
    near(reading(&pair, 0), "V", expected)?;
    near(reading(&pair, 1), "V", expected)
}

#[test]
fn ipc_multimeter_shares_voltage_loading_and_holds_independently() -> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    let mut terminal = voltage(output(workspace.active_mut())?);
    terminal["number"] = json!(1);
    let (client, initial) = start(workspace, "waveform")?;
    let first = add(&client, &initial, &json!([terminal]), "dcVolts")?;
    terminal["port"]["leads"]
        .as_array_mut()
        .ok_or("Missing leads")?
        .reverse();
    let second = add(&client, &first, &json!([terminal]), "dcVolts")?;
    let id = &first["added"];
    let pair = acquire(&client, &second, id)?;
    let load = (0.001_f64 + 2.0 / 10e6).recip();
    let expected = 10.0 * load / (1000.0 + load);
    near(reading(&pair, 0), "V", expected)?;
    near(reading(&pair, 1), "V", -expected)?;
    let hold = client.send(
        &json!({"type":"hold","target":target(&pair),"instance":id,"channel":1,"hold":true}),
    )?;
    assert_eq!(hold["status"]["devices"][0]["meter"]["held"], true);
    assert!(acquire(&client, &hold, id).is_err());
    let open=client.send(&json!({"type":"meter","target":target(&hold),"instance":second["added"],"channels":[],"settings":{"mode":"dcVolts"}}))?;
    assert_eq!(reading(&open, 1)["type"], "open");
    near(reading(&open, 0), "V", expected)?;
    let released = client.send(
        &json!({"type":"hold","target":target(&open),"instance":id,"channel":1,"hold":false}),
    )?;
    assert!(acquire(&client, &pair, id).is_err());
    let single = acquire(&client, &released, id)?;
    let load = (0.001_f64 + 1.0 / 10e6).recip();
    near(reading(&single, 0), "V", 10.0 * load / (1000.0 + load))
}

#[test]
fn ipc_multimeter_dc_current_and_ac_rms_on_a_series_meter() -> Result<(), String> {
    let (mut workspace, _, meter) = super::quick::divider("SIN(4 3 1k)", true);
    let wire = workspace
        .active_mut()
        .sheet
        .document()
        .wires()
        .iter()
        .find(|w| w.from == Point::new(33, 17))
        .map(|w| w.id)
        .ok_or("Missing divider wire")?;
    let mut probe = voltage(wire);
    probe["number"] = json!(1);
    let (client, initial) = start(workspace, "waveform")?;
    let branch = json!([{"number":1,"port":{"type":"current","meter":meter}}]);
    assert!(add(&client, &initial, &branch, "dcVolts").is_err());
    assert!(add(&client, &initial, &json!([probe]), "acAmperes").is_err());
    let first = add(&client, &initial, &branch, "dcAmperes")?;
    let id = &first["added"];
    let second = add(&client, &first, &json!([probe]), "acVolts")?;
    let pair = acquire(&client, &second, id)?;
    let load = (0.001_f64 + 1.0 / 1e6).recip();
    let rms = 3.0 / std::f64::consts::SQRT_2 / (1000.0 + load);
    near(reading(&pair, 0), "A", -4.0 / (1000.0 + load))?;
    near(reading(&pair, 1), "V", rms * load)?;
    let updated=client.send(&json!({"type":"meter","target":target(&pair),"instance":id,"channels":branch,"settings":{"mode":"acAmperes"}}))?;
    near(reading(&acquire(&client, &updated, id)?, 0), "A", rms)
}

#[test]
fn ipc_multimeter_resistance_requires_an_isolated_unpowered_port() -> Result<(), String> {
    let (editor, [_, _, wire]) = super::super::impedance::network()?;
    let mut workspace = Workspace::default();
    *workspace.active_mut() = editor;
    let (client, initial) = start(workspace, "impedance")?;
    let mut probe = voltage(wire);
    probe["number"] = json!(1);
    let channels = json!([probe]);
    let first = add(&client, &initial, &channels, "resistance")?;
    let sample = acquire(&client, &first, &first["added"])?;
    near(reading(&sample, 0), "Ω", 2000.0)?;
    let second = add(&client, &sample, &channels, "resistance")?;
    assert!(acquire(&client, &second, &second["added"]).is_err_and(|e| e.contains("interference")));
    let mut powered = Workspace::default();
    powered.new_document(true);
    let mut terminal = voltage(output(powered.active_mut())?);
    terminal["number"] = json!(1);
    let (active, ready) = start(powered, "impedance")?;
    let meter = add(&active, &ready, &json!([terminal]), "resistance")?;
    assert!(acquire(&active, &meter, &meter["added"]).is_err());
    Ok(())
}
