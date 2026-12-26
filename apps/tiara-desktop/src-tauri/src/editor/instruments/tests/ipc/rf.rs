use super::*;
use crate::editor::definition;
use tiara_circuit::schematic_document::{Pin, WireKind};
use tiara_instrument_network_analyzer::Settings as Network;
use tiara_instrument_rf_generator::Settings;
use tiara_instrument_xy_recorder::{Axis, Settings as Xy};

mod calibration;
mod dsg815;
mod lf;
mod network;
mod scan;
mod signal;
mod traces;
mod train;

#[test]
fn ipc_xy_records_reversed_terminals_pauses_and_restarts_in_time_mode() -> Result<(), String> {
    let (client, start, input, _) = fixture(false)?;
    let generator = rf(&client, &start, &input, Settings::default())?;
    let on = switch(
        &client,
        &generator,
        &generator["added"],
        &json!({"output":true}),
    )?;
    let mut reversed = input.clone();
    reversed["number"] = json!(2);
    reversed["port"]["leads"]
        .as_array_mut()
        .ok_or("Missing XY leads")?
        .reverse();
    let mut settings = Xy {
        sample_rate_hz: 16e6,
        ..Xy::default()
    };
    let added=client.send(&json!({"type":"addXy","target":target(&on),"settings":settings,"channels":[input,reversed]}))?;
    let id = &added["added"];
    let control = |status: &Value, command: &Value| {
        client.send(&json!({"type":"xy","target":target(status),"instance":id,"control":command}))
    };
    let acquire = |status: &Value| {
        client.send(&json!({"type":"acquire","target":target(status),"instance":id}))
    };
    assert!(acquire(&added).is_err());
    let resume = json!({"pause":false});
    let live = acquire(&control(&added, &resume)?)?;
    let peak = (2.0_f64 * 50.0 * 10.0_f64.powi(-4)).sqrt();
    let point = &live["status"]["devices"][1]["xy"]["points"][4];
    level(&point["x"], peak, 1e-8)?;
    level(&point["y"], -peak, 1e-8)?;
    let paused = control(&live, &json!({"pause":true}))?;
    let cleared = control(&paused, &json!("clear"))?;
    assert_eq!(cleared["status"]["devices"][1]["xy"]["points"], json!([]));
    settings.axis = Axis::Time;
    let time = control(&cleared, &json!({"settings":settings}))?;
    let wired = client.send(
        &json!({"type":"update","target":target(&time),"instance":id,"channels":[reversed]}),
    )?;
    assert_eq!(wired["status"]["devices"][1]["xy"]["paused"], true);
    let timed = acquire(&control(&wired, &resume)?)?;
    let next = &timed["status"]["devices"][1]["xy"]["points"][4];
    level(&next["x"], 516.0 / 16e6, 1e-12)?;
    level(&next["y"], -peak, 1e-8)?;
    Ok(())
}
use tiara_instrument_signal_analyzer::Settings as Signal;

#[test]
fn ipc_signal_captures_rf_voltage_and_one_fft_bin_then_waits_for_trigger() -> Result<(), String> {
    let (client, start, input, _) = fixture(false)?;
    let generator = rf(&client, &start, &input, Settings::default())?;
    let on = switch(
        &client,
        &generator,
        &generator["added"],
        &json!({"output":true}),
    )?;
    let mut settings = Signal {
        sample_rate_hz: 16e6,
        samples: 256,
        fft_size: 64,
        ..Signal::default()
    };
    let added = client.send(
        &json!({"type":"addSignal","target":target(&on),"settings":settings,"channels":[input]}),
    )?;
    let id = &added["added"];
    let run = |status: &Value, command: &Value| {
        client
            .send(&json!({"type":"signal","target":target(status),"instance":id,"control":command}))
    };
    let acquire = |status: &Value| {
        client.send(&json!({"type":"acquire","target":target(status),"instance":id}))
    };
    let single = run(&added, &json!("single"))?;
    let live = acquire(&single)?;
    assert!(acquire(&live).is_err());
    let record = &live["status"]["devices"][1]["signal"]["capture"];
    let rms = (50.0_f64 * 10.0_f64.powi(-4)).sqrt();
    level(&record["rmsVolts"], rms, 1e-8)?;
    level(&record["binHz"], 16e6 / 64.0, 1e-6)?;
    let bins = record["spectrogram"][0]["rmsVolts"]
        .as_array()
        .ok_or("Missing FFT rows")?;
    let max = bins.iter().filter_map(Value::as_f64).fold(0.0, f64::max);
    assert!((max - rms).abs() < 1e-8);
    settings.trigger = tiara_instrument_signal_analyzer::Trigger::Rising;
    settings.level_volts = 10.0;
    let updated = run(&live, &json!({"settings":settings}))?;
    let waiting = acquire(&run(&updated, &json!("single"))?)?;
    let panel = &waiting["status"]["devices"][1]["signal"];
    assert_eq!(panel["mode"], "single");
    assert!(panel["capture"].is_null());
    let reset = run(&waiting, &json!("reset"))?;
    assert_eq!(reset["status"]["devices"][1]["signal"]["mode"], "stop");
    Ok(())
}

