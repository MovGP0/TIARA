use super::*;
use crate::editor::definition;
use tiara_circuit::schematic_document::WireKind;

pub(super) fn divider(source: &str, reversed: bool) -> (Workspace, Id, Id) {
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let sheet = &mut workspace.active_mut().sheet;
    let mut place = |kind, x, y, value: &str| {
        sheet.place_pinned_with_value(kind, Point::new(x, y), definition(kind).0, value)
    };
    place("V", 10, 20, source);
    place("R", 30, 17, "1k");
    place("R", 40, 17, "1k");
    place("GND", 50, 23, "");
    let v = place("Voltmeter", 30, 10, "");
    let a = place("Ammeter", 20, 17, "");
    let (a1, a2, v1, v2) = if reversed {
        (23, 17, 33, 27)
    } else {
        (17, 23, 27, 33)
    };
    for ((x, y), (x2, y2)) in [
        ((10, 17), (a1, 17)),
        ((a2, 17), (27, 17)),
        ((33, 17), (37, 17)),
        ((43, 17), (50, 23)),
        ((10, 23), (50, 23)),
        ((v1, 10), (27, 17)),
        ((v2, 10), (33, 17)),
    ] {
        sheet.draw_wire(Point::new(x, y), Point::new(x2, y2), WireKind::Wire);
    }
    (workspace, v, a)
}

fn channel(kind: &str, id: Id, mode: &str) -> Value {
    json!({"number":0,"port":{"type":kind,"meter":id,"settings":{"mode":mode}}})
}

#[test]
fn ipc_quick_total_rms_and_hertz_respect_the_original_branch_and_probe() -> Result<(), String> {
    for (signal, crosses) in [("SIN(6 8 50)", true), ("SIN(10 8 50)", false)] {
        let (mut workspace, v, a) = divider(signal, true);
        let owner = workspace.active_mut().interactive_owner();
        let client = Client::new(workspace, ComponentLibrary::at(None))?;
        let start = client.start(&owner, &json!({"type":"quick"}))?;
        let amp = add(&client, &start, &channel("schematicAmmeter", a, "totalRms"))?;
        let volt = add(
            &client,
            &amp,
            &channel("schematicVoltmeter", v, "frequency"),
        )?;
        let bias = if crosses { 6_f64 } else { 10_f64 };
        let parallel = (0.001 + 5_000_000_f64.recip()).recip();
        let total = bias.hypot(8. / std::f64::consts::SQRT_2) / (1000. + parallel);
        close_to(&measure(&client, &volt)?[0]["reading"]["amperes"], total)?;
        close_to(&measure(&client, &volt)?[1]["reading"]["hertz"], 50.)?;
        let changed = client.send(&json!({"type":"update","target":target(&volt),
            "instance":amp["added"],"channels":[channel("schematicAmmeter",a,"frequency")]}))?;
        measure(&client, &changed)?;
        let pair = measure(&client, &changed)?;
        if crosses {
            close_to(&pair[0]["reading"]["hertz"], 50.)?;
        } else {
            assert_eq!(pair[0]["reading"]["type"], "waiting");
        }
        close_to(&pair[1]["reading"]["hertz"], 50.)?;
        let ac = client.send(&json!({"type":"update","target":target(&changed),
            "instance":amp["added"],"channels":[channel("schematicAmmeter",a,"acRms")]}))?;
        close_to(
            &measure(&client, &ac)?[0]["reading"]["amperes"],
            8. / std::f64::consts::SQRT_2 / (1000. + parallel),
        )?;
    }
    Ok(())
}

