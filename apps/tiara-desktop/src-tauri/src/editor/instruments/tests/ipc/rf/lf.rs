use super::*;

fn reading(data: &Value, index: usize, channel: u16, volts: f64) -> Result<(), String> {
    let sample = data["frames"][index]["readings"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["channel"] == channel))
        .ok_or_else(|| format!("Missing channel {channel}: {data}"))?;
    level(&sample["volts"], volts, 1e-8)
}

#[test]
fn ipc_rf_lf_drives_placed_pins_alone_and_alongside_carrier() -> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    let placed = editor.edit(crate::editor::Edit::Place {
        kind: "RFGenerator".into(),
        at: Point::new(10, 20),
    })?;
    let part = placed.parts.last().ok_or("Missing source")?.id;
    let sheet = &mut editor.sheet;
    for y in [17, 19] {
        sheet.place_pinned_with_value("R", Point::new(26, y), definition("R").0, "50");
        sheet.draw_wire(Point::new(16, y), Point::new(23, y), WireKind::Wire);
        sheet.draw_wire(Point::new(29, y), Point::new(33, y), WireKind::Wire);
    }
    for y in [21, 23] {
        sheet.draw_wire(Point::new(16, y), Point::new(33, y), WireKind::Wire);
    }
    for y in [17, 19, 21, 23] {
        sheet.place_pinned_with_value("GND", Point::new(33, y), definition("GND").0, "");
    }
    assert_eq!(
        editor.snapshot().instrument_terminals[&part.number()],
        [true; 4]
    );
    let owner = editor.interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(&owner, &json!({"type":"waveform"}))?;
    let pin = |name| json!({"type":"pin","value":{"part":part,"name":name}});
    let pair =
        |number, a, b| json!({"number":number,"port":{"type":"voltage","leads":[pin(a),pin(b)]}});
    let lf = pair(2, "LF+", "LF-");
    let mut settings = Settings::default();
    settings.lf.frequency_hz = 200_000.;
    let added=client.send(&json!({"type":"addRf","target":target(&start),"settings":settings,"channels":[pair(1,"+","-"),lf]}))?;
    let id = &added["added"];
    let on = switch(&client, &added, id, &json!({"lfOutput":true}))?;
    assert_eq!(on["status"]["devices"][0]["rf"]["enabled"], false);
    let data = client
        .send(&json!({"type":"read","target":target(&on),"ticks":[0,1_250_000]}))
        .map_err(|why| format!("LF only: {why}"))?;
    reading(&data, 1, 2, 1.)?;
    let both = switch(&client, &on, id, &json!({"output":true}))?;
    let data = client
        .send(&json!({"type":"read","target":target(&both),"ticks":[1_500_000,3_750_000]}))
        .map_err(|why| format!("LF and RF: {why}"))?;
    reading(&data, 0, 1, 0.1)?;
    reading(&data, 1, 2, -1.)?;
    let only = client
        .send(&json!({"type":"update","target":target(&both),"instance":id,"channels":[lf]}))?;
    let panel = &only["status"]["devices"][0]["rf"];
    assert_eq!(panel["enabled"], false);
    assert_eq!(panel["lfEnabled"], true);
    settings.lf.frequency_hz = 0.;
    settings.lf.volts = -2.;
    let dc = switch(&client, &only, id, &json!({"settings":settings}))?;
    let data = client.send(&json!({"type":"read","target":target(&dc),"ticks":[4_000_000]}))?;
    reading(&data, 0, 2, -2.)
}
