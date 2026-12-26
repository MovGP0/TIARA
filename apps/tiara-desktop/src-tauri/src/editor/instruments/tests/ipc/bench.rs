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
fn ipc_multimeter_high_impedance_changes_the_circuit_until_disconnect() -> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    let mut terminal = voltage(output(workspace.active_mut())?);
    terminal["number"] = json!(1);
    let (client, initial) = start(workspace, "waveform")?;
    let observer = client.send(&json!({"type":"addMeter","target":target(&initial),
        "settings":{"mode":"dcVolts","ideal":true},"channels":[terminal]}))?;
    let high = json!({"mode":"dcVolts","dcHighRange":"2V"});
    let meter = client.send(&json!({"type":"addMeter","target":target(&observer),
        "settings":high,"channels":[terminal]}))?;
    let first = acquire(&client, &meter, &observer["added"])?;
    let loaded = |ohms: f64| 5.0 * ohms / (500.0 + ohms);
    near(reading(&first, 0), "V", loaded(20e9))?;
    near(reading(&first, 1), "V", loaded(20e9))?;
    let upper = client.send(&json!({"type":"meter","target":target(&first),
        "instance":meter["added"],"channels":[terminal],
        "settings":{"mode":"dcVolts","dcHighRange":"20V"}}))?;
    let second = acquire(&client, &upper, &observer["added"])?;
    near(reading(&second, 0), "V", loaded(10e6))?;
    let open = client.send(&json!({"type":"meter","target":target(&second),
        "instance":meter["added"],"settings":high,"channels":[]}))?;
    let last = acquire(&client, &open, &observer["added"])?;
    assert_eq!(reading(&last, 1)["type"], "open");
    near(reading(&last, 0), "V", 5.0)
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

#[test]
fn ipc_multimeter_characteristics_are_signed_and_isolated_from_live_acquisition()
-> Result<(), String> {
    let client = Client::new(Workspace::default(), ComponentLibrary::at(None))?;
    let run = |request: &Value| {
        client.invoke("multimeter_characteristics", json!({ "request": request }))
    };
    let mut request = json!({
        "device":"diode","mode":"diode","startV":0.0,"stopV":0.6,"points":31,
        "temperaturesC":[27.0,65.0],"biases":[],"saturationA":1e-14,"emission":1.0,"beta":100.0
    });
    let curves = run(&request)?;
    let currents = curves
        .as_array()
        .ok_or("Missing curves")?
        .iter()
        .map(|curve| {
            curve["samples"][30][1]
                .as_f64()
                .ok_or("Missing forward current")
        })
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(currents.len(), 2);
    assert!(currents[1] > currents[0] && currents[0] > 0.0);
    request["device"] = json!("pnp");
    request["mode"] = json!("output");
    request["biases"] = json!([-1e-5, -2e-5]);
    request["stopV"] = json!(-5.0);
    request["betaExponent"] = json!(1.5);
    request["earlyV"] = json!(100.0);
    let family = run(&request)?;
    assert_eq!(family.as_array().map(Vec::len), Some(4));
    assert_eq!(family[0]["samples"][30][0], -5.0);
    assert!(
        family[0]["samples"][30][1]
            .as_f64()
            .is_some_and(|ic| ic < 0.0)
    );
    request["points"] = json!(502);
    assert!(run(&request).is_err());
    Ok(())
}

