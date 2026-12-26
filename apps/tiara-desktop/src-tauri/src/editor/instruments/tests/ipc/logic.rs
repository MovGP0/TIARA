use super::*;
use tiara_instrument_logic_analyzer::Settings as Analyzer;
use tiara_instrument_pattern_generator::Settings;

#[test]
fn ipc_pattern_pod_drives_and_releases_a_connected_voltage_divider() -> Result<(), String> {
    use tiara_instrument_pattern_generator::{Parity, Protocol};
    let mut workspace = Workspace::default();
    let owner = workspace.new_document(true).interactive_owner;
    let mut lead = voltage(output(workspace.active_mut())?);
    lead["number"] = json!(1);
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(&owner, &json!({"type":"waveform"}))?;
    let probe = client.send(&json!({"type":"add","target":target(&start),"channels":[lead]}))?;
    let mut settings = Settings::default();
    settings.lanes[0].bits = "01XZ".into();
    let panel = add_pattern(&client, &probe, &json!([lead]), &settings)?;
    let id = &panel["added"];
    let control = |status: &Value, command: Value| {
        client.send(
            &json!({"type":"pattern","target":target(status),"instance":id,"control":command}),
        )
    };
    assert!(run(&client, &panel, id).is_err());
    settings.lanes[0].bits = "01Z1".into();
    settings.pod.digital_v = 2.5;
    let edited = control(&panel, json!({"settings":settings}))?;
    assert_eq!(
        edited["status"]["devices"][1]["pattern"]["settings"]["pod"]["analogV"],
        2.5
    );
    let running = run(&client, &edited, id)?;
    let other = add_pattern(&client, &running, &json!([lead]), &settings)?;
    assert!(run(&client, &other, &other["added"]).is_err());
    let check = |status: &Value, ticks: &[u64], expected: &[f64]| -> Result<(), String> {
        let reply = client.send(&json!({"type":"read","target":target(status),"ticks":ticks}))?;
        for (i, &v) in expected.iter().enumerate() {
            let actual = reply["frames"][i]["readings"]
                .as_array()
                .and_then(|readings| readings.iter().find(|r| r["instance"] == probe["added"]))
                .and_then(|reading| reading["volts"].as_f64())
                .ok_or("Missing independent voltage probe")?;
            assert!(
                (actual - v).abs() < 1e-8,
                "tick {}: {actual} vs {v}",
                ticks[i]
            );
        }
        Ok(())
    };
    check(
        &other,
        &[0, 999_999, 1_000_000, 2_000_000, 3_000_000],
        &[0., 0., 2.5, 5., 2.5],
    )?;
    let stopped = control(&other, json!("stop"))?;
    check(&stopped, &[3_000_001], &[5.])?;
    settings.protocol = Protocol::Rs232 {
        tx: 0,
        data_bits: 8,
        parity: Parity::None,
        stop_halves: 2,
    };
    settings.pod.rs232_v = 4.;
    let serial = control(&stopped, json!({"settings":settings}))?;
    let live = run(&client, &serial, id)?;
    check(&live, &[3_000_002, 4_000_001], &[-4., 4.])?;
    let disconnected = client
        .send(&json!({"type":"update","target":target(&live),"instance":id,"channels":[]}))?;
    check(&disconnected, &[4_000_002], &[5.])?;
    Ok(())
}

