use super::*;

mod front_panel;
use crate::editor::definition;
use tiara_circuit::schematic_document::{Pin, WireKind};
use tiara_instrument_waveform_generator::{Settings, Shape};

fn loads(rc: bool) -> Result<(Client, Value, Value), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    let sheet = &mut editor.sheet;
    let mut channels = Vec::new();
    for (number, x, resistance) in [(1, 10, if rc { "950" } else { "50" }), (2, 40, "100")] {
        sheet.place_pinned_with_value("R", Point::new(x, 17), definition("R").0, resistance);
        let wire = sheet
            .draw_wire(Point::new(x - 8, 17), Point::new(x - 3, 17), WireKind::Wire)
            .ok_or("Missing load")?;
        let mut channel = voltage(wire);
        channel["number"] = json!(number);
        channels.push(channel);
        let output = sheet
            .draw_wire(Point::new(x + 3, 17), Point::new(x + 8, 17), WireKind::Wire)
            .ok_or("Missing return")?;
        let ground = if rc && number == 1 {
            let pins = vec![
                Pin::new("1", Point::default()),
                Pin::new("2", Point::new(0, 6)),
            ];
            sheet.place_pinned_with_value("C", Point::new(x + 8, 17), pins, "1u");
            sheet.draw_wire(Point::new(x + 8, 23), Point::new(x + 8, 26), WireKind::Wire);
            let mut probe = voltage(output);
            probe["number"] = json!(3);
            channels.push(probe);
            26
        } else {
            17
        };
        sheet.place_pinned_with_value("GND", Point::new(x + 8, ground), definition("GND").0, "");
    }
    let owner = editor.interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let status = client.start(&owner, &json!({"type":"waveform"}))?;
    Ok((client, status, json!(channels)))
}

fn add(
    client: &Client,
    status: &Value,
    channels: &Value,
    settings: &Settings,
) -> Result<Value, String> {
    client.send(&json!({"type":"addGenerator","target":target(status),"settings":settings,"channels":channels}))
}

fn control(
    client: &Client,
    status: &Value,
    instance: &Value,
    command: &Value,
) -> Result<Value, String> {
    client.send(
        &json!({"type":"generator","target":target(status),"instance":instance,"control":command}),
    )
}

fn enable(channel: u16) -> Value {
    json!({"output":{"channel":channel, "enabled":true}})
}

fn run(client: &Client, status: &Value, channels: &Value) -> Result<Value, String> {
    let mut settings = tiara_instrument_oscilloscope::Settings::default();
    settings.trigger.level_volts = 0.5;
    let added = client.send(&json!({
        "type":"addScope","target":target(status),"settings":settings,"channels":channels
    }))?;
    let armed = client.send(
        &json!({"type":"scope","target":target(&added),"instance":added["added"],"control":"run"}),
    )?;
    client.send(&json!({"type":"acquire","target":target(&armed),"instance":added["added"]}))
}

fn generator(reply: &Value) -> &Value {
    &reply["status"]["devices"][0]["generator"]
}

fn capture(reply: &Value) -> &Value {
    &reply["status"]["devices"][1]["scope"]["capture"]
}

#[test]
fn ipc_generator_both_outputs_share_scope_and_meter_window() -> Result<(), String> {
    let (client, start, channels) = loads(false)?;
    let mut settings = Settings::default();
    settings.channels[0].amplitude_vpp = 4.0;
    settings.channels[1].amplitude_vpp = 3.0;
    let added = add(&client, &start, &channels, &settings)?;
    let id = &added["added"];
    let first = control(&client, &added, id, &enable(1))?;
    let both = control(&client, &first, id, &enable(2))?;
    let meter = client.send(&json!({
        "type":"addMeter","target":target(&both),"settings":{"mode":"acVolts"},
        "channels":[channels[0]]
    }))?;
    let shared = run(&client, &meter, &channels)?;
    let devices = &shared["status"]["devices"];
    let traces = &devices[2]["scope"]["capture"]["channels"];
    let load = (1.0_f64 / 50.0 + 1.0 / 1e6).recip();
    let peak = 2.0 * load / (50.0 + load);
    let rms = devices[1]["meter"]["reading"]["value"]
        .as_f64()
        .ok_or("Missing concurrent multimeter reading")?;
    assert!((rms - peak / std::f64::consts::SQRT_2).abs() < 1e-8);
    for (index, amplitude) in [peak, 1.5 * 100.0 / (50.0 + 100.0)].into_iter().enumerate() {
        let vpp = traces[index]["measurements"]["peakToPeakVolts"]
            .as_f64()
            .ok_or("Missing simultaneous scope measurement")?;
        assert!(2.0_f64.mul_add(-amplitude, vpp).abs() < 0.001);
    }
    Ok(())
}

