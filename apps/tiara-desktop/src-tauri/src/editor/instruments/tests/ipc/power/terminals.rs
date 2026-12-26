use super::*;
use crate::editor::Edit;

fn press(client: &Client, frame: &Value, id: &Value, command: &Value) -> Result<Value, String> {
    client.send(&json!({"type":"load","target":target(frame),"instance":id,"control":command}))
}

fn panel(frame: &Value) -> &Value {
    &frame["status"]["devices"][1]["load"]
}

#[test]
fn ipc_placed_load_short_releases_to_cr_and_respects_both_protection_and_compliance()
-> Result<(), String> {
    let (client, added, id) = super::limits::placed()?;
    let mut profile = panel(&added)["settings"].clone();
    profile["mode"] = json!("cr");
    profile["ohms"] = json!(50.);
    let set = press(&client, &added, &id, &json!({"settings":profile}))?;
    assert!(press(&client, &set, &id, &json!({"short":true})).is_err());
    let on = press(&client, &set, &id, &json!({"all":true}))?;
    let short = press(&client, &on, &id, &json!({"short":true}))?;
    let live = acquire(&client, &short, &id)?;
    assert_eq!(panel(&live)["short"], true);
    assert_eq!(panel(&live)["readings"][0]["state"], "short");
    near(
        &panel(&live)["readings"][0]["amperes"],
        1. / (1. + 0.025 / 100.),
    )?;
    let release = press(&client, &live, &id, &json!({"short":false}))?;
    let restored = acquire(&client, &release, &id)?;
    near(&panel(&restored)["readings"][0]["amperes"], 5. / 50.)?;
    assert_eq!(panel(&restored)["settings"], profile);
    profile["ocpAmperes"] = json!(0.5);
    let limited = press(&client, &restored, &id, &json!({"settings":profile}))?;
    let again = press(&client, &limited, &id, &json!({"short":true}))?;
    let tripped = acquire(&client, &again, &id)?;
    assert_eq!(panel(&tripped)["readings"][0]["trip"], "ocp");
    assert_eq!(panel(&tripped)["short"], false);
    assert_eq!(panel(&tripped)["enabled"][0], false);
    Ok(())
}

#[test]
fn ipc_placed_load_remote_sense_measures_at_source_and_rejects_reversed_or_open_leads()
-> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    let placed = editor.edit(Edit::Place {
        kind: "ElectronicLoad".into(),
        at: Point::new(24, 20),
    })?;
    let part = placed.parts.last().ok_or("Missing load")?.id;
    let sheet = &mut editor.sheet;
    sheet.place_pinned_with_value("R", Point::new(10, 19), definition("R").0, "1");
    sheet.place_pinned_with_value("GND", Point::new(7, 23), definition("GND").0, "");
    for (a, b, c, d) in [
        (7, 19, 7, 17),
        (7, 17, 18, 17),
        (13, 19, 18, 19),
        (18, 21, 7, 21),
        (7, 21, 7, 23),
        (7, 23, 18, 23),
    ] {
        sheet.draw_wire(Point::new(a, b), Point::new(c, d), WireKind::Wire);
    }
    assert_eq!(
        editor.snapshot().instrument_terminals[&part.number()],
        [true; 4]
    );
    let owner = editor.interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let ready = client.start(&owner, &json!({"type":"dc"}))?;
    let pin = |name| json!({"type":"pin","value":{"part":part,"name":name}});
    let pair = |number, first, second| json!({"number":number,"port":{"type":"voltage","leads":[pin(first),pin(second)]}});
    let supply = add_supply(&client, &ready, &json!([pair(1, "S+", "S-")]))?;
    let on = control(&client, &supply, &supply["added"], &json!({"all":true}))?;
    let force = pair(1, "+", "-");
    let mut settings = LoadSettings {
        amperes: 0.25,
        remote_sense: true,
        ..LoadSettings::default()
    };
    let added = client.send(
        &json!({"type":"addLoad","target":target(&on),"settings":settings,"channels":[force]}),
    )?;
    let id = &added["added"];
    assert!(press(&client, &added, id, &json!({"all":true})).is_err());
    let connect = |frame: &Value, sense: &Value| {
        client.send(
            &json!({"type":"update","target":target(frame),"instance":id,"channels":[force,sense]}),
        )
    };
    let wired = connect(&added, &pair(2, "S+", "S-"))?;
    let sample = |frame: &Value| {
        acquire(
            &client,
            &press(&client, frame, id, &json!({"all":true}))?,
            id,
        )
    };
    let remote = sample(&wired)?;
    near(&panel(&remote)["readings"][0]["volts"], 5.)?;
    near(
        &remote["status"]["devices"][0]["supply"]["readings"][0]["amperes"],
        0.25,
    )?;
    let off = press(&client, &remote, id, &json!({"all":false}))?;
    settings.remote_sense = false;
    let local = sample(&press(&client, &off, id, &json!({"settings":settings}))?)?;
    near(&panel(&local)["readings"][0]["volts"], 4.75)?;
    let swapped = connect(&local, &pair(2, "S-", "S+"))?;
    assert_eq!(panel(&swapped)["enabled"][0], false);
    settings.remote_sense = true;
    let reversed = sample(&press(
        &client,
        &swapped,
        id,
        &json!({"settings":settings}),
    )?)?;
    assert_eq!(panel(&reversed)["readings"][0]["trip"], "reverse");
    Ok(())
}