#[test]
fn ipc_pattern_bursts_are_armed_per_generator_and_keep_data_and_clock_wiring() -> Result<(), String>
{
    use tiara_instrument_pattern_generator::{Protocol, Schedule, Trigger};
    let mut workspace = Workspace::default();
    *workspace.active_mut() = crate::editor::digital::tests::fixture_editor();
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/adder.tsc");
    let owner = workspace.active_mut().open(&path)?.interactive_owner;
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let initial = client.start(
        &owner,
        &json!({"type":"digital","endSeconds":10e-6,"ideal":true}),
    )?;
    let inputs = &initial["status"]["editableInputs"];
    let line = |number, i: usize| json!({"number":number,"port":{"type":"logic","terminal":inputs[i]["terminal"]}});
    let mut settings = Settings {
        schedule: Schedule::Burst {
            source: Trigger::Manual,
        },
        ..Settings::default()
    };
    settings.lanes[0].kind = tiara_instrument_pattern_generator::Kind::Alternating;
    let first = add_pattern(&client, &initial, &json!([line(1, 0)]), &settings)?;
    let id = &first["added"];
    let event = |status: &Value, source: &str, seconds| {
        client.send(&json!({
        "type":"pattern","target":target(status),"instance":id,"control":{"trigger":{ "source":source, "seconds":seconds }}
    }))
    };
    assert!(event(&first, "manual", 0.0).is_err());
    let armed = run(&client, &first, id)?;
    assert!(event(&armed, "external", 0.0).is_err());
    let triggered = event(&armed, "manual", 1e-6)?;
    assert!(event(&triggered, "manual", 2e-6).is_err());
    let retriggered = event(&triggered, "manual", 6e-6)?;
    let mut parallel = Settings {
        protocol: Protocol::Parallel {
            clock: 1,
            phase: 0,
            msb_first: false,
            mask: None,
            tri_state: 0,
        },
        schedule: Schedule::Auto {
            interval_seconds: 1e-6,
        },
        repeats: 0,
        ..Settings::default()
    };
    parallel.memory.words.insert(0, 0xabcd);
    let other = add_pattern(&client, &retriggered, &json!([line(18, 1)]), &parallel)?;
    let active = run(&client, &other, &other["added"])?;
    let reply = client.send(&json!({"type":"read","target":target(&active),
        "ticks":[0,1_000_000,2_000_000,5_000_000,6_000_000,7_000_000]}))?;
    for (i, (a, b)) in [
        ("highImpedance", "high"),
        ("low", "low"),
        ("high", "high"),
        ("highImpedance", "low"),
        ("low", "high"),
        ("high", "low"),
    ]
    .into_iter()
    .enumerate()
    {
        let readings = &reply["frames"][i]["readings"];
        assert_eq!(readings[0]["level"], a);
        assert_eq!(readings[1]["level"], b);
    }
    let stopped = client
        .send(&json!({"type":"pattern","target":target(&active),"instance":id,"control":"stop"}))?;
    let rearmed = run(&client, &stopped, id)?;
    assert_eq!(
        rearmed["status"]["devices"][0]["pattern"]["events"],
        json!([])
    );
    let reply =
        client.send(&json!({"type":"read","target":target(&rearmed),"ticks":[2_000_000]}))?;
    assert_eq!(reply["frames"][0]["readings"][0]["level"], "highImpedance");
    Ok(())
}

fn arm(
    client: &Client,
    status: &Value,
    channels: &Value,
    settings: &Analyzer,
) -> Result<(Value, Value), String> {
    let panel=client.send(&json!({"type":"addAnalyzer","target":target(status),"settings":settings,"channels":channels}))?;
    let id = panel["added"].clone();
    let active = client.send(
        &json!({"type":"analyzer","target":target(&panel),"instance":id,"control":"single"}),
    )?;
    Ok((active, id))
}

#[test]
fn ipc_analyzer_single_expands_the_window_and_preserves_a_stopped_capture() -> Result<(), String> {
    let (client, start, output) = fixed()?;
    let mut settings = Analyzer::default();
    let (armed, id) = arm(&client, &start, &json!([output]), &settings)?;
    let request = json!({"type":"acquire","target":target(&armed),"instance":id});
    let frame = client.send(&request)?;
    let panel = &frame["status"]["devices"][0]["analyzer"];
    assert_eq!(panel["mode"], "stop");
    assert_eq!(panel["capture"]["endPs"], 10_000_000);
    assert_eq!(panel["capture"]["channels"][0][0]["level"], "high");
    assert!(client.send(&request).is_err());
    settings.cursors.enabled = true;
    settings.cursors.time_div = [-3.0, 2.0];
    let moved = client.send(&json!({
        "type":"analyzer","target":target(&frame),"instance":id,"control":{"settings":settings}
    }))?;
    let stopped = &moved["status"]["devices"][0]["analyzer"];
    assert_eq!(stopped["capture"], panel["capture"]);
    assert_eq!(stopped["settings"]["cursors"], json!(settings.cursors));
    let reset = client.send(
        &json!({"type":"analyzer","target":target(&moved),"instance":id,"control":"reset"}),
    )?;
    assert!(reset["status"]["devices"][0]["analyzer"]["capture"].is_null());
    let open = client
        .send(&json!({"type":"update","target":target(&reset),"instance":id,"channels":[]}))?;
    assert!(
        client
            .send(&json!({"type":"analyzer","target":target(&open),"instance":id,"control":"run"}))
            .is_err()
    );
    Ok(())
}