#[test]
fn ipc_generator_load_compensation_two_outputs_and_disconnect() -> Result<(), String> {
    let (client, start, channels) = loads(false)?;
    let mut settings = Settings::default();
    settings.channels[0].load_ohms = Some(50.0);
    settings.channels[1].amplitude_vpp = 3.0;
    let added = add(&client, &start, &channels, &settings)?;
    let id = &added["added"];
    assert_eq!(generator(&added)["enabled"], json!([false, false]));
    assert_eq!(generator(&added)["preview"][0]["clipped"], false);
    assert!(control(&client, &added, id, &enable(3)).is_err());
    let first = control(&client, &added, id, &enable(1))?;
    assert!(control(&client, &added, id, &enable(2)).is_err());
    let both = control(&client, &first, id, &enable(2))?;
    let synced = control(&client, &both, id, &json!("sync"))?;
    let live = run(&client, &synced, &channels)?;
    let traces = &capture(&live)["channels"];
    for (i, expected) in [1.0, 3.0 * 100.0 / (50.0 + 100.0)].into_iter().enumerate() {
        let vpp = traces[i]["measurements"]["peakToPeakVolts"]
            .as_f64()
            .ok_or("Missing amplitude")?;
        assert!((vpp - expected).abs() < 0.001);
    }
    let update = client.send(
        &json!({"type":"update","target":target(&live),"instance":id,"channels":[channels[1]]}),
    )?;
    assert_eq!(generator(&update)["enabled"], json!([false, true]));
    assert!(capture(&update).is_null());
    assert!(control(&client, &update, id, &enable(1)).is_err());
    let scope = &live["status"]["devices"][1]["instance"];
    let next = client.send(&json!({"type":"acquire","target":target(&update),"instance":scope}))?;
    let value = capture(&next)["channels"][0]["measurements"]["rmsVolts"]
        .as_f64()
        .ok_or("Missing RMS")?;
    assert!(value.abs() < 1e-12);
    let reset = control(&client, &next, id, &json!("reset"))?;
    assert_eq!(generator(&reset)["enabled"], json!([false, false]));
    let removed = client.send(&json!({"type":"remove","target":target(&reset),"instance":id}))?;
    assert!(control(&client, &removed, id, &enable(2)).is_err());
    assert!(removed["status"]["devices"][0]["scope"].is_object());
    Ok(())
}

#[test]
fn ipc_generator_and_scope_share_a_physical_rc_circuit() -> Result<(), String> {
    let (client, start, channels) = loads(true)?;
    let mut settings = Settings::default();
    let added = add(&client, &start, &json!([channels[0]]), &settings)?;
    let id = &added["added"];
    settings.channels[0].frequency_hz = 0.0;
    assert!(control(&client, &added, id, &json!({"settings":settings})).is_err());
    settings.channels[0].frequency_hz = 1000.0;
    settings.channels[0].amplitude_vpp = 2.0;
    let saved = control(&client, &added, id, &json!({"settings":settings}))?;
    let active = control(&client, &saved, id, &enable(1))?;
    let live = run(&client, &active, &channels)?;
    check_rc(&live, |t, tau| {
        let omega = std::f64::consts::TAU * 1000.0;
        let x = omega * tau;
        let (sine, cosine) = (omega * t).sin_cos();
        // Unit sine with zero initial capacitor voltage.
        (
            sine,
            x.mul_add((-t / tau).exp() - cosine, sine) / x.mul_add(x, 1.0),
        )
    })
}

#[test]
fn ipc_generator_square_step_charges_capacitor_through_output_resistance() -> Result<(), String> {
    let (client, start, channels) = loads(true)?;
    let mut settings = Settings::default();
    let input = &mut settings.channels[0];
    input.shape = Shape::Square;
    input.frequency_hz = 125.0;
    input.offset_volts = 0.5;
    input.phase_degrees = 270.0;
    let added = add(&client, &start, &json!([channels[0]]), &settings)?;
    let active = control(&client, &added, &added["added"], &enable(1))?;
    let live = run(&client, &active, &channels)?;
    let trigger = capture(&live)["triggerSeconds"]
        .as_f64()
        .ok_or("Missing rising edge")?;
    assert!((trigger - 0.002).abs() <= 4e-6);
    check_rc(&live, |t, tau| {
        // The last quarter of an 8 ms cycle is low. The first rising edge is at 2 ms.
        if t < 0.002 {
            (0.0, 0.0)
        } else {
            (1.0, -(-(t - 0.002) / tau).exp_m1())
        }
    })
}

fn check_rc(live: &Value, expected: impl Fn(f64, f64) -> (f64, f64)) -> Result<(), String> {
    let capture = capture(live);
    let start = capture["startSeconds"].as_f64().ok_or("Missing capture")?;
    let step = capture["stepSeconds"].as_f64().ok_or("Missing interval")?;
    let output = capture["channels"][2]["volts"]
        .as_array()
        .ok_or("Missing output")?;
    let tau = (950.0 + 50.0) * 1e-6;
    let input = capture["channels"][0]["volts"]
        .as_array()
        .ok_or("Missing generator input")?;
    assert_eq!(input.len(), output.len());
    assert!(output.len() > 100);
    for (index, (terminal, sample)) in (0_u32..).zip(input.iter().zip(output)) {
        let t = f64::from(index).mul_add(step, start);
        let (source, expected) = expected(t, tau);
        let volts = terminal.as_f64().ok_or("Missing terminal sample")?;
        let loaded = source - 50.0 * (source - expected) / (950.0 + 50.0);
        assert!(
            (volts - loaded).abs() < 0.0003,
            "{volts} vs {loaded} at {t}s"
        );
        let actual = sample.as_f64().ok_or("Missing capacitor sample")?;
        assert!(
            (actual - expected).abs() < 0.005,
            "{actual} vs {expected} at {t}s"
        );
    }
    Ok(())
}
