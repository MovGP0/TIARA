use super::*;
use serde_json::{Value, json};
use tiara_circuit::schematic_document::{
    Pin, Point, Sheet, WireKind, virtual_connections::ConnectionEnd,
};

#[test]
fn virtual_label_siblings_persist_ids_offsets_and_independent_links()
-> Result<(), Box<dyn std::error::Error>> {
    let mut sheet = Sheet::default();
    let wire = sheet
        .draw_wire(Point::default(), Point::new(4, 0), WireKind::Wire)
        .ok_or("wire")?;
    let end = ConnectionEnd {
        id: wire,
        pin: None,
    };
    let a = sheet.add_virtual_label(end, "NET_A", Point::new(1, -1))?;
    let b = sheet.add_virtual_label(end, "NET_B", Point::new(2, 1))?;
    let model = Macro {
        circuit: sheet.project_document(),
        ..Macro::default()
    };
    let mut bytes = Vec::new();
    Tsm.export(&model, &mut bytes)?;
    let mut reopened = Sheet::holding(decode(&bytes)?.circuit);
    let labels = reopened.document().virtual_connections().0;
    assert_eq!(labels.len(), 2);
    assert_eq!(labels[0].id, a);
    assert_eq!(labels[1].id, b);
    assert_eq!(labels[1].offset, Point::new(2, 1));
    reopened.remove_virtual_label(a)?;
    let c = reopened.add_virtual_label(end, "NET_C", Point::default())?;
    assert!(c.number() > b.number());
    let mut forged: Value = serde_json::from_slice(&bytes)?;
    for duplicate in [0, wire.number(), a.number(), c.number()] {
        forged["circuit"]["virtual_labels"][1]["id"] = json!(duplicate);
        assert!(decode(&serde_json::to_vec(&forged)?).is_err());
    }
    Ok(())
}

#[test]
fn virtual_labels_round_trip_without_downgrading_or_dropping_terminal_ownership()
-> Result<(), Box<dyn std::error::Error>> {
    let mut sheet = Sheet::default();
    let part = sheet.place_pinned("R", Point::new(0, 5), vec![Pin::new("1", Point::default())]);
    let wire = sheet
        .draw_wire(Point::default(), Point::new(3, 0), WireKind::Wire)
        .ok_or("wire")?;
    sheet.set_virtual_label(
        ConnectionEnd {
            id: part,
            pin: Some(1),
        },
        "SIG",
    )?;
    sheet.set_virtual_label(
        ConnectionEnd {
            id: wire,
            pin: None,
        },
        "SIG",
    )?;
    let model = Macro {
        circuit: sheet.project_document(),
        ..Macro::default()
    };
    let mut bytes = Vec::new();
    Tsm.export(&model, &mut bytes)?;
    let saved: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(saved["version"], 43);
    assert_eq!(
        saved["circuit"]["virtual_labels"]
            .as_array()
            .ok_or("labels")?
            .len(),
        2
    );
    let restored = decode(&bytes)?;
    assert!(restored.circuit.same_contents(&model.circuit));
    assert_eq!(
        restored.circuit.virtual_connections().1,
        model.circuit.virtual_connections().1
    );
    let mut older = saved.clone();
    older["version"] = json!(33);
    assert!(decode(&serde_json::to_vec(&older)?).is_err());
    older["circuit"]["next_id"] = json!(2);
    for label in older["circuit"]["virtual_labels"]
        .as_array_mut()
        .ok_or("labels")?
    {
        let object = label.as_object_mut().ok_or("label")?;
        object.remove("id");
        object.remove("offset");
    }
    let legacy = decode(&serde_json::to_vec(&older)?)?;
    assert!(legacy.circuit.same_contents(&model.circuit));
    older["version"] = json!(32);
    assert!(decode(&serde_json::to_vec(&older)?).is_err());
    let mut duplicate = saved.clone();
    duplicate["circuit"]["virtual_labels"][1] = saved["circuit"]["virtual_labels"][0].clone();
    assert!(decode(&serde_json::to_vec(&duplicate)?).is_err());
    let mut bad = saved;
    bad["circuit"]["virtual_labels"][0]["end"]["pin"] = json!(2);
    assert!(decode(&serde_json::to_vec(&bad)?).is_err());
    Ok(())
}
