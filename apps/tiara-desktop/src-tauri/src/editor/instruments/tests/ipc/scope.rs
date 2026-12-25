use super::*;
use crate::editor::definition;
use tiara_circuit::schematic_document::WireKind;
use tiara_instrument_oscilloscope::Settings;

fn signals(mode: &str) -> Result<(Client, Value, Value), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    let sheet = &mut editor.sheet;
    let mut source = |x, waveform: &str| {
        sheet.place_pinned_with_value("V", Point::new(x, 20), definition("V").0, waveform);
        sheet.place_pinned_with_value("R", Point::new(x + 9, 17), definition("R").0, "1k");
        sheet.place_pinned_with_value("GND", Point::new(x + 12, 23), definition("GND").0, "");
        sheet.draw_wire(Point::new(x, 23), Point::new(x + 12, 23), WireKind::Wire);
        sheet.draw_wire(
            Point::new(x + 12, 17),
            Point::new(x + 12, 23),
            WireKind::Wire,
        );
        sheet
            .draw_wire(Point::new(x, 17), Point::new(x + 6, 17), WireKind::Wire)
            .ok_or("Missing source wire")
    };
    let a = source(10, "SIN(0 3 1k 0 0 90)")?;
    // Repeating pulse with finite rise and fall, using the built-in PWL source.
    let b = source(30, "PWL(0 0 20u 5 420u 5 440u 0 1m 0) R=0")?;
    let owner = editor.interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(&owner, &json!({"type":mode}))?;
    let g = json!({"type":"ground"});
    let sine = json!({"type":"wire","value":a});
    let pulse = json!({"type":"wire","value":b});
    let channels = json!([
        {"number":3,"port":{"type":"voltage","leads":[sine,pulse]}},
        {"number":1,"port":{"type":"voltage","leads":[sine,g]}},
        {"number":4,"port":{"type":"voltage","leads":[g,sine]}},
        {"number":2,"port":{"type":"voltage","leads":[pulse,g]}},
    ]);
    Ok((client, start, channels))
}

fn add(client: &Client, status: &Value, channels: &Value) -> Result<Value, String> {
    client.send(&json!({"type":"addScope","target":target(status),"channels":channels, "settings":Settings::default()}))
}

fn panel(status: &Value) -> &Value {
    &status["status"]["devices"][0]["scope"]
}

fn press(
    client: &Client,
    status: &Value,
    instance: &Value,
    control: &Value,
) -> Result<Value, String> {
    client.send(
        &json!({"type":"scope","target":target(status),"instance":instance,"control":control}),
    )
}

fn acquire(client: &Client, status: &Value, instance: &Value) -> Result<Value, String> {
    client.send(&json!({"type":"acquire","target":target(status),"instance":instance}))
}

fn number(value: &Value) -> Result<f64, String> {
    value
        .as_f64()
        .ok_or_else(|| format!("Missing number {value}"))
}