#[test]
fn ipc_multimeter_counts_samples_once_and_pauses_each_register_separately() -> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    let mut terminal = voltage(output(workspace.active_mut())?);
    terminal["number"] = json!(1);
    let (client, initial) = start(workspace, "waveform")?;
    let first = add(&client, &initial, &json!([terminal]), "dcVolts")?;
    let second = add(&client, &first, &json!([terminal]), "dcVolts")?;
    let id = &first["added"];
    let command = |current: &Value, control: &str| {
        client.send(&json!({
            "type":"meterStatistics","target":target(current),"instance":id,"control":control
        }))
    };
    let counts = |current: &Value, a: u32, b: u32| {
        let devices = &current["status"]["devices"];
        assert_eq!(devices[0]["meter"]["statistics"]["count"], a);
        assert_eq!(devices[1]["meter"]["statistics"]["count"], b);
    };
    let one = acquire(&client, &second, id)?;
    counts(&one, 1, 1);
    let paused = command(&one, "pause")?;
    counts(&paused, 1, 1);
    assert!(command(&one, "clear").is_err());
    let two = acquire(&client, &paused, id)?;
    counts(&two, 1, 2);
    let clear = command(&two, "clear")?;
    counts(&clear, 0, 2);
    let resume = command(&clear, "resume")?;
    let three = acquire(&client, &resume, id)?;
    counts(&three, 1, 3);
    Ok(())
}

#[test]
fn ipc_multimeter_continuity_verdict_and_stable_dc_load() -> Result<(), String> {
    let (editor, [_, _, wire]) = super::super::impedance::network()?;
    let mut workspace = Workspace::default();
    *workspace.active_mut() = editor;
    let (client, initial) = start(workspace, "impedance")?;
    let mut probe = voltage(wire);
    probe["number"] = json!(1);
    let bind = |limit| {
        client.send(&json!({"type":"addMeter","target":target(&initial),
        "settings":{"mode":"continuity","continuityOhms":limit},"channels":[probe]}))
    };
    assert!(bind(2001).is_err());
    let bound = bind(2000)?;
    let result = acquire(&client, &bound, &bound["added"])?;
    near(reading(&result, 0), "Ω", 2000.)?;
    let verdict = &result["status"]["devices"][0]["meter"]["continuity"];
    assert_eq!(verdict["connected"], true);
    let volts = verdict["testVolts"]
        .as_f64()
        .ok_or("Missing test voltage")?;
    assert!((volts - 2.).abs() < 1e-10);

    let mut powered = Workspace::default();
    powered.new_document(true);
    let mut terminal = voltage(output(powered.active_mut())?);
    terminal["number"] = json!(1);
    let (active, ready) = start(powered, "impedance")?;
    let meter = add(&active, &ready, &json!([terminal]), "continuity")?;
    assert!(acquire(&active, &meter, &meter["added"]).is_err());
    let mut divider = Workspace::default();
    divider.new_document(true);
    terminal = voltage(output(divider.active_mut())?);
    terminal["number"] = json!(1);
    let (live, status) = start(divider, "waveform")?;
    let armed = live.send(&json!({"type":"addMeter","target":target(&status),
        "settings":{"mode":"dcVolts","ideal":true,"readingHold":"0.1%"},"channels":[terminal]}))?;
    let mut last = armed.clone();
    for index in 1..=4 {
        last = acquire(&live, &last, &armed["added"])?;
        near(reading(&last, 0), "V", 5. * 10e6 / (10e6 + 500.))?;
        assert_eq!(last["status"]["devices"][0]["meter"]["held"], index == 4);
    }
    let released = live.send(&json!({"type":"hold","target":target(&last),
        "instance":armed["added"],"channel":1,"hold":false}))?;
    assert_eq!(released["status"]["devices"][0]["meter"]["held"], false);
    Ok(())
}

