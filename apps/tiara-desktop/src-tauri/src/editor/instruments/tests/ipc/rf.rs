use super::*;
use crate::editor::definition;
use tiara_circuit::schematic_document::{Pin, WireKind};
use tiara_instrument_rf_generator::Settings;
use tiara_instrument_spectrum_analyzer::Settings as Spectrum;

fn spectrum(
    client: &Client,
    status: &Value,
    channels: &Value,
    settings: Spectrum,
) -> Result<Value, String> {
    client.send(&json!({"type":"addSpectrum","target":target(status),"settings":settings,"channels":channels}))
}

fn capture(client: &Client, status: &Value, id: &Value) -> Result<Value, String> {
    let armed = client.send(
        &json!({"type":"spectrum","target":target(status),"instance":id,"control":"single"}),
    )?;
    client.send(&json!({"type":"acquire","target":target(&armed),"instance":id}))
}

fn gain_db(hz: f64) -> f64 {
    // Both ports are 50 ohms. The series resistor adds 50 ohms to the source.
    let ratio = 2.0 / 3.0_f64.hypot(std::f64::consts::TAU * hz * 100.0 * 1e-9);
    20.0 * ratio.log10()
}

fn level(value: &Value, expected: f64, tolerance: f64) -> Result<(), String> {
    let measured = value.as_f64().ok_or("Missing RF measurement")?;
    assert!(
        (measured - expected).abs() < tolerance,
        "{measured} vs {expected}"
    );
    Ok(())
}

#[test]
fn ipc_spectrum_tracking_and_live_rf_agree_on_loaded_filter() -> Result<(), String> {
    let (client, start, input, output) = fixture(true)?;
    let mut source = input.clone();
    source["number"] = json!(2);
    let settings = Spectrum {
        tracking: true,
        start_hz: 1e6,
        ..Spectrum::default()
    };
    let added = spectrum(&client, &start, &json!([output, source]), settings)?;
    let id = &added["added"];
    let tracked = capture(&client, &added, id)?;
    assert!(tracked["status"]["lastPs"].is_null());
    let expected = settings.tracking_dbm + gain_db(1e6);
    let marker = &tracked["status"]["devices"][0]["spectrum"]["trace"]["markers"][0];
    level(&marker["dbm"], expected, 1e-6)?;
    let generator = rf(&client, &tracked, &input, Settings::default())?;
    let on = switch(
        &client,
        &generator,
        &generator["added"],
        &json!({"output":true}),
    )?;
    let arm = client
        .send(&json!({"type":"spectrum","target":target(&on),"instance":id,"control":"single"}))?;
    assert!(
        client
            .send(&json!({"type":"acquire","target":target(&arm),"instance":id}))
            .is_err()
    );
    let live=client.send(&json!({"type":"spectrum","target":target(&arm),"instance":id,"control":{"settings":Spectrum::default()}}))?;
    let sample = capture(&client, &live, id)?;
    let receiver = &sample["status"]["devices"][0]["spectrum"];
    assert_eq!(receiver["mode"], "stop");
    let trace = &receiver["trace"];
    level(&trace["peak"]["frequencyHz"], 1e6, 5.0)?;
    level(&trace["peak"]["dbm"], expected, 0.05)?;
    level(&trace["markers"][0]["dbm"], expected, 0.05)?;
    let removed = client
        .send(&json!({"type":"update","target":target(&sample),"instance":id,"channels":[]}))?;
    assert!(removed["status"]["devices"][0]["spectrum"]["trace"].is_null());
    Ok(())
}

// A single 50-ohm termination or a series 50-ohm / shunt 1 nF filter.
fn fixture(filter: bool) -> Result<(Client, Value, Value, Value), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    let sheet = &mut editor.sheet;
    sheet.place_pinned_with_value("R", Point::new(10, 17), definition("R").0, "50");
    let mut probe = |x: i32| -> Result<Value, String> {
        let wire = sheet
            .draw_wire(Point::new(x, 17), Point::new(x + 5, 17), WireKind::Wire)
            .ok_or("Missing RF terminal")?;
        let mut channel = voltage(wire);
        channel["number"] = json!(1);
        Ok(channel)
    };
    let input = probe(2)?;
    let output = probe(13)?;
    let ground = if filter {
        let pins = vec![
            Pin::new("1", Point::default()),
            Pin::new("2", Point::new(0, 6)),
        ];
        sheet.place_pinned_with_value("C", Point::new(18, 17), pins, "1n");
        sheet.draw_wire(Point::new(18, 23), Point::new(18, 26), WireKind::Wire);
        26
    } else {
        17
    };
    sheet.place_pinned_with_value("GND", Point::new(18, ground), definition("GND").0, "");
    let owner = editor.interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let status = client.start(&owner, &json!({"type":"waveform"}))?;
    Ok((client, status, input, output))
}

fn rf(
    client: &Client,
    status: &Value,
    channel: &Value,
    settings: Settings,
) -> Result<Value, String> {
    client.send(
        &json!({"type":"addRf","target":target(status),"settings":settings,"channels":[channel]}),
    )
}

fn switch(client: &Client, status: &Value, id: &Value, command: &Value) -> Result<Value, String> {
    client.send(&json!({"type":"rf","target":target(status),"instance":id,"control":command}))
}

#[test]
fn ipc_rf_matched_carrier_resets_and_disarms_on_rewiring() -> Result<(), String> {
    let (client, start, input, _) = fixture(false)?;
    let settings = Settings::default();
    let panel = rf(&client, &start, &input, settings)?;
    let id = &panel["added"];
    let command = json!({"output":true});
    assert_eq!(panel["status"]["devices"][0]["rf"]["enabled"], false);
    let active = switch(&client, &panel, id, &command)?;
    let synced = switch(&client, &active, id, &json!("sync"))?;
    let data = client.send(
        &json!({"type":"read","target":target(&synced),"ticks":[0,250_000,500_000,750_000]}),
    )?;
    let peak = (2.0_f64 * 50.0 * 10.0_f64.powf((settings.level_dbm - 30.0) / 10.0)).sqrt();
    for (i, expected) in [0.0, peak, 0.0, -peak].into_iter().enumerate() {
        let volts = data["frames"][i]["readings"][0]["volts"]
            .as_f64()
            .ok_or("Missing RF sample")?;
        assert!((volts - expected).abs() < 1e-8);
    }
    let off = switch(&client, &synced, id, &json!("reset"))?;
    assert_eq!(off["status"]["devices"][0]["rf"]["enabled"], false);
    let on = switch(&client, &off, id, &command)?;
    let open =
        client.send(&json!({"type":"update","target":target(&on),"instance":id,"channels":[]}))?;
    assert_eq!(open["status"]["devices"][0]["rf"]["enabled"], false);
    assert!(switch(&client, &open, id, &command).is_err());
    Ok(())
}