#[test]
fn placed_scopes_read_virtual_terminals_and_stop_independently() -> Result<(), String> {
    use crate::editor::{ConnectionEnd, Edit};
    let (mut workspace, _, _) = super::quick::divider("10", false);
    let editor = workspace.active_mut();
    let owner = editor.interactive_owner();
    let mut place = |x, high: &str| -> Result<Value, String> {
        let placed = editor.edit(Edit::Place {
            kind: "Oscilloscope".into(),
            at: Point::new(x, 40),
        })?;
        let part = placed.parts.last().ok_or("Missing scope")?;
        let id = part.id;
        for (index, label) in [high, "V1:-"].into_iter().enumerate() {
            editor.edit(Edit::VirtualLabel {
                owner: owner.clone(),
                end: ConnectionEnd {
                    id,
                    pin: Some(index + 1),
                },
                label: label.to_owned(),
            })?;
        }
        let snapshot = editor.snapshot();
        let connected = &snapshot.instrument_terminals[&id.number()];
        assert_eq!(
            connected,
            &[true, true, false, false, false, false, false, false]
        );
        let lead = |name| json!({"type":"pin","value":{"part":id,"name":name}});
        Ok(json!([{"number":1,"port":{"type":"voltage","leads":[lead("CH1+"),lead("CH1-")]}}]))
    };
    let input = place(30, "V1:+")?;
    let output = place(60, "R1.2")?;
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(&owner, &json!({"type":"waveform"}))?;
    let a = add(&client, &start, &input)?;
    let b = add(&client, &a, &output)?;
    let first = &a["added"];
    let second = &b["added"];
    assert_ne!(first, second);
    let both = press(
        &client,
        &press(&client, &b, first, &json!("run"))?,
        second,
        &json!("run"),
    )?;
    let initial = acquire(&client, &both, first)?;
    let stopped = press(&client, &initial, first, &json!("stop"))?;
    let next = acquire(&client, &stopped, second)?;
    assert_eq!(panel(&initial)["capture"], panel(&next)["capture"]);
    for (index, expected) in [10.0, 5.0].into_iter().enumerate() {
        let capture = &next["status"]["devices"][index]["scope"]["capture"];
        let mean = number(&capture["channels"][0]["measurements"]["meanVolts"])?;
        assert!((mean - expected).abs() < 1e-8, "{mean} expected {expected}");
    }
    Ok(())
}

#[test]
fn ipc_scope_monitor_advances_on_stopped_sweep_without_replacing_capture() -> Result<(), String> {
    let (client, start, channels) = signals("waveform")?;
    let added = add(&client, &start, &channels)?;
    let id = &added["added"];
    let armed = press(&client, &added, id, &json!("single"))?;
    let frozen = acquire(&client, &armed, id)?;
    let enabled = press(
        &client,
        &frozen,
        id,
        &json!({"monitor":[true,false,false,true]}),
    )?;
    assert_eq!(panel(&enabled)["monitor"]["atPs"], json!([]));
    let first = acquire(&client, &enabled, id)?;
    let second = acquire(&client, &first, id)?;
    assert_eq!(panel(&second)["mode"], "stop");
    assert_eq!(panel(&second)["capture"], panel(&frozen)["capture"]);
    let monitor = &panel(&second)["monitor"];
    assert!(number(&monitor["atPs"][0])? > number(&panel(&first)["monitor"]["atPs"][0])?);
    assert!(monitor["channels"][1].is_null());
    let ticks = monitor["atPs"].as_array().ok_or("Missing ticks")?;
    assert!(ticks.len() > 10);
    for (i, tick) in ticks.iter().enumerate() {
        let cosine = 3.0 * (std::f64::consts::TAU * 1e-9 * number(tick)?).cos();
        assert!((number(&monitor["channels"][0][i])? - cosine).abs() < 1e-6);
        assert!((number(&monitor["channels"][3][i])? + cosine).abs() < 1e-6);
    }
    let stopped = press(
        &client,
        &second,
        id,
        &json!({"monitor":[false,false,false,false]}),
    )?;
    assert!(panel(&stopped)["monitor"].is_null());
    assert!(acquire(&client, &stopped, id).is_err());
    Ok(())
}