#[test]
fn ipc_multimeter_placed_kelvin_taps_dut_through_virtual_labels() -> Result<(), String> {
    use tiara_circuit::schematic_document::{Pin, WireKind, virtual_connections::ConnectionEnd};
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    let added = editor.edit(crate::editor::Edit::Place {
        kind: "Multimeter".to_owned(),
        at: Point::new(30, 8),
    })?;
    let meter = added.parts.last().ok_or("Missing bench meter")?;
    for (y, ohms) in [(0, "0.1"), (8, "1"), (16, "0.1")] {
        editor.sheet.place_pinned_with_value(
            "R",
            Point::new(0, y),
            vec![
                Pin::new("1", Point::default()),
                Pin::new("2", Point::new(0, 8)),
            ],
            ohms,
        );
    }
    editor.sheet.place_pinned(
        "GND",
        Point::new(4, 24),
        vec![Pin::new("1", Point::default())],
    );
    for (y, pin) in [(0, "+"), (8, "S+"), (16, "S-"), (24, "-")] {
        let id = editor
            .sheet
            .draw_wire(Point::new(0, y), Point::new(4, y), WireKind::Wire)
            .ok_or("Missing wire")?;
        editor.sheet.set_virtual_label(
            ConnectionEnd { id, pin: None },
            &format!("{}:{pin}", meter.label),
        )?;
    }
    let probe = |number: u16, hi: &str, lo: &str| {
        let pin = |name: &str| json!({"type":"pin","value":{"part":meter.id,"name":name}});
        json!({"number":number,"port":{"type":"voltage","leads":[pin(hi),pin(lo)]}})
    };
    let force = probe(1, "+", "-");
    let sense = probe(2, "S+", "S-");
    let (client, initial) = start(workspace, "impedance")?;
    assert!(add(&client, &initial, &json!([force]), "kelvin").is_err_and(|e| e.contains("sense")));
    let first = add(&client, &initial, &json!([force]), "resistance")?;
    let sample = acquire(&client, &first, &first["added"])?;
    near(reading(&sample, 0), "Ω", 2.0_f64.mul_add(0.1, 1.0))?;
    let bound = client.send(
        &json!({"type":"meter","target":target(&sample),"instance":first["added"],
        "settings":{"mode":"kelvin"},"channels":[force,sense]}),
    )?;
    let reading4 = acquire(&client, &bound, &first["added"])?;
    near(reading(&reading4, 0), "Ω", 1.0)
}

#[test]
fn ipc_multimeter_capacitance_shares_only_independent_test_ports() -> Result<(), String> {
    let (editor, [c, _, r]) = super::super::impedance::network()?;
    let mut workspace = Workspace::default();
    *workspace.active_mut() = editor;
    let (client, initial) = start(workspace, "impedance")?;
    let mut cap = voltage(c);
    cap["number"] = json!(1);
    let mut resistor = voltage(r);
    resistor["number"] = json!(1);
    let first = add(&client, &initial, &json!([cap]), "capacitance")?;
    let second = add(&client, &first, &json!([resistor]), "resistance")?;
    let sample = acquire(&client, &second, &first["added"])?;
    let measured = reading(&sample, 0);
    assert_eq!(measured["unit"], "F");
    assert!((measured["value"].as_f64().ok_or("Missing capacitance")? - 10e-9).abs() < 1e-18);
    near(reading(&sample, 1), "Ω", 2000.)?;
    let changed = client.send(
        &json!({"type":"meter","target":target(&sample),"instance":first["added"],
        "settings":{"mode":"resistance"},"channels":[cap]}),
    )?;
    let dc = acquire(&client, &changed, &first["added"])?;
    assert_eq!(reading(&dc, 0)["type"], "open");
    Ok(())
}

#[test]
fn ipc_multimeter_counts_input_periods_across_acquisitions() -> Result<(), String> {
    let (mut workspace, _, _) = super::quick::divider("SIN(4 3 1k)", true);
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
    let hz = add(&client, &initial, &json!([probe]), "frequency")?;
    let period = add(&client, &hz, &json!([probe]), "period")?;
    let initial = acquire(&client, &period, &hz["added"])?;
    assert_eq!(reading(&initial, 0)["type"], "waiting");
    let second = acquire(&client, &initial, &hz["added"])?;
    let third = acquire(&client, &second, &hz["added"])?;
    near(reading(&third, 0), "Hz", 1000.)?;
    near(reading(&third, 1), "s", 1.0 / 1000.0)
}

