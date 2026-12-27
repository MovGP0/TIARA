use super::*;
use tiara_instrument_logic_analyzer::{Kind, Settings as Analyzer};
use tiara_instrument_oscilloscope::Settings as Scope;

struct Bench {
    client: Client,
    live: Value,
    ports: Value,
    scope: Value,
    lane: Value,
}

fn pair(number: u16, part: &Value, positive: &str, negative: &str) -> Value {
    let pin = |name: &str| json!({"type":"pin","value":{"part":part,"name":name}});
    json!({"number":number,"port":{"type":"voltage","leads":[pin(positive),pin(negative)]}})
}

// Place all three instruments on one sheet. Give both SY pairs real 50 Ω
// terminations. D0 and CH1 sense the same loaded node via virtual labels.
fn bench() -> Result<Bench, String> {
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    let mut ports = place_generator(editor, 0)?;
    let part = ports[0]["port"]["leads"][0]["value"]["part"].clone();
    let label = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|p| p.kind == "FunctionGenerator")
        .ok_or("Missing generator")?
        .label
        .clone();
    for y in [23, 35] {
        let sheet = &mut editor.sheet;
        sheet.place_pinned_with_value("R", Point::new(45, y), definition("R").0, "50");
        sheet.draw_wire(Point::new(36, y), Point::new(42, y), WireKind::Wire);
        sheet.draw_wire(Point::new(48, y), Point::new(51, y), WireKind::Wire);
        sheet.draw_wire(Point::new(36, y + 2), Point::new(51, y + 2), WireKind::Wire);
        for row in [y, y + 2] {
            sheet.place_pinned_with_value("GND", Point::new(51, row), definition("GND").0, "");
        }
    }
    let mut instruments = Vec::new();
    for (kind, x, y) in [("LogicAnalyzer", 70, 31), ("Oscilloscope", 100, 30)] {
        let placed = editor.edit(crate::editor::Edit::Place {
            kind: kind.into(),
            at: Point::new(x, y),
        })?;
        instruments.push(json!(placed.parts.last().ok_or("Missing receiver")?.id));
    }
    for (x, y, pin) in [
        (64, 23, "SY1+"),
        (94, 23, "SY1+"),
        (94, 25, "SY1-"),
        (24, 29, "CH1+"),
        (24, 31, "CH1-"),
    ] {
        let id = editor
            .sheet
            .draw_wire(Point::new(x, y), Point::new(x - 3, y), WireKind::Wire)
            .ok_or("Missing tap")?;
        editor
            .sheet
            .set_virtual_label(ConnectionEnd { id, pin: None }, &format!("{label}:{pin}"))?;
    }
    ports.as_array_mut().ok_or("Missing channels")?.extend([
        pair(3, &part, "CNT+", "CNT-"),
        pair(4, &part, "SY1+", "SY1-"),
        pair(5, &part, "SY2+", "SY2-"),
    ]);
    let scope = pair(1, &instruments[1], "CH1+", "CH1-");
    let lane = json!({"number":1,"port":{"type":"voltage","leads":[
        {"type":"pin","value":{"part":instruments[0],"name":"D0"}},{"type":"ground"}]}});
    let owner = editor.interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(&owner, &json!({"type":"waveform"}))?;
    let mut settings = Settings::default();
    for ch in &mut settings.channels {
        ch.shape = Shape::Square;
        ch.frequency_hz = 100_000.;
        ch.duty_percent = 25.;
        ch.phase_degrees = 0.;
    }
    let added = add(&client, &start, &ports, &settings)?;
    let id = &added["added"];
    let first = control(&client, &added, id, &enable(1))?;
    let live = control(&client, &first, id, &enable(2))?;
    assert_eq!(generator(&live)["syncConnected"], json!([true, true]));
    Ok(Bench {
        client,
        live,
        ports,
        scope,
        lane,
    })
}

fn sync(channel: u16, enabled: bool, inverted: bool, delay: f64) -> Value {
    json!({"syncOutput":{"channel":channel,"output":{
        "enabled":enabled,"inverted":inverted,"delaySeconds":delay}}})
}