#[test]
fn ipc_scope_shares_the_divider_and_clock_with_a_quick_meter() -> Result<(), String> {
    let (mut workspace, v, _) = super::quick::divider("10", false);
    let owner = workspace.active_mut().interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(&owner, &json!({"type":"waveform"}))?;
    let channels = json!([{"number":1,"port":{"type":"voltage","leads":[
        {"type":"pin","value":{"part":v,"name":"+"}},
        {"type":"pin","value":{"part":v,"name":"-"}}
    ]}}]);
    let scope = add(&client, &start, &channels)?;
    let id = &scope["added"];
    let meter = client.send(&json!({"type":"add","target":target(&scope),"channels":[
        {"number":0,"port":{"type":"schematicVoltmeter","meter":v,"settings":{"mode":"dc"}}}
    ]}))?;
    let vm = &meter["added"];
    let parallel = (0.001_f64 + 1.0 / 10e6).recip();
    let expected = 10.0 * parallel / (1000.0 + parallel);
    let stopped = acquire(&client, &meter, vm)?;
    assert_eq!(panel(&stopped)["mode"], "stop");
    let running = press(&client, &stopped, id, &json!("run"))?;
    let sample = acquire(&client, &running, id)?;
    let mean = |s: &Value| number(&panel(s)["capture"]["channels"][0]["measurements"]["meanVolts"]);
    let reading = |s: &Value| number(&s["status"]["devices"][1]["quick"][0]["reading"]["volts"]);
    assert!((reading(&stopped)? - expected).abs() < 1e-8);
    assert!((mean(&sample)? - expected).abs() < 1e-8);
    assert!((reading(&sample)? - mean(&sample)?).abs() < 1e-8);
    let hold = client.send(
        &json!({"type":"hold","target":target(&sample),"instance":vm,"channel":0,"hold":true}),
    )?;
    let next = acquire(&client, &hold, id)?;
    assert_eq!(next["status"]["devices"][1]["quick"][0]["held"], true);
    assert!((reading(&next)? - expected).abs() < 1e-8);
    assert!(number(&next["status"]["lastPs"])? > number(&sample["status"]["lastPs"])?);
    let removed = client.send(&json!({"type":"remove","target":target(&next),"instance":vm}))?;
    let unloaded = acquire(&client, &removed, id)?;
    assert!((mean(&unloaded)? - 5.0).abs() < 1e-8);
    client.edit(|workspace| {
        workspace.active_mut().edit(crate::editor::Edit::Place {
            kind: "R".into(),
            at: Point::new(60, 40),
        })?;
        Ok(())
    })?;
    assert!(acquire(&client, &unloaded, id).is_err());
    Ok(())
}

#[test]
fn ipc_scope_loaded_divider_counts_active_and_stopped_inputs_exactly_once() -> Result<(), String> {
    let (mut workspace, v, _) = super::quick::divider("10", false);
    let owner = workspace.active_mut().interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(&owner, &json!({"type":"waveform"}))?;
    let channels = json!([{"number":1,"port":{"type":"voltage","leads":[
        {"type":"pin","value":{"part":v,"name":"-"}},{"type":"ground"}
    ]}}]);
    let first = add(&client, &start, &channels)?;
    let second = add(&client, &first, &channels)?;
    let a = &first["added"];
    let b = &second["added"];
    let mut reading = press(&client, &second, a, &json!("run"))?;
    let mut settings = Settings::default();
    settings.channels[0].loaded = true;
    for (n, id) in [(0, None), (1, Some(b)), (2, Some(a))] {
        if let Some(id) = id {
            reading = press(&client, &reading, id, &json!({"settings":settings}))?;
        }
        reading = acquire(&client, &reading, a)?;
        let mean = number(&panel(&reading)["capture"]["channels"][0]["measurements"]["meanVolts"])?;
        let parallel = (1.0 / 1000.0 + f64::from(n) / 1e6).recip();
        let expected = 10.0 * parallel / (1000.0 + parallel);
        assert!(
            (mean - expected).abs() < 1e-8,
            "{n} inputs measured {mean} instead of {expected}"
        );
        assert_eq!(reading["status"]["devices"][1]["scope"]["mode"], "stop");
    }
    Ok(())
}