#[test]
fn ipc_quick_statistics_are_native_per_meter_and_pause_during_hold() -> Result<(), String> {
    let (mut workspace, v, a) = divider("SIN(6 8 50)", false);
    let owner = workspace.active_mut().interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(&owner, &json!({"type":"waveform"}))?;
    let amp = add(&client, &start, &channel("schematicAmmeter", a, "acRms"))?;
    let volt = add(&client, &amp, &channel("schematicVoltmeter", v, "dc"))?;
    let stats = |status: &Value, id: &Value, control: &str| {
        client.send(&json!({"type":"quickStatistics","target":target(status),"instance":id,"channel":0,"control":control}))
    };
    let read = |status: &Value| {
        client.send(&json!({"type":"acquire","target":target(status),"instance":amp["added"]}))
    };
    let a = &amp["added"];
    let v = &volt["added"];
    assert!(stats(&volt, a, "cycle").is_err());
    let initial = read(&volt)?;
    let one = stats(&initial, a, "cycle")?;
    let both = stats(&one, v, "cycle")?;
    assert!(stats(&one, a, "clear").is_err());
    let held = client.send(
        &json!({"type":"hold","target":target(&both),"instance":a,"channel":0,"hold":true}),
    )?;
    let sample = read(&held)?;
    let panels = &sample["status"]["devices"];
    assert_eq!(panels[0]["quick"][0]["statistics"]["count"], 1);
    assert_eq!(panels[1]["quick"][0]["statistics"]["count"], 2);
    let min = stats(&sample, a, "cycle")?;
    assert_eq!(
        min["status"]["devices"][0]["quick"][0]["statistics"]["selected"],
        "minimum"
    );
    let clear = stats(&min, a, "clear")?;
    assert!(
        clear["status"]["devices"][0]["quick"][0]
            .get("statistics")
            .is_none()
    );
    assert_eq!(
        clear["status"]["devices"][1]["quick"][0]["statistics"]["count"],
        2
    );
    Ok(())
}

fn add(client: &Client, status: &Value, meter: &Value) -> Result<Value, String> {
    client.send(&json!({"type":"add","target":target(status),"channels":[meter]}))
}

fn measure(client: &Client, status: &Value) -> Result<Value, String> {
    let reply = client.send(&json!({"type":"measure","target":target(status)}))?;
    assert_eq!(reply["type"], "measurements");
    Ok(reply["readings"].clone())
}

fn close_to(actual: &Value, expected: f64) -> Result<(), String> {
    let n = actual
        .as_f64()
        .ok_or_else(|| format!("Missing number {actual}"))?;
    assert!((n - expected).abs() < 1e-8, "{n} expected {expected}");
    Ok(())
}

#[test]
fn ipc_remote_ammeter_links_two_wires_in_series() -> Result<(), String> {
    use crate::editor::ConnectionEnd;

    let (mut workspace, _, meter) = divider("10", false);
    let owner = workspace.active_mut().interactive_owner();
    let sheet = &mut workspace.active_mut().sheet;
    sheet.select(meter, false);
    sheet.move_selection(0, 20);
    for (index, pin) in [(0, 1), (1, 2)] {
        let wire = sheet.document().wires()[index].id;
        sheet.set_virtual_label(
            ConnectionEnd {
                id: meter,
                pin: Some(pin),
            },
            &format!("W{}", wire.number()),
        )?;
    }
    assert_eq!(workspace.snapshot().virtual_links.len(), 2);
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let started = client.start(&owner, &json!({"type":"quick"}))?;
    let amp = add(&client, &started, &channel("schematicAmmeter", meter, "dc"))?;
    close_to(
        &measure(&client, &amp)?[0]["reading"]["amperes"],
        10.0 / (1000.0 + 1000.0),
    )
}

#[test]
fn ipc_quick_differential_load_and_series_polarity() -> Result<(), String> {
    for reversed in [false, true] {
        let (mut workspace, v, a) = divider("10", reversed);
        let owner = workspace.active_mut().interactive_owner();
        let snapshot = serde_json::to_value(workspace.snapshot()).map_err(|why| why.to_string())?;
        let meters = &snapshot["quickMeters"];
        assert_eq!(meters[0]["device"], "voltmeter");
        assert_ne!(meters[0]["positive"], "0");
        assert_ne!(meters[0]["reference"], "0");
        assert_eq!(meters[1]["device"], "ammeter");
        assert!(meters[1]["branch"].is_string());
        let client = Client::new(workspace, ComponentLibrary::at(None))?;
        let started = client.start(&owner, &json!({"type":"quick"}))?;
        let amp = add(&client, &started, &channel("schematicAmmeter", a, "dc"))?;
        let sign = if reversed { -1.0 } else { 1.0 };
        close_to(
            &measure(&client, &amp)?[0]["reading"]["amperes"],
            sign * 10.0 / 2000.0,
        )?;
        let volt = add(&client, &amp, &channel("schematicVoltmeter", v, "dc"))?;
        let pair = measure(&client, &volt)?;
        let parallel = (0.001 + tiara_instrument_voltmeter::Mode::Dc.input_ohms().recip()).recip();
        let i = sign * 10.0 / (1000.0 + parallel);
        close_to(&pair[0]["reading"]["amperes"], i)?;
        close_to(&pair[1]["reading"]["volts"], i * parallel)?;
        assert_eq!(pair[1]["reading"].get("range"), None);
        let hold = client.send(&json!({"type":"hold","target":target(&volt),"instance":amp["added"],"channel":0,"hold":true}))?;
        assert_eq!(hold["status"]["devices"][0]["channels"][0]["held"], true);
        let removed = client
            .send(&json!({"type":"remove","target":target(&hold),"instance":volt["added"]}))?;
        let frozen = measure(&client, &removed)?;
        assert_eq!(frozen[0]["held"], true);
        close_to(&frozen[0]["reading"]["amperes"], i)?;
        let release = client.send(&json!({"type":"hold","target":target(&removed),"instance":amp["added"],"channel":0,"hold":false}))?;
        close_to(
            &measure(&client, &release)?[0]["reading"]["amperes"],
            sign * 10.0 / 2000.0,
        )?;
        let after =
            client.edit(|w| serde_json::to_value(w.snapshot()).map_err(|why| why.to_string()))?;
        assert_eq!(snapshot["wires"], after["wires"]);
    }
    Ok(())
}