#[test]
fn ipc_multimeter_bursts_alternate_on_one_load_without_stopping_the_other_meter()
-> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    let mut terminal = voltage(output(workspace.active_mut())?);
    terminal["number"] = json!(1);
    let (client, initial) = start(workspace, "waveform")?;
    let settings = json!({"mode":"dcVolts","acFilter":true,"secondary":"acVolts",
        "trigger":{"speed":"fast","intervalMs":8,"count":2}});
    let single = client.send(&json!({"type":"addMeter","target":target(&initial),
        "settings":settings,"channels":[terminal]}))?;
    let id = &single["added"];
    assert!(acquire(&client, &single, id).is_err());
    let other = client.send(&json!({"type":"addMeter","target":target(&single),
        "settings":{"mode":"dcVolts","ideal":true,"trigger":{"speed":"fast","intervalMs":8}},"channels":[terminal]}))?;
    let trigger = |current: &Value, arm| {
        client.send(&json!({"type":"meterTrigger",
        "target":target(current),"instance":id,"arm":arm}))
    };
    let armed = trigger(&other, true)?;
    assert!(trigger(&other, false).is_err());
    let first = acquire(&client, &armed, id)?;
    let value = 5. * 10e6 / (500. + 10e6);
    near(reading(&first, 0), "V", value)?;
    near(reading(&first, 1), "V", value)?;
    let panel = &first["status"]["devices"][0]["meter"];
    assert_eq!(panel["secondary"]["type"], "waiting");
    assert_eq!(panel["settings"]["acFilter"], true);
    let second = acquire(&client, &first, id)?;
    let meter = &second["status"]["devices"][0]["meter"];
    near(&meter["secondary"], "V", 0.)?;
    assert_eq!(meter["schedule"]["completed"], 2);
    assert_eq!(meter["schedule"]["armed"], false);
    assert_eq!(meter["statistics"]["count"], 1);
    assert!(acquire(&client, &second, id).is_err());
    let next = acquire(&client, &second, &other["added"])?;
    assert_eq!(next["status"]["devices"][0]["meter"], *meter);
    assert_eq!(
        next["status"]["devices"][1]["meter"]["statistics"]["count"],
        3
    );
    let rearmed = trigger(&next, true)?;
    let cancelled = trigger(&rearmed, false)?;
    assert!(acquire(&client, &cancelled, id).is_err());
    assert_eq!(
        cancelled["status"]["devices"][0]["meter"]["schedule"]["completed"],
        0
    );
    Ok(())
}

#[test]
fn ipc_multimeter_disabling_the_secondary_preserves_the_primary_and_rebinding_clears_it()
-> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    let mut terminal = voltage(output(workspace.active_mut())?);
    terminal["number"] = json!(1);
    let (client, initial) = start(workspace, "waveform")?;
    let pair = client.send(&json!({"type":"addMeter","target":target(&initial),
        "settings":{"mode":"dcVolts","secondary":"dcVolts","acFilter":true},"channels":[terminal]}))?;
    let first = acquire(&client, &pair, &pair["added"])?;
    assert_eq!(
        &first["status"]["devices"][0]["meter"]["secondary"],
        reading(&first, 0)
    );
    let rebind = |status: &Value, probe: &Value| {
        client.send(&json!({"type":"meter","instance":pair["added"],
        "target":target(status),"settings":{"mode":"dcVolts","acFilter":true},"channels":[probe]}))
    };
    let primary = rebind(&first, &terminal)?;
    assert_eq!(reading(&first, 0), reading(&primary, 0));
    assert!(primary["status"]["devices"][0]["meter"]["secondary"].is_null());
    terminal["port"]["leads"]
        .as_array_mut()
        .ok_or("Missing leads")?
        .reverse();
    let reverse = rebind(&primary, &terminal)?;
    assert_eq!(reading(&reverse, 0)["type"], "waiting");
    let last = acquire(&client, &reverse, &pair["added"])?;
    near(reading(&last, 0), "V", -5. * 10e6 / (500. + 10e6))
}

