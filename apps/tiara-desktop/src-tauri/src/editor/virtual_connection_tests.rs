use super::*;
use serde_json::json;

fn label(editor: &mut Editor, id: u32, pin: Option<u32>, path: &str) -> Result<Snapshot, String> {
    let edit = json!({
        "type":"virtualLabel", "owner":editor.interactive_owner(),
        "end":{"id":id, "pin":pin}, "label":path,
    });
    editor.edit(serde_json::from_value(edit).map_err(|why| why.to_string())?)
}

#[test]
fn virtual_scope_and_meter_bind_to_existing_divider_without_wires() -> Result<(), String> {
    let mut editor = Editor::default();
    let divider = editor.example();
    let snapshot = editor.edit(Edit::Place {
        kind: "Oscilloscope".into(),
        at: Point::new(72, 20),
    })?;
    let scope = snapshot.selected[0];
    let tap = &divider.wires[2];
    let signal = format!("W{}", tap.id.number());
    label(&mut editor, scope, Some(1), &signal)?;
    let snapshot = label(&mut editor, scope, Some(2), "GND1.1")?;
    let connected = &snapshot.instrument_terminals[&scope];
    assert!(connected[0] && connected[1] && connected[2..].iter().all(|pin| !pin));
    let channel = snapshot.parts.last().ok_or("missing scope")?.pin_places();
    let doc = editor.sheet.document();
    let output = spice_netlist::probe_node(doc, channel[0].1, None).ok_or("missing node")?;
    assert_eq!(
        spice_netlist::probe_node(doc, tap.from, Some(tap.id)),
        Some(output.clone())
    );
    assert_eq!(
        spice_netlist::probe_node(doc, channel[1].1, None).as_deref(),
        Some("0")
    );
    let data = serde_json::to_value(snapshot).map_err(|why| why.to_string())?;
    assert_eq!(data["virtualLabels"][0]["label"], signal);
    assert_eq!(data["virtualLinks"][0]["from"]["pin"], 1);
    assert_eq!(data["virtualLinks"][0]["to"], json!({"id":tap.id.number()}));
    let meter = editor
        .edit(Edit::Place {
            kind: "Voltmeter".into(),
            at: Point::new(72, 50),
        })?
        .selected[0];
    label(&mut editor, meter, Some(1), "OSC1:CH1+")?;
    let projected = label(&mut editor, meter, Some(2), "OSC1:CH1-")?;
    assert_eq!(projected.wires, divider.wires);
    let data = serde_json::to_value(projected).map_err(|why| why.to_string())?;
    assert_eq!(data["quickMeters"][0]["positive"], output);
    assert_eq!(data["quickMeters"][0]["reference"], "0");
    assert!(editor.operating_point()?.contains("5.000000"));
    let file = editor_tests::test_file("virtual-meter.tsm").map_err(|why| why.to_string())?;
    let saved = editor.save(&file)?;
    let mut fresh = Editor::default();
    let reopened = fresh.open(&file)?;
    std::fs::remove_file(file).map_err(|why| why.to_string())?;
    assert_eq!(saved.virtual_links, reopened.virtual_links);
    assert_eq!(saved.instrument_terminals, reopened.instrument_terminals);
    assert!(fresh.operating_point()?.contains("5.000000"));
    Ok(())
}