#[test]
fn ipc_ideal_voltmeter_probes_two_live_nodes_without_loading_the_branch() -> Result<(), String> {
    for (mode, source, expected) in [
        ("dc", "10", 5.0),
        ("acRms", "SIN(4 3 1k)", 1.5 / std::f64::consts::SQRT_2),
    ] {
        let (mut workspace, v, a) = divider(source, false);
        let owner = workspace.active_mut().interactive_owner();
        let client = Client::new(workspace, ComponentLibrary::at(None))?;
        let start = client.start(&owner, &json!({"type":"quick"}))?;
        let amp = add(&client, &start, &channel("schematicAmmeter", a, mode))?;
        let mut probe = channel("schematicVoltmeter", v, mode);
        let loaded = add(&client, &amp, &probe)?;
        let original = measure(&client, &loaded)?;
        let change = |status: &Value, port: &Value| {
            client.send(&json!({"type":"update","target":target(status),
                "instance":loaded["added"],"channels":[port]}))
        };
        probe["port"]["settings"]["ideal"] = json!(true);
        let ideal = change(&loaded, &probe)?;
        let pair = measure(&client, &ideal)?;
        close_to(&pair[0]["reading"]["amperes"], expected / 1000.)?;
        close_to(&pair[1]["reading"]["volts"], expected)?;
        assert_ne!(original[1]["reading"], pair[1]["reading"]);
        probe["port"]["settings"]["ideal"] = json!(false);
        let restored = measure(&client, &change(&ideal, &probe)?)?;
        close_to(
            &restored[1]["reading"]["volts"],
            original[1]["reading"]["volts"]
                .as_f64()
                .ok_or("Missing loaded voltage")?,
        )?;
    }
    Ok(())
}

#[test]
fn ipc_quick_dc_offset_and_ac_rms_on_the_same_clock() -> Result<(), String> {
    for hz in ["50", "1k"] {
        let (mut workspace, v, a) = divider(&format!("SIN(4 3 {hz})"), false);
        let owner = workspace.active_mut().interactive_owner();
        let client = Client::new(workspace, ComponentLibrary::at(None))?;
        let start = client.start(&owner, &json!({"type":"quick"}))?;
        let amp = add(&client, &start, &channel("schematicAmmeter", a, "dc"))?;
        let volt = add(&client, &amp, &channel("schematicVoltmeter", v, "acRms"))?;
        let pair = measure(&client, &volt)?;
        let parallel =
            (0.001 + tiara_instrument_voltmeter::Mode::AcRms.input_ohms().recip()).recip();
        let rms = 3.0 / std::f64::consts::SQRT_2 / (1000.0 + parallel);
        close_to(&pair[0]["reading"]["amperes"], 4.0 / (1000.0 + parallel))?;
        close_to(&pair[1]["reading"]["volts"], rms * parallel)?;
        let updated = client.send(&json!({"type":"update","target":target(&volt),"instance":amp["added"],"channels":[channel("schematicAmmeter",a,"acRms")]}))?;
        let pair = measure(&client, &updated)?;
        close_to(&pair[0]["reading"]["amperes"], rms)?;
        close_to(&pair[1]["reading"]["volts"], rms * parallel)?;
    }
    Ok(())
}