#[test]
fn ipc_frame_archive_browses_historical_settings_and_samples_after_stop() -> Result<(), String> {
    let (client, start, channels) = signals("waveform")?;
    let added = add(&client, &start, &channels)?;
    let id = &added["added"];
    let mut s = Settings::default();
    s.acquisition.frame_limit = 2;
    s.channels[0].probe_ratio = 10.0;
    let configured = press(&client, &added, id, &json!({"settings":s}))?;
    let running = press(&client, &configured, id, &json!("recordFrames"))?;
    let captured = acquire(&client, &running, id)?;
    let stopped = press(&client, &captured, id, &json!("stop"))?;
    assert_eq!(panel(&stopped)["frames"]["reason"], "Frame limit");
    s.channels[0].probe_ratio = 1.0;
    let live = press(&client, &stopped, id, &json!({"settings":s}))?;
    let shown = press(&client, &live, id, &json!({"selectFrame":0}))?;
    assert_eq!(panel(&shown)["mode"], "stop");
    assert_eq!(
        panel(&shown)["frames"]["settings"]["channels"][0]["probeRatio"],
        10.0
    );
    assert_eq!(panel(&shown)["settings"]["channels"][0]["probeRatio"], 1.0);
    let frame = &panel(&shown)["capture"];
    assert_eq!(frame["triggerSeconds"], panel(&shown)["frames"]["times"][0]);
    assert!(number(&frame["channels"][0]["measurements"]["peakToPeakVolts"])? > 59.0);
    assert!(press(&client, &shown, id, &json!({"selectFrame":2})).is_err());
    let restored = press(&client, &shown, id, &json!("liveFrame"))?;
    assert_eq!(panel(&restored)["capture"], panel(&stopped)["capture"]);
    Ok(())
}

#[test]
fn ipc_scope_single_captures_sine_pulse_and_both_differential_polarities() -> Result<(), String> {
    let (client, start, channels) = signals("waveform")?;
    let added = add(&client, &start, &channels)?;
    let id = &added["added"];
    assert_eq!(panel(&added)["mode"], "stop");
    assert!(acquire(&client, &added, id).is_err());
    let armed = press(&client, &added, id, &json!("single"))?;
    assert_eq!(panel(&armed)["mode"], "single");
    let captured = acquire(&client, &armed, id)?;
    assert_eq!(panel(&captured)["mode"], "stop");
    assert!(acquire(&client, &captured, id).is_err());
    let capture = &panel(&captured)["capture"];
    let trigger = number(&capture["triggerSeconds"])?;
    let start = number(&capture["startSeconds"])?;
    let step = number(&capture["stepSeconds"])?;
    assert!((trigger - start - 1e-3).abs() <= step);
    assert!((trigger.rem_euclid(1e-3) - 0.75e-3).abs() <= step);
    let traces = &capture["channels"];
    let count = traces[0]["volts"].as_array().ok_or("Missing sine")?.len();
    assert!(count > 100);
    for i in 0..count {
        let t = f64::from(u32::try_from(i).map_err(|why| why.to_string())?).mul_add(step, start);
        let sine = 3.0 * (std::f64::consts::TAU * 1e3 * t).cos();
        let phase = t.rem_euclid(1e-3);
        let pulse = 5.0 * (phase.min(440e-6 - phase) / 20e-6).clamp(0.0, 1.0);
        for (channel, expected) in [sine, pulse, sine - pulse, -sine].into_iter().enumerate() {
            let actual = number(&traces[channel]["volts"][i])?;
            assert!(
                (actual - expected).abs() < 1e-7,
                "CH{} {t}s {actual} vs {expected}",
                channel + 1
            );
        }
    }
    let stored = press(&client, &captured, id, &json!("store"))?;
    let auto = press(&client, &stored, id, &json!("autoSetup"))?;
    assert_eq!(panel(&auto)["stored"], *capture);
    assert_eq!(panel(&auto)["capture"], *capture);
    let running = press(&client, &auto, id, &json!("run"))?;
    let next = acquire(&client, &running, id)?;
    assert_eq!(panel(&next)["stored"], *capture);
    assert!(number(&panel(&next)["capture"]["startSeconds"])? > start);
    let cleared = press(&client, &next, id, &json!("clearStorage"))?;
    assert!(panel(&cleared)["stored"].is_null());
    Ok(())
}