#[test]
fn ipc_network_sweep_releases_stimulus_before_live_rf_and_rejects_active_sources()
-> Result<(), String> {
    let (client, start, input, output) = fixture(true)?;
    let mut second = output.clone();
    second["number"] = json!(2);
    let settings = Network {
        start_hz: 500e3,
        stop_hz: 1e6,
        points: 3,
        logarithmic: false,
        markers_hz: [500e3, 1e6],
        ..Network::default()
    };
    let vna=client.send(&json!({"type":"addNetwork","target":target(&start),"settings":settings,"channels":[input,second]}))?;
    let analyzer = &vna["added"];
    let sweep = |status: &Value| {
        client.send(&json!({"type":"acquire","target":target(status),"instance":analyzer}))
    };
    let measured = sweep(&vna)?;
    let trace = &measured["status"]["devices"][0]["network"]["trace"];
    for (i, hz) in [500e3, 750e3, 1e6].into_iter().enumerate() {
        level(&trace["points"][i]["db"], gain_db(hz), 1e-6)?;
    }
    assert_eq!(trace["markers"][1], trace["points"][2]);
    let normalized=client.send(&json!({"type":"network","target":target(&measured),"instance":analyzer,"control":"calibrate"}))?;
    let repeated = sweep(&normalized)?;
    let calibrated = &repeated["status"]["devices"][0]["network"]["trace"];
    assert_eq!(calibrated["calibrated"], true);
    level(&calibrated["markers"][1]["db"], 0.0, 1e-8)?;
    assert!(repeated["status"]["lastPs"].is_null());
    // Keep both analyzers attached while switching to the RF source.
    let receiver = spectrum(&client, &repeated, &json!([output]), Spectrum::default())?;
    let source = rf(&client, &receiver, &input, Settings::default())?;
    let started = switch(&client, &source, &source["added"], &json!({"output":true}))?;
    assert!(sweep(&started).is_err());
    let mut live = started;
    for (i, hz) in [500e3, 750e3, 1e6].into_iter().enumerate() {
        let carrier = Settings {
            frequency_hz: hz,
            ..Settings::default()
        };
        let tuned = switch(
            &client,
            &live,
            &source["added"],
            &json!({"settings":carrier}),
        )?;
        let display = Spectrum {
            markers_hz: [hz, 1.1e6],
            ..Spectrum::default()
        };
        let marked = client.send(&json!({
            "type":"spectrum", "target":target(&tuned), "instance":receiver["added"],
            "control":{"settings":display}
        }))?;
        live = capture(&client, &marked, &receiver["added"])?;
        let measured_spectrum = &live["status"]["devices"][1]["spectrum"]["trace"];
        let reference = trace["points"][i]["db"].as_f64().ok_or("Missing S21")?;
        let expected = carrier.level_dbm + reference;
        level(&measured_spectrum["peak"]["frequencyHz"], hz, 5.0)?;
        level(&measured_spectrum["markers"][0]["dbm"], expected, 0.05)?;
        level(&measured_spectrum["peak"]["dbm"], expected, 0.05)?;
    }
    let off = switch(&client, &live, &source["added"], &json!({"output":false}))?;
    let again = sweep(&off)?;
    let open = client.send(
        &json!({"type":"update","target":target(&again),"instance":analyzer,"channels":[input]}),
    )?;
    assert!(open["status"]["devices"][0]["network"]["trace"].is_null());
    assert!(sweep(&open).is_err());
    Ok(())
}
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