fn loaded_ratio(kind: &str, value: &str) -> Result<f64, String> {
    use tiara_circuit::schematic_document::Pin;
    use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    editor.analysis_settings.transient.integration = Some(TransientIntegration {
        method: TransientIntegrationMethod::Trapezoidal,
        order: 2,
    });
    let sheet = &mut editor.sheet;
    let mut place = |part, x, y, dx, dy, level: &str| {
        sheet.place_pinned_with_value(
            part,
            Point::new(x, y),
            vec![
                Pin::new("+", Point::default()),
                Pin::new("-", Point::new(dx, dy)),
            ],
            level,
        )
    };
    place("V", 10, 10, 0, 20, "SIN(0 1 1k)");
    let a = place("Ammeter", 14, 10, 6, 0, "");
    place("R", 25, 10, 0, 8, "220");
    place(kind, 25, 22, 0, 8, value);
    let v = place("Voltmeter", 35, 10, 0, 20, "");
    sheet.place("GND", Point::new(25, 30));
    for (x, y, end_x, end_y) in [
        (10, 10, 14, 10),
        (20, 10, 25, 10),
        (25, 10, 35, 10),
        (25, 18, 25, 22),
        (10, 30, 25, 30),
        (25, 30, 35, 30),
    ] {
        sheet.draw_wire(Point::new(x, y), Point::new(end_x, end_y), WireKind::Wire);
    }
    let owner = editor.interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(&owner, &json!({"type":"quick"}))?;
    let amp = add(&client, &start, &channel("schematicAmmeter", a, "acRms"))?;
    let both = add(&client, &amp, &channel("schematicVoltmeter", v, "acRms"))?;
    // Five 1 kHz cycles settle the RC network for more than 22 time constants.
    for _ in 0..5 {
        measure(&client, &both)?;
    }
    let last = measure(&client, &both)?;
    let volts = last[1]["reading"]["volts"]
        .as_f64()
        .ok_or("Missing RMS voltage")?;
    let amps = last[0]["reading"]["amperes"]
        .as_f64()
        .ok_or("Missing RMS current")?;
    assert!((volts - 1.0 / std::f64::consts::SQRT_2).abs() < 1e-8);
    Ok(volts / amps)
}

#[test]
fn ipc_loaded_meter_ratio_matches_isolated_impedance_on_resistive_and_rc_loads()
-> Result<(), String> {
    let x = -1.0 / (std::f64::consts::TAU * 1000.0 * 1e-6);
    for (kind, value, real, reactance) in [("R", "100", 320.0, 0.0), ("C", "1u", 220.0, x)] {
        let ratio = loaded_ratio(kind, value)?;
        // Disconnect the active supply and both quick meters before injecting a test signal.
        let (client, start, id) = series_meter(kind)?;
        let meter = json!({"number":0,"port":{"type":"schematicImpedance","meter":id,
            "settings":{"mode":"impedance","frequencyHz":1000.0}}});
        let connected = add(&client, &start, &meter)?;
        let reply = measure(&client, &connected)?;
        let impedance = &reply[0]["impedance"];
        close_to(&impedance["real"], real)?;
        close_to(&impedance["imaginary"], reactance)?;
        let magnitude = impedance["magnitude"].as_f64().ok_or("Missing |Z|")?;
        close_to(&impedance["magnitude"], real.hypot(reactance))?;
        let input = tiara_instrument_voltmeter::Mode::AcRms.input_ohms();
        let loaded = magnitude * input / (real + input).hypot(reactance);
        // Trapezoidal sampling at 128 points per period warps the AC frequency
        // by tan(pi/128)/(pi/128) - 1, just over two parts in ten thousand.
        let tolerance = if kind == "C" { 0.00021 } else { 1e-10 };
        assert!(
            (ratio / loaded - 1.0).abs() < tolerance,
            "{kind}: {ratio} vs {loaded}"
        );
    }
    Ok(())
}