#[test]
fn ipc_multimeter_diode_drive_is_polarized_and_never_part_of_the_sheet() -> Result<(), String> {
    use tiara_circuit::schematic_document::{Pin, WireKind};
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let sheet = &mut workspace.active_mut().sheet;
    let a = Point::new(8, 10);
    let k = Point::new(14, 10);
    sheet.place_pinned_with_value(
        "D",
        Point::default(),
        vec![Pin::new("A", a), Pin::new("K", k)],
        "D",
    );
    sheet.place_pinned("GND", k, vec![Pin::new("1", Point::default())]);
    sheet.draw_wire(k, k.moved(3, 0), WireKind::Wire);
    let anode = sheet
        .draw_wire(a, a.moved(-3, 0), WireKind::Wire)
        .ok_or("Missing anode wire")?;
    let (client, initial) = start(workspace, "impedance")?;
    let mut terminal = voltage(anode);
    terminal["number"] = json!(1);
    let first = add(&client, &initial, &json!([terminal]), "diode")?;
    let id = &first["added"];
    let result = acquire(&client, &first, id)?;
    let forward = reading(&result, 0);
    assert_eq!(forward["unit"], "V");
    let volts = forward["value"].as_f64().ok_or("Missing drop")?;
    assert!((tiara_simulation::dc_solver::diode::current(volts) - 1e-3).abs() < 1e-9);
    let rebind = |status: &Value, channels: Value| {
        client.send(&json!({
        "type":"meter","instance":id,"target":target(status),"settings":{"mode":"diode"},"channels":channels
    }))
    };
    let leads = terminal["port"]["leads"]
        .as_array_mut()
        .ok_or("Missing leads")?;
    leads.reverse();
    let reverse = rebind(&result, json!([terminal]))?;
    let result = acquire(&client, &reverse, id)?;
    assert_eq!(reading(&result, 0)["type"], "open");
    terminal["port"]["leads"][1] = json!({"type":"ground"});
    let short = rebind(&result, json!([terminal]))?;
    let result = acquire(&client, &short, id)?;
    near(reading(&result, 0), "V", 0.)?;
    let removed = rebind(&result, json!([]))?;
    assert!(acquire(&client, &removed, id).is_err());
    assert_eq!(reading(&removed, 0)["type"], "open");
    let mut powered = Workspace::default();
    powered.new_document(true);
    let mut probe = voltage(output(powered.active_mut())?);
    probe["number"] = json!(1);
    let (other, initial) = start(powered, "impedance")?;
    let attached = add(&other, &initial, &json!([probe]), "diode")?;
    assert!(acquire(&other, &attached, &attached["added"]).is_err_and(|e| e.contains("unpowered")));
    Ok(())
}

#[test]
fn ipc_multimeter_voltage_and_current_pair_is_one_shared_voltage_load() -> Result<(), String> {
    let (mut workspace, _, meter) = super::quick::divider("SIN(4 3 1k)", true);
    let wire = workspace
        .active_mut()
        .sheet
        .document()
        .wires()
        .iter()
        .find(|w| w.from == Point::new(33, 17))
        .map(|w| w.id)
        .ok_or("Missing wire")?;
    let mut probe = voltage(wire);
    probe["number"] = json!(2);
    let (client, initial) = start(workspace, "waveform")?;
    let both = json!([{"number":1,"port":{"type":"current","meter":meter}},probe]);
    let first = client.send(
        &json!({"type":"addMeter","target":target(&initial),"channels":both,
        "settings":{"mode":"dcAmperes","secondary":"acVolts"}}),
    )?;
    let dc = acquire(&client, &first, &first["added"])?;
    let ac = acquire(&client, &dc, &first["added"])?;
    let load = (0.001_f64 + 1.0 / 1e6).recip();
    near(reading(&ac, 0), "A", -4.0 / (1000.0 + load))?;
    near(
        &ac["status"]["devices"][0]["meter"]["secondary"],
        "V",
        3.0 / std::f64::consts::SQRT_2 * load / (1000.0 + load),
    )
}