#[test]
fn ipc_spectrum_power_reuses_the_stopped_fft_and_rejects_bad_spacing() -> Result<(), String> {
    let (client, start, input, output) = fixture(true)?;
    let generator = rf(&client, &start, &input, Settings::default())?;
    let on = switch(
        &client,
        &generator,
        &generator["added"],
        &json!({"output":true}),
    )?;
    let added = spectrum(&client, &on, &json!([output]), Spectrum::default())?;
    let id = &added["added"];
    let sample = capture(&client, &added, id)?;
    let control = |state: &Value, request: Value| {
        client.send(&json!({
            "type":"spectrum", "target":target(state), "instance":id, "control":{"measure":request}
        }))
    };
    let channel = control(&sample, json!({"kind":"channel","widthHz":200_000}))?;
    let receiver = &channel["status"]["devices"][1]["spectrum"];
    assert_eq!(receiver["mode"], "stop");
    assert_eq!(receiver["measure"]["kind"], "channel");
    assert_eq!(channel["status"]["lastPs"], sample["status"]["lastPs"]);
    let expected = -10.0 + gain_db(1e6);
    let reading = &receiver["measurement"];
    level(&reading["powerDbm"], expected, 0.1)?;
    level(
        &reading["densityDbmHz"],
        (-10.0_f64).mul_add(200e3_f64.log10(), expected),
        0.1,
    )?;
    let mut request =
        json!({"kind":"adjacent","widthHz":200_000,"adjacentHz":100_000,"spacingHz":50_000});
    assert!(control(&channel, request.clone()).is_err());
    request["spacingHz"] = json!(400_000);
    let adjacent = control(&channel, request)?;
    let panel = &adjacent["status"]["devices"][1]["spectrum"];
    assert_eq!(panel["measurement"]["kind"], "adjacent");
    level(&panel["measurement"]["powerDbm"], expected, 0.1)?;
    let occupied = control(&adjacent, json!({"kind":"occupied","percent":99}))?;
    let reading = &occupied["status"]["devices"][1]["spectrum"]["measurement"];
    assert_eq!(reading["kind"], "unresolved");
    let off = control(&occupied, json!({"kind":"off"}))?;
    assert!(off["status"]["devices"][1]["spectrum"]["measurement"].is_null());
    Ok(())
}

// A single 50-ohm termination or a series 50-ohm / shunt 1 nF filter.
fn fixture(filter: bool) -> Result<(Client, Value, Value, Value), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    let part = if filter {
        None
    } else {
        let placed = editor.edit(crate::editor::Edit::Place {
            kind: "RFGenerator".into(),
            at: Point::new(-4, 18),
        })?;
        Some(placed.parts.last().ok_or("Missing RF source")?.id)
    };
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
    let mut input = probe(2)?;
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
    if let Some(part) = part {
        sheet.draw_wire(Point::new(2, 19), Point::new(18, 19), WireKind::Wire);
        sheet.draw_wire(Point::new(18, 19), Point::new(18, 17), WireKind::Wire);
        let pin = |name| json!({"type":"pin","value":{"part":part,"name":name}});
        input["port"]["leads"] = json!([pin("+"), pin("-")]);
        assert_eq!(
            editor.snapshot().instrument_terminals[&part.number()],
            [true, true, false, false]
        );
    }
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
    let settings = serde_json::to_value(settings).map_err(|why| why.to_string())?;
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
    let panel = rf(&client, &start, &input, settings.clone())?;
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

#[test]
fn ipc_spectrum_normalization_and_marker_controls_inspect_the_stopped_receiver()
-> Result<(), String> {
    let (client, start, input, output) = fixture(true)?;
    let mut source = input;
    source["number"] = json!(2);
    let settings = Spectrum {
        tracking: true,
        start_hz: 1e6,
        ..Spectrum::default()
    };
    let added = spectrum(&client, &start, &json!([output, source]), settings)?;
    let id = &added["added"];
    let command = |state: &Value, control: Value| {
        client.send(
            &json!({"type":"spectrum","target":target(state),"instance":id,"control":control}),
        )
    };
    let tracked = capture(&client, &added, id)?;
    let stored = command(&tracked, json!("storeReference"))?;
    let relative = command(&stored, json!({"normalize":true}))?;
    let panel = &relative["status"]["devices"][0]["spectrum"];
    assert_eq!(panel["normalized"], true);
    assert_eq!(panel["hasReference"], true);
    assert_eq!(panel["mode"], "stop");
    level(&panel["trace"]["markers"][0]["dbm"], 0.0, 1e-10)?;
    let second = command(&relative, json!({"selectPair":2}))?;
    let changed = command(
        &second,
        json!({"limits":{"threshold":-60.0,"excursionDb":3.0,"nDb":-6.0}}),
    )?;
    let panel = &changed["status"]["devices"][0]["spectrum"];
    assert_eq!(panel["pair"], 2);
    assert_eq!(panel["limits"]["nDb"], -6.0);
    assert!(panel["bandwidth"].is_null());
    assert!(
        command(&changed, json!({"search":"right"})).is_err_and(|e| e.contains("No peak found"))
    );
    let raw = command(&changed, json!({"normalize":false}))?;
    assert_eq!(
        raw["status"]["devices"][0]["spectrum"]["trace"],
        tracked["status"]["devices"][0]["spectrum"]["trace"]
    );
    assert!(raw["status"]["lastPs"].is_null());
    Ok(())
}
