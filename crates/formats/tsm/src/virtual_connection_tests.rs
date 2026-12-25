use super::*;
use serde_json::{Value, json};
use tiara_circuit::schematic_document::{
    Pin, Point, Sheet, WireKind, virtual_connections::ConnectionEnd,
};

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
    assert_eq!(saved["version"], 33);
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