#[test]
fn ipc_scope_clock_is_shared_and_only_accepts_current_work() -> Result<(), String> {
    let (client, start, channels) = signals("waveform")?;
    let first = add(&client, &start, &channels)?;
    let second = add(&client, &first, &channels)?;
    let a = &first["added"];
    let b = &second["added"];
    let one = press(&client, &second, a, &json!("run"))?;
    let both = press(&client, &one, b, &json!("run"))?;
    let sample = acquire(&client, &both, b)?;
    let frozen = &panel(&sample)["capture"];
    assert!(frozen.is_object());
    assert_eq!(*frozen, sample["status"]["devices"][1]["scope"]["capture"]);
    let pending = client
        .edit(|workspace| {
            let destination =
                serde_json::from_value(target(&sample)).map_err(|why| why.to_string())?;
            crate::editor::instrument_ipc::ReadJob::acquire(
                workspace,
                destination,
                a.as_str().ok_or("Missing instance")?,
            )
        })?
        .execute();
    let stopped = press(&client, &sample, a, &json!("stop"))?;
    client.edit(|workspace| {
        assert!(pending.accept(workspace).is_err());
        Ok(())
    })?;
    assert_eq!(sample["status"]["lastPs"], stopped["status"]["lastPs"]);
    let next = acquire(&client, &stopped, b)?;
    assert_eq!(*frozen, panel(&next)["capture"]);
    assert_ne!(*frozen, next["status"]["devices"][1]["scope"]["capture"]);
    let removed = client.send(&json!({"type":"remove","target":target(&next),"instance":a}))?;
    assert!(acquire(&client, &removed, a).is_err());
    let other = acquire(&client, &removed, b)?;
    assert_eq!(other["status"]["devices"][0]["instance"], *b);
    client.send(&json!({"type":"stop","target":target(&other)}))?;
    assert!(acquire(&client, &other, b).is_err());
    Ok(())
}

#[test]
fn ipc_scope_checks_capabilities_connections_and_stale_controls() -> Result<(), String> {
    let (dc, start, channels) = signals("dc")?;
    assert!(add(&dc, &start, &channels).is_err());
    let (client, start, channels) = signals("waveform")?;
    let added = add(&client, &start, &json!([]))?;
    let id = &added["added"];
    for control in ["run", "single", "store", "autoSetup"] {
        assert!(press(&client, &added, id, &json!(control)).is_err());
    }
    let update = |status: &Value, probes: Value| {
        client
            .send(&json!({"type":"update","target":target(status),"instance":id,"channels":probes}))
    };
    let mut bad = channels[0].clone();
    bad["number"] = json!(5);
    assert!(update(&added, json!([bad])).is_err());
    bad["number"] = json!(1);
    bad["port"]["type"] = json!("drive");
    bad["port"]["element"] = json!({"unit":"Ohm","value":1000.0});
    assert!(update(&added, json!([bad])).is_err());
    let connected = update(&added, json!([channels[0]]))?;
    assert!(press(&client, &added, id, &json!("run")).is_err());
    assert!(press(&client, &connected, id, &json!("single")).is_err());
    let mut settings = panel(&connected)["settings"].clone();
    settings["secondsPerDiv"] = json!(0);
    assert!(press(&client, &connected, id, &json!({"settings":settings})).is_err());
    settings["secondsPerDiv"] = json!(0.0001);
    settings["trigger"]["source"] = json!(2);
    let configured = press(&client, &connected, id, &json!({"settings":settings}))?;
    let running = press(&client, &configured, id, &json!("run"))?;
    let read = acquire(&client, &running, id)?;
    let traces = &panel(&read)["capture"]["channels"];
    assert!(traces[2].is_object());
    assert!(traces[0].is_null());
    let stopped = press(&client, &read, id, &json!("stop"))?;
    let stored = press(&client, &stopped, id, &json!("store"))?;
    let open = update(&stored, json!([]))?;
    assert_eq!(panel(&open)["settings"], settings);
    assert_eq!(panel(&open)["stored"], panel(&read)["capture"]);
    assert!(panel(&open)["capture"].is_null());
    assert!(press(&client, &open, id, &json!("run")).is_err());
    Ok(())
}
