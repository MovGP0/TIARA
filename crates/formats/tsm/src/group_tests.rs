use crate::{Macro, Tsm, decode};
use serde_json::{Value, json};
use tiara_circuit::schematic_document::{Point, Sheet, WireKind};
use tiara_format_ports::Export;

#[test]
fn nested_groups_retain_ids_and_ports_but_not_focus() -> Result<(), Box<dyn std::error::Error>> {
    let mut sheet = Sheet::default();
    let first = sheet.place("R", Point::default());
    let last = sheet.place("R", Point::new(4, 0));
    sheet.draw_wire(Point::default(), Point::new(4, 0), WireKind::Wire);
    sheet.draw_wire(Point::default(), Point::new(0, 3), WireKind::Wire);
    sheet.select(first, false);
    sheet.select(last, true);
    sheet.group_selection()?;
    let root = sheet.document().groups()[0].id;
    sheet.create_group("Child", Some(root))?;
    let child = sheet.document().groups()[1].id;
    sheet.assign_group(&[first], Some(child))?;
    sheet.create_group("Empty", Some(root))?;
    sheet.focus_group(Some(child))?;
    let model = Macro {
        circuit: sheet.project_document(),
        ..Macro::default()
    };
    let mut bytes = Vec::new();
    Tsm.export(&model, &mut bytes)?;
    let saved: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(saved["version"], 57);
    let restored = decode(&bytes)?.circuit;
    assert_eq!(restored.active_group(), None);
    assert!(restored.same_contents(&model.circuit));
    assert_eq!(restored.group_views(), model.circuit.group_views());
    assert_eq!(restored.group_views()[0].ports.len(), 1);
    assert_eq!(restored.group_views()[1].ports.len(), 1);
    let mut older = saved.clone();
    older["version"] = json!(56);
    assert!(decode(&serde_json::to_vec(&older)?).is_err());
    for (index, field, value) in [
        (0, "id", json!(first)),
        (0, "id", json!(child)),
        (0, "parent", json!(child)),
        (0, "parent", json!(900)),
        (1, "members", json!([first, first])),
        (1, "members", json!([last])),
        (1, "members", json!([900])),
        (1, "members", json!([root])),
        (1, "name", json!("empty")),
        (1, "name", json!(" ")),
    ] {
        let mut bad = saved.clone();
        bad["circuit"]["groups"][index][field] = value;
        assert!(decode(&serde_json::to_vec(&bad)?).is_err(), "{field}");
    }
    Ok(())
}
