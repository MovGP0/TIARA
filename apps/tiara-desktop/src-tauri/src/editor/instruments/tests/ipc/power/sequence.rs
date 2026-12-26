use super::*;
use crate::editor::Edit;

pub(super) fn placed() -> Result<(Client, Value, Value), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    let placed = editor.edit(Edit::Place {
        kind: "PowerSupply".into(),
        at: Point::new(10, 20),
    })?;
    let part = placed.parts.last().ok_or("Missing placed power supply")?;
    let id = part.id;
    let sheet = &mut editor.sheet;
    let mut channels = Vec::new();
    for (number, y, ohms) in [(1, 15, "10"), (2, 19, "20"), (3, 23, "50")] {
        sheet.place_pinned_with_value("R", Point::new(26, y), definition("R").0, ohms);
        sheet.place_pinned_with_value("GND", Point::new(33, y + 2), definition("GND").0, "");
        for (x1, y1, x2, y2) in [
            (16, y, 23, y),
            (29, y, 33, y),
            (33, y, 33, y + 2),
            (16, y + 2, 33, y + 2),
        ] {
            sheet.draw_wire(Point::new(x1, y1), Point::new(x2, y2), WireKind::Wire);
        }
        let lead =
            |sign| json!({"type":"pin","value":{"part":id,"name":format!("CH{number}{sign}")}});
        channels
            .push(json!({"number":number,"port":{"type":"voltage","leads":[lead("+"),lead("-")]}}));
    }
    assert_eq!(
        editor.snapshot().instrument_terminals[&id.number()],
        [
            true, true, true, true, true, true, false, false, false, false, false
        ]
    );
    let owner = editor.interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let ready = client.start(&owner, &json!({"type":"dc"}))?;
    let added = add_supply(&client, &ready, &json!(channels))?;
    let instance = added["added"].clone();
    Ok((client, added, instance))
}

pub(super) fn panel(reply: &Value) -> &Value {
    &reply["status"]["devices"][0]["supply"]
}

#[test]
fn ipc_placed_supply_tracks_both_directions_under_unequal_loads() -> Result<(), String> {
    let (client, added, id) = placed()?;
    let press = |reply: &Value, command: Value| control(&client, reply, &id, &command);
    let mut settings = panel(&added)["settings"].clone();
    settings["tracking"] = json!({"mode":"independent","channels":[true,false],"output":true});
    settings["channels"][0]["volts"] = json!(12.);
    settings["channels"][1]["currentLimit"] = json!(0.4);
    let linked = press(&added, json!({"settings":settings}))?;
    assert!(press(&linked, json!({"output":{"channel":2,"enabled":true}})).is_err());
    let on = press(&linked, json!({"output":{"channel":1,"enabled":true}}))?;
    let first = acquire(&client, &on, &id)?;
    let a = panel(&first);
    assert_eq!(a["enabled"], json!([true, true, false]));
    near(&a["settings"]["channels"][1]["volts"], 12.)?;
    near(&a["readings"][0]["volts"], 10.)?;
    near(&a["readings"][1]["volts"], 8.)?;
    let mut next = a["settings"].clone();
    next["channels"][1]["volts"] = json!(6.);
    assert!(press(&first, json!({"settings":next})).is_err());
    next["tracking"]["channels"] = json!([false, true]);
    let reversed = press(&first, json!({"settings":next}))?;
    let second = acquire(&client, &reversed, &id)?;
    near(&panel(&second)["readings"][0]["amperes"], 0.6)?;
    near(&panel(&second)["readings"][1]["amperes"], 0.3)?;
    let mut both = panel(&second)["settings"].clone();
    both["tracking"] = json!({"mode":"synchronous","channels":[true,true],"output":false});
    both["channels"][0]["volts"] = json!(5.);
    both["channels"][1]["ocpAmperes"] = json!(0.2);
    let changed = press(&second, json!({"settings":both}))?;
    let third = press(&changed, json!({"output":{"channel":3,"enabled":true}}))?;
    let tripped = acquire(&client, &third, &id)?;
    assert_eq!(panel(&tripped)["enabled"], json!([true, false, true]));
    assert_eq!(panel(&tripped)["readings"][1]["trip"], "ocp");
    near(&panel(&tripped)["readings"][2]["volts"], 5.)
}

#[test]
fn ipc_placed_supply_timer_visits_exact_edges_and_holds_or_stops() -> Result<(), String> {
    let (client, added, id) = placed()?;
    let press = |reply: &Value, command: Value| control(&client, reply, &id, &command);
    let mut settings = panel(&added)["settings"].clone();
    settings["programs"][0] = json!({"cycles":1,"end":"last","groups":[
        {"volts":4.,"currentLimit":1.,"seconds":0.00025},
        {"volts":8.,"currentLimit":0.6,"seconds":0.003}
    ]});
    let configured = press(&added, json!({"settings":settings}))?;
    let arm = json!({"timer":{"channel":1,"enabled":true}});
    let armed = press(&configured, arm.clone())?;
    let pending = acquire(&client, &armed, &id)?;
    assert!(panel(&pending)["timers"][0]["group"].is_null());
    let on = press(&pending, json!({"output":{"channel":1,"enabled":true}}))?;
    let first = acquire(&client, &on, &id)?;
    let start = first["status"]["lastPs"]
        .as_u64()
        .ok_or("Missing first tick")?;
    near(&panel(&first)["readings"][0]["volts"], 4.)?;
    settings["programs"][0]["end"] = json!("off");
    assert!(press(&first, json!({"settings":settings})).is_err());
    let second = acquire(&client, &first, &id)?;
    assert_eq!(second["status"]["lastPs"], start + 250_000_000);
    near(&panel(&second)["readings"][0]["volts"], 6.)?;
    let last = acquire(&client, &second, &id)?;
    assert_eq!(last["status"]["lastPs"], start + 3_250_000_000);
    assert_eq!(panel(&last)["timers"][0]["stop"], "finished");
    assert_eq!(panel(&last)["enabled"][0], true);
    near(
        &panel(&last)["settings"]["channels"][0]["currentLimit"],
        0.6,
    )?;
    let off = press(&last, json!({"settings":settings}))?;
    let restarted = press(&off, arm.clone())?;
    let first = acquire(&client, &restarted, &id)?;
    let second = acquire(&client, &first, &id)?;
    let ended = acquire(&client, &second, &id)?;
    assert_eq!(panel(&ended)["enabled"][0], false);
    settings["channels"][0]["ocpAmperes"] = json!(0.5);
    settings["programs"][0]["cycles"] = Value::Null;
    let protected = press(&ended, json!({"settings":settings}))?;
    let again = press(&protected, arm)?;
    let power = press(&again, json!({"output":{"channel":1,"enabled":true}}))?;
    let low = acquire(&client, &power, &id)?;
    let high = acquire(&client, &low, &id)?;
    assert_eq!(panel(&high)["timers"][0]["stop"], "protection");
    assert_eq!(panel(&high)["readings"][0]["trip"], "ocp");
    Ok(())
}