#[test]
fn ipc_analyzer_and_pattern_run_the_half_adder() -> Result<(), String> {
    use tiara_simulation::digital_solver::timing;
    let mut workspace = Workspace::default();
    *workspace.active_mut() = crate::editor::digital::tests::fixture_editor();
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/adder.tsc");
    let owner = workspace.active_mut().open(&path)?.interactive_owner;
    let document = workspace.active_mut().sheet.document();
    let original = timing::analyze(document, &|_| None, 1e-6, true)?;
    let nets = tiara_circuit::netlist::nets(document);
    let mut channels = Vec::new();
    for (index, lane) in original.lanes.iter().enumerate() {
        let net = nets
            .iter()
            .find(|n| n.number == lane.net)
            .ok_or("Missing half adder net")?;
        let wire = document
            .wires()
            .iter()
            .find(|wire| net.holds(wire.from))
            .ok_or("Missing half adder wire")?;
        channels.push(json!({"number":index+1,"port":{"type":"logic","terminal":{"type":"wire","value":wire.id}}}));
    }
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(
        &owner,
        &json!({"type":"digital","endSeconds":1e-6,"ideal":true}),
    )?;
    let generator = add_pattern(
        &client,
        &start,
        &json!(&channels[..2]),
        &Settings::default(),
    )?;
    let active = run(&client, &generator, &generator["added"])?;
    let mut settings = Analyzer::default();
    settings.channels[0].group = 1;
    settings.channels[1].group = 1;
    let (armed, id) = arm(&client, &active, &json!(channels), &settings)?;
    let reply = client.send(&json!({"type":"acquire","target":target(&armed),"instance":id}))?;
    let capture = &reply["status"]["devices"][1]["analyzer"]["capture"];
    let sum = &capture["channels"][2];
    let carry = &capture["channels"][3];
    assert_eq!(sum[1], json!({"atPs":1_000_000,"level":"high"}));
    assert_eq!(sum[2], json!({"atPs":3_000_000,"level":"low"}));
    assert_eq!(carry[1], json!({"atPs":3_000_000,"level":"high"}));
    assert_eq!(capture["buses"][0]["words"][3]["bits"], "11");
    // Match the sum's first completed positive pulse, then remain stopped.
    settings.trigger.kind = tiara_instrument_logic_analyzer::Kind::Pulse;
    settings.trigger.source = 2;
    settings.trigger.timing.lower_ps = 1_500_000;
    settings.position_div = -5.0;
    let configured=client.send(&json!({"type":"analyzer","target":target(&reply),"instance":id,"control":{"settings":settings}}))?;
    let single = client.send(
        &json!({"type":"analyzer","target":target(&configured),"instance":id,"control":"single"}),
    )?;
    let done = client.send(&json!({"type":"acquire","target":target(&single),"instance":id}))?;
    let panel = &done["status"]["devices"][1]["analyzer"];
    assert_eq!(panel["capture"]["triggerPs"], 3_000_000);
    assert_eq!(panel["mode"], "stop");
    assert!(
        client
            .send(&json!({"type":"acquire","target":target(&done),"instance":id}))
            .is_err()
    );
    // Sample D1 (0011) on the two rising edges of D0 (0101).
    let mut profile = json!(settings);
    profile["serial"] = json!({
        "bus":{"protocol":"spi","clock":0,"mosi":1,"miso":null,"select":null,
            "activeLow":true,"timeoutPs":3_000_000,"falling":false,"width":2,"lsb":false},
        "on":"mosi","compare":"equal","value":1
    });
    let configured = client.send(&json!({
        "type":"analyzer","target":target(&done),"instance":id,"control":{"settings":profile}
    }))?;
    let single = client.send(
        &json!({"type":"analyzer","target":target(&configured),"instance":id,"control":"single"}),
    )?;
    let done = client.send(&json!({"type":"acquire","target":target(&single),"instance":id}))?;
    let panel = &done["status"]["devices"][1]["analyzer"];
    assert_eq!(panel["mode"], "stop");
    let capture = &panel["capture"];
    assert_eq!(capture["triggerPs"], 3_000_000);
    assert_eq!(capture["events"][0]["kind"], "MOSI");
    assert_eq!(capture["events"][0]["startPs"], 1_000_000);
    assert_eq!(capture["events"][0]["endPs"], capture["triggerPs"]);
    assert_eq!(capture["events"][0]["value"], 1);
    Ok(())
}

fn fixed() -> Result<(Client, Value, Value), String> {
    let (editor, library, part) = crate::editor::digital::tests::grounded_nand();
    let mut workspace = Workspace::default();
    *workspace.active_mut() = editor;
    let owner = workspace.snapshot().interactive_owner;
    let client = Client::new(workspace, library)?;
    let start = client.start(
        &owner,
        &json!({"type":"digital","endSeconds":1e-6,"ideal":true}),
    )?;
    let pin = json!({"type":"pin","value":{"part":part,"name":"Y"}});
    let channel = json!({"number":1,"port":{"type":"logic","terminal":pin}});
    Ok((client, start, channel))
}

