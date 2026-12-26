use super::sequence::panel;
use super::*;
use crate::editor::Edit;

// Loop D0 back to D1 through actual schematic pins. A falling edge must
// toggle the channel only once across all regulator iterations.
#[test]
fn ipc_placed_supply_routes_square_edges_to_trigger_inputs_and_leaves_open_lines_idle()
-> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    let placed = editor.edit(Edit::Place {
        kind: "PowerSupply".into(),
        at: Point::new(14, 20),
    })?;
    let part = placed.parts.last().ok_or("Missing supply")?.id;
    let sheet = &mut editor.sheet;
    sheet.place_pinned_with_value("GND", Point::new(4, 25), definition("GND").0, "");
    sheet.place_pinned_with_value("GND", Point::new(31, 17), definition("GND").0, "");
    sheet.place_pinned_with_value("R", Point::new(26, 15), definition("R").0, "10");
    for (a, b, c, d) in [
        (8, 15, 4, 15),
        (4, 15, 4, 17),
        (4, 17, 8, 17),
        (8, 25, 4, 25),
        (20, 15, 23, 15),
        (29, 15, 31, 15),
        (31, 15, 31, 17),
        (20, 17, 31, 17),
    ] {
        sheet.draw_wire(Point::new(a, b), Point::new(c, d), WireKind::Wire);
    }
    assert_eq!(
        editor.snapshot().instrument_terminals[&part.number()],
        [
            true, true, false, false, false, false, true, true, false, false, true
        ]
    );
    let owner = editor.interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let ready = client.start(&owner, &json!({"type":"dc"}))?;
    let pin = |name| json!({"type":"pin","value":{"part":part,"name":name}});
    let pair = |number, hi, lo| json!({"number":number,"port":{"type":"voltage","leads":[pin(hi),pin(lo)]}});
    let added = add_supply(
        &client,
        &ready,
        &json!([
            pair(1, "CH1+", "CH1-"),
            pair(4, "D0", "DGND"),
            pair(5, "D1", "DGND")
        ]),
    )?;
    let id = &added["added"];
    let mut settings = panel(&added)["settings"].clone();
    settings["triggers"] = json!([
        {"direction":"output","channel":1,"condition":{"kind":"auto"},"negative":false,"square":{"seconds":0.001,"duty":0.25}},
        {"direction":"input","channels":[true,false,false],"edge":"falling","response":"toggle"},
        {"direction":"input","channels":[false,true,false],"edge":"low","response":"on"},
        null
    ]);
    let mut state = control(&client, &added, id, &json!({"settings":settings}))?;
    let mut trace = vec![];
    for (tick, high, on) in [
        (0, true, false),
        (250_000_000, false, true),
        (1_000_000_000, true, true),
        (1_250_000_000, false, false),
    ] {
        state = acquire(&client, &state, id)?;
        assert_eq!(state["status"]["lastPs"], tick);
        let supply = panel(&state);
        assert_eq!(supply["enabled"], json!([on, false, false]));
        let digital = &supply["triggers"];
        trace.push(json!({"atPs":tick,"high":high}));
        assert_eq!(digital[0]["trace"], json!(trace));
        assert_eq!(digital[1]["trace"], json!(trace));
        assert_eq!(digital[2]["connected"], false);
        if on {
            near(&supply["readings"][0]["amperes"], 5. / 10.)?;
        }
    }
    Ok(())
}