#[test]
fn ipc_generator_sync_triggers_placed_analyzer_and_scope_on_the_same_delayed_edge()
-> Result<(), String> {
    let Bench {
        client,
        live,
        scope,
        lane,
        ..
    } = bench()?;
    let id = &live["status"]["devices"][0]["instance"];
    let delayed = control(&client, &live, id, &sync(1, true, false, 200e-9))?;
    let mut scope_settings = Scope {
        seconds_per_div: 1e-6,
        ..Scope::default()
    };
    scope_settings.trigger.level_volts = 1.4;
    let added = client.send(&json!({"type":"addScope","target":target(&delayed),
        "channels":[scope],"settings":scope_settings}))?;
    let armed = client.send(&json!({"type":"scope","target":target(&added),"instance":added["added"],"control":"single"}))?;
    let mut analyzer = Analyzer::default();
    analyzer.trigger.kind = Kind::Rising;
    let added = client.send(&json!({"type":"addAnalyzer","target":target(&armed),"channels":[lane],"settings":analyzer}))?;
    let active = client.send(&json!({"type":"analyzer","target":target(&added),"instance":added["added"],"control":"single"}))?;
    let reply = client
        .send(&json!({"type":"acquire","target":target(&active),"instance":added["added"]}))?;
    let logic = &reply["status"]["devices"][2]["analyzer"];
    assert_eq!(logic["mode"], "stop");
    // 10 µs period plus 200 ns delay. Capture needs five divisions of prehistory.
    assert_eq!(logic["capture"]["triggerPs"], 10_200_000);
    let edges = &logic["capture"]["channels"][0];
    assert_eq!(edges[1], json!({"atPs":10_200_000,"level":"high"}));
    assert_eq!(edges[2], json!({"atPs":15_200_000,"level":"low"}));
    let analog = capture(&reply)["triggerSeconds"]
        .as_f64()
        .ok_or("Missing analog trigger")?;
    assert!((analog - 10.2e-6).abs() <= 20e-9, "{analog}");
    Ok(())
}

#[test]
fn ipc_generator_sync_settings_are_independent_and_survive_connector_changes() -> Result<(), String>
{
    let Bench {
        client,
        live,
        ports,
        ..
    } = bench()?;
    let id = &live["status"]["devices"][0]["instance"];
    for invalid in [
        sync(0, true, false, 0.),
        sync(1, true, false, -1e-9),
        sync(2, true, true, 11e-6),
    ] {
        assert!(control(&client, &live, id, &invalid).is_err());
    }
    let inverted = control(&client, &live, id, &sync(2, true, true, 0.))?;
    let mut probes = json!([ports[3], ports[4]]);
    probes[0]["number"] = json!(1);
    probes[1]["number"] = json!(2);
    let added = client.send(&json!({"type":"add","target":target(&inverted),"channels":probes}))?;
    let check = |status: &Value, tick: u64, expected: [f64; 2]| -> Result<(), String> {
        let reply = client.send(&json!({"type":"read","target":target(status),"ticks":[tick]}))?;
        let values = samples(&reply, &added["added"], &[tick])?;
        for (v, wanted) in values[0].iter().zip(expected) {
            assert!(
                (v - wanted).abs() < 1e-9,
                "{tick}: {values:?} vs {expected:?}"
            );
        }
        Ok(())
    };
    check(&added, 1_000_000, [2.5, 0.])?;
    check(&added, 4_000_000, [2.5, 0.])?;
    check(&added, 6_000_000, [0., 2.5])?;
    let counting = control(&client, &added, id, &json!({"counter":"run"}))?;
    assert_eq!(generator(&counting)["syncAvailable"], json!([true, false]));
    assert!(control(&client, &counting, id, &sync(2, true, false, 0.)).is_err());
    check(&counting, 7_000_000, [0., 0.])?;
    let stopped = control(&client, &counting, id, &json!({"counter":"stop"}))?;
    check(&stopped, 8_000_000, [0., 0.])?;
    let off = control(&client, &stopped, id, &json!({"counter":"off"}))?;
    check(&off, 9_000_000, [0., 2.5])?;
    let disabled = control(&client, &off, id, &sync(1, false, false, 0.))?;
    check(&disabled, 11_000_000, [0., 0.])?;
    let legacy = client.send(&json!({"type":"update","target":target(&disabled),"instance":id,"channels":[ports[0],ports[1]]}))?;
    assert_eq!(generator(&legacy)["enabled"], json!([true, true]));
    assert_eq!(generator(&legacy)["syncConnected"], json!([false, false]));
    check(&legacy, 16_000_000, [0., 0.])?;
    let restored = client
        .send(&json!({"type":"update","target":target(&legacy),"instance":id,"channels":ports}))?;
    check(&restored, 17_000_000, [0., 2.5])?;
    Ok(())
}