#[test]
fn ipc_quick_independent_branches_ignore_legacy_ranges() -> Result<(), String> {
    for (source, volts) in [("0", 0.0), ("6", 6.0), ("7", 7.0), ("11", 11.0)] {
        let (mut workspace, v, a) = divider(source, false);
        let sheet = &mut workspace.active_mut().sheet;
        let second = sheet.place_pinned("Ammeter", Point::new(20, 30), definition("Ammeter").0);
        sheet.place_pinned_with_value("R", Point::new(30, 30), definition("R").0, "1");
        for ((x, y), (x2, y2)) in [
            ((10, 17), (17, 30)),
            ((23, 30), (27, 30)),
            ((33, 30), (50, 23)),
        ] {
            sheet.draw_wire(Point::new(x, y), Point::new(x2, y2), WireKind::Wire);
        }
        let owner = workspace.active_mut().interactive_owner();
        let client = Client::new(workspace, ComponentLibrary::at(None))?;
        let start = client.start(&owner, &json!({"type":"quick"}))?;
        let first = add(&client, &start, &channel("schematicAmmeter", a, "dc"))?;
        let mut current = channel("schematicAmmeter", second, "dc");
        current["port"]["settings"]["range"] = json!("a6");
        let both = add(&client, &first, &current)?;
        let pair = measure(&client, &both)?;
        close_to(&pair[0]["reading"]["amperes"], volts / 2000.0)?;
        close_to(&pair[1]["reading"]["amperes"], volts)?;
        let mut voltage = channel("schematicVoltmeter", v, "dc");
        voltage["port"]["settings"]["range"] = json!("mv600");
        let all = add(&client, &both, &voltage)?;
        let readings = measure(&client, &all)?;
        assert_eq!(readings[1]["reading"].get("range"), None);
        close_to(&readings[1]["reading"]["amperes"], volts)?;
        let loaded = (0.001 + tiara_instrument_voltmeter::Mode::Dc.input_ohms().recip()).recip();
        close_to(
            &readings[2]["reading"]["volts"],
            volts * loaded / (1000.0 + loaded),
        )?;
    }
    Ok(())
}

#[test]
fn ipc_quick_autorange_keeps_large_and_tiny_signed_si_values() -> Result<(), String> {
    for (source, volts) in [("1e6", 1e6), ("1e-12", 1e-12)] {
        let (mut workspace, v, a) = divider(source, true);
        let owner = workspace.active_mut().interactive_owner();
        let client = Client::new(workspace, ComponentLibrary::at(None))?;
        let start = client.start(&owner, &json!({"type":"quick"}))?;
        let amp = add(&client, &start, &channel("schematicAmmeter", a, "dc"))?;
        let volt = add(&client, &amp, &channel("schematicVoltmeter", v, "dc"))?;
        let pair = measure(&client, &volt)?;
        let parallel = (0.001 + tiara_instrument_voltmeter::Mode::Dc.input_ohms().recip()).recip();
        let current = -volts / (1000.0 + parallel);
        for (index, key, expected) in [(0, "amperes", current), (1, "volts", current * parallel)] {
            let reading = &pair[index]["reading"];
            assert_eq!(reading.get("range"), None);
            let actual = reading[key].as_f64().ok_or("Missing SI value")?;
            assert!(
                (actual / expected - 1.0).abs() < 1e-9,
                "{actual} expected {expected}"
            );
        }
    }
    Ok(())
}

#[test]
fn ipc_quick_rejects_dangling_voltage_and_parallel_current() -> Result<(), String> {
    let (mut workspace, v, _) = divider("10", false);
    let sheet = &mut workspace.active_mut().sheet;
    let loose = sheet.place_pinned("Voltmeter", Point::new(30, 5), definition("Voltmeter").0);
    sheet.draw_wire(Point::new(27, 5), Point::new(27, 17), WireKind::Wire);
    sheet.draw_wire(Point::new(33, 5), Point::new(35, 5), WireKind::Wire);
    let owner = workspace.active_mut().interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(&owner, &json!({"type":"quick"}))?;
    assert!(add(&client, &start, &channel("schematicVoltmeter", loose, "dc")).is_err());
    assert!(add(&client, &start, &channel("schematicAmmeter", v, "dc")).is_err());
    assert!(
        client
            .send(&json!({"type":"measure","target":target(&start)}))
            .is_err()
    );

    let (mut workspace, _, _) = divider("10", false);
    let sheet = &mut workspace.active_mut().sheet;
    sheet.place_pinned("Ammeter", Point::new(30, 5), definition("Ammeter").0);
    sheet.draw_wire(Point::new(27, 5), Point::new(27, 17), WireKind::Wire);
    sheet.draw_wire(Point::new(33, 5), Point::new(33, 17), WireKind::Wire);
    let owner = workspace.active_mut().interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let result = client.start(&owner, &json!({"type":"quick"}));
    assert!(result.is_err_and(|why| why.contains("parallel")));
    Ok(())
}