#[test]
fn virtual_wireless_divider_solves_and_rejects_stale_labels() -> Result<(), String> {
    let mut editor = Editor::default();
    let mut place = |kind: &str, x: i32| -> Result<u32, String> {
        Ok(editor
            .edit(Edit::Place {
                kind: kind.into(),
                at: Point::new(x, 0),
            })?
            .selected[0])
    };
    let source = place("V", 0)?;
    let r1 = place("R", 20)?;
    let r2 = place("R", 40)?;
    let ground = place("GND", 60)?;
    label(&mut editor, source, Some(1), "R1.1")?;
    label(&mut editor, r1, Some(2), "OUT")?;
    label(&mut editor, r2, Some(1), "OUT")?;
    label(&mut editor, r2, Some(2), "GND1.1")?;
    let snapshot = label(&mut editor, ground, Some(1), "V1:-")?;
    assert!(snapshot.wires.is_empty());
    assert!(editor.operating_point()?.contains("5.000000"));
    let bad = label(&mut editor, r2, Some(1), "Unknown.1")?;
    assert!(bad.virtual_labels.iter().any(|label| label.error.is_some()));
    assert!(editor.operating_point().is_err());
    editor.edit(Edit::Undo {})?;
    assert!(editor.operating_point()?.contains("5.000000"));
    editor.new_document();
    assert!(
        editor
            .edit(Edit::VirtualLabel {
                owner: snapshot.interactive_owner,
                end: ConnectionEnd {
                    id: snapshot.parts[0].id,
                    pin: Some(1)
                },
                label: "STALE".into()
            })
            .is_err()
    );
    Ok(())
}

#[test]
fn independent_labels_on_one_pin_move_edit_save_and_delete_by_id() -> Result<(), String> {
    let mut editor = Editor::default();
    let mut place = |x| {
        Ok::<_, String>(
            editor
                .edit(Edit::Place {
                    kind: "R".into(),
                    at: Point::new(x, 0),
                })?
                .selected[0],
        )
    };
    let first = place(0)?;
    let second = place(20)?;
    let third = place(40)?;
    let net = |editor: &mut Editor, part: u32, id: Option<u32>, text: &str, y: i32| {
        let edit = json!({"type":"netLabel","id":id,"owner":editor.interactive_owner(),
            "end":{"id":part,"pin":1},"label":text,"offset":{"x":2,"y":y}});
        editor.edit(serde_json::from_value(edit).map_err(|why| why.to_string())?)
    };
    let a = net(&mut editor, first, None, "A", 2)?.selected[0];
    let b = net(&mut editor, first, None, "R3.1", 5)?.selected[0];
    assert_ne!(a, b);
    let joined = net(&mut editor, second, None, "A", 2)?;
    assert_eq!(joined.virtual_labels.len(), 3);
    let common = |editor: &Editor, id: u32| {
        let doc = editor.sheet.document();
        let pin = doc
            .parts()
            .iter()
            .find(|p| p.id.number() == id)?
            .pin_places()[0]
            .1;
        spice_netlist::probe_node(doc, pin, None)
    };
    assert!(common(&editor, first).is_some());
    assert_eq!(common(&editor, first), common(&editor, second));
    assert_eq!(common(&editor, first), common(&editor, third));
    assert!(net(&mut editor, second, Some(b), "X", 2).is_err());
    let from = joined.virtual_labels[1].at;
    let moved = editor.edit(Edit::Drag {
        id: b,
        from,
        to: Point::new(from.x, from.y + 3),
        selected: joined.selected,
    })?;
    assert_eq!(moved.selected, [b]);
    assert_eq!(moved.virtual_labels[1].offset, Point::new(2, 8));
    assert_eq!(moved.virtual_labels[0].offset, Point::new(2, 2));
    net(&mut editor, first, Some(b), "R3.2", 8)?;
    let dir = tempfile::tempdir().map_err(|why| why.to_string())?;
    let file = dir.path().join("labels.tsm");
    editor.save(&file)?;
    let mut fresh = Editor::default();
    let saved = fresh.open(&file)?;
    assert_eq!(saved.virtual_labels[1].label, "R3.2");
    assert_eq!(saved.virtual_labels[1].offset, Point::new(2, 8));
    fresh.edit(Edit::Select { id: Some(b) })?;
    let kept = fresh.edit(Edit::Delete {})?;
    assert_eq!(kept.virtual_labels.len(), 2);
    assert_eq!(kept.virtual_labels[0].id.number(), a);
    assert_eq!(common(&fresh, first), common(&fresh, second));
    assert_eq!(fresh.edit(Edit::Undo {})?.virtual_labels.len(), 3);
    Ok(())
}