fn add_pattern(
    client: &Client,
    status: &Value,
    channels: &Value,
    settings: &Settings,
) -> Result<Value, String> {
    client.send(&json!({"type":"addPattern","target":target(status),"channels":channels,"settings":settings}))
}

fn run(client: &Client, status: &Value, id: &Value) -> Result<Value, String> {
    client.send(&json!({"type":"pattern","target":target(status),"instance":id,"control":"run"}))
}

#[test]
fn ipc_pattern_rejects_non_input_and_unmapped_run() -> Result<(), String> {
    let (client, start, output) = fixed()?;
    assert_eq!(start["status"]["editableInputs"], json!([]));
    let settings = Settings::default();
    assert!(add_pattern(&client, &start, &json!([output]), &settings).is_err());
    let disconnected = add_pattern(&client, &start, &json!([]), &settings)?;
    assert_eq!(
        disconnected["status"]["devices"][0]["pattern"]["running"],
        false
    );
    assert!(run(&client, &disconnected, &disconnected["added"]).is_err());
    Ok(())
}

#[test]
fn ipc_pattern_uses_pulse_inputs_and_preserves_four_levels() -> Result<(), String> {
    let mut workspace = Workspace::default();
    *workspace.active_mut() = crate::editor::digital::tests::fixture_editor();
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/adder.tsc");
    let owner = workspace.active_mut().open(&path)?.interactive_owner;
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(
        &owner,
        &json!({"type":"digital","endSeconds":5e-6,"ideal":true}),
    )?;
    let inputs = &start["status"]["editableInputs"];
    assert_eq!(inputs.as_array().map(Vec::len), Some(2));
    let line = json!({"number":1,"port":{"type":"logic","terminal":inputs[0]["terminal"]}});
    let mut settings = Settings::default();
    settings.lanes[0].bits = "01XZ".into();
    let first = add_pattern(&client, &start, &json!([line]), &settings)?;
    let id = &first["added"];
    let active = run(&client, &first, id)?;
    let second = add_pattern(&client, &active, &json!([line]), &settings)?;
    assert!(run(&client, &second, &second["added"]).is_err());
    let request = json!({"type":"read","target":target(&second),"ticks":[0,999_999,1_000_000,2_000_000,3_000_000,4_000_000]});
    let reply = client.send(&request)?;
    for (i, expected) in [
        "low",
        "low",
        "high",
        "dontCare",
        "highImpedance",
        "highImpedance",
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(reply["frames"][i]["readings"][0]["level"], expected);
    }
    assert!(client.send(&request).is_err());
    let stopped = client
        .send(&json!({"type":"pattern","target":target(&second),"instance":id,"control":"stop"}))?;
    let baseline =
        client.send(&json!({"type":"read","target":target(&stopped),"ticks":[1_000_000]}))?;
    assert_eq!(baseline["frames"][0]["readings"][0]["level"], "low");
    let removed = client
        .send(&json!({"type":"update","target":target(&stopped),"instance":id,"channels":[]}))?;
    assert!(run(&client, &removed, id).is_err());
    Ok(())
}

#[test]
fn ipc_logic_samples_the_same_divider_with_two_independent_thresholds() -> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    let mut low = voltage(output(workspace.active_mut())?);
    low["number"] = json!(1);
    let mut high = low.clone();
    high["number"] = json!(9);
    let owner = workspace.active_mut().interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let status = client.start(&owner, &json!({"type":"waveform"}))?;
    let mut settings = Analyzer::default();
    settings.channels[0].threshold_volts = 4.99;
    settings.channels[8].threshold_volts = 5.01;
    let (active, id) = arm(&client, &status, &json!([low, high]), &settings)?;
    let reply = client.send(&json!({"type":"acquire","target":target(&active),"instance":id}))?;
    let panel = &reply["status"]["devices"][0]["analyzer"];
    assert_eq!(panel["mode"], "stop");
    assert_eq!(panel["capture"]["channels"][0][0]["level"], "high");
    assert_eq!(panel["capture"]["channels"][8][0]["level"], "low");
    assert_eq!(panel["capture"]["endPs"], 10_000_000);
    assert!(
        client
            .send(&json!({"type":"acquire","target":target(&reply),"instance":id}))
            .is_err()
    );
    Ok(())
}
