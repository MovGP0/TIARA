use super::{Snapshot, Workspace};
use crate::editor::Edit;
use tiara_circuit::netlist;
use tiara_circuit::schematic_document::{
    PasteLabels, Point, WireKind, virtual_connections::ConnectionEnd,
};

fn pair(workspace: &mut Workspace) -> Result<String, String> {
    let owner = workspace.new_document(false).interactive_owner;
    for x in [10, 24] {
        workspace.edit_schematic(
            Edit::Place {
                kind: "R".into(),
                at: Point::new(x, 10),
            },
            false,
        )?;
    }
    workspace.edit_schematic(
        Edit::Wire {
            from: Point::new(13, 10),
            to: Point::new(21, 10),
        },
        false,
    )?;
    Ok(owner)
}

fn insert(workspace: &mut Workspace, owner: &str, data: &[u8], x: i32) -> Result<Snapshot, String> {
    let preview = workspace
        .stage_template(owner, data)?
        .pending_selection
        .ok_or("Missing template preview")?;
    assert!(preview.duplicate_wire_ids.is_empty());
    workspace.place_clipboard_selection(
        owner,
        preview.id,
        Point::new(x, 30),
        PasteLabels::Preserve,
        None,
    )
}

#[test]
fn templates_keep_internal_wires_pin_paths_and_named_nets_local_across_two_insertions()
-> Result<(), String> {
    let mut workspace = Workspace::default();
    let owner = pair(&mut workspace)?;
    let sheet = &mut workspace.active_mut().sheet;
    let [a, b] = sheet.document().parts() else {
        return Err("Missing pair".into());
    };
    let (a, b) = (a.id, b.id);
    let from = ConnectionEnd {
        id: a,
        pin: Some(1),
    };
    sheet.add_virtual_label(from, "OUT", Point::default())?;
    sheet.add_virtual_label(
        ConnectionEnd {
            id: b,
            pin: Some(2),
        },
        "@OUT",
        Point::default(),
    )?;
    sheet.add_virtual_label(from, "R2.2", Point::new(2, 1))?;
    sheet.select(a, false);
    workspace.edit_schematic(Edit::Copy {}, false)?;
    workspace.active_mut().sheet.select(b, true);
    let (data, parts, wires) = workspace.capture_template(&owner)?;
    assert_eq!((parts, wires), (2, 1));
    let target = workspace.new_document(false).interactive_owner;
    let first = insert(&mut workspace, &target, &data, 10)?;
    assert_eq!((first.parts.len(), first.wires.len()), (2, 1));
    let second = insert(&mut workspace, &target, &data, 60)?;
    assert_eq!((second.parts.len(), second.wires.len()), (4, 2));
    assert_eq!(
        second
            .parts
            .iter()
            .map(|p| p.label.as_str())
            .collect::<Vec<_>>(),
        ["R1", "R2", "R3", "R4"]
    );
    assert_eq!(
        second
            .virtual_labels
            .iter()
            .map(|l| l.label.as_str())
            .collect::<Vec<_>>(),
        ["OUT", "@OUT", "R2.2", "OUT_2", "@OUT_2", "R4.2"]
    );
    let nets = netlist::nets(workspace.active().sheet.document());
    assert_eq!(nets.len(), 4);
    for chunk in second.parts.as_chunks::<2>().0 {
        let ids = [chunk[0].id, chunk[1].id];
        assert_eq!(nets.iter().filter(|net| net.parts == ids).count(), 2);
    }
    let undone = workspace.edit_schematic(Edit::Undo {}, false)?;
    assert_eq!(undone.parts, first.parts);
    assert_eq!(undone.wires, first.wires);
    assert_eq!(undone.virtual_labels.len(), 3);
    let original = workspace
        .stage_clipboard_selection()
        .pending_selection
        .ok_or("Clipboard was lost")?;
    assert_eq!(original.parts.len(), 1);
    assert!(original.wires.is_empty());
    Ok(())
}

#[test]
fn templates_keep_local_names_separate_from_destination_power_markers() -> Result<(), String> {
    let mut workspace = Workspace::default();
    let owner = pair(&mut workspace)?;
    let sheet = &mut workspace.active_mut().sheet;
    let wire = sheet.document().wires()[0].id;
    sheet.add_virtual_label(
        ConnectionEnd {
            id: wire,
            pin: None,
        },
        "VCC",
        Point::default(),
    )?;
    sheet.select_all();
    let (data, _, _) = workspace.capture_template(&owner)?;
    let target = workspace.new_document(false).interactive_owner;
    workspace.edit_schematic(
        Edit::Place {
            kind: "PowerRail".into(),
            at: Point::default(),
        },
        false,
    )?;
    let placed = insert(&mut workspace, &target, &data, 10)?;
    assert_eq!(placed.virtual_labels[0].label, "VCC_2");
    Ok(())
}

#[test]
fn templates_reject_stale_owner_missing_target_and_corrupt_payload_without_editing()
-> Result<(), String> {
    let mut workspace = Workspace::default();
    let owner = pair(&mut workspace)?;
    let sheet = &mut workspace.active_mut().sheet;
    let from = sheet.document().parts()[0].id;
    sheet.select(from, false);
    assert!(workspace.capture_template(&owner).is_err());
    let sheet = &mut workspace.active_mut().sheet;
    sheet.add_virtual_label(
        ConnectionEnd {
            id: from,
            pin: Some(1),
        },
        "R3.1",
        Point::default(),
    )?;
    sheet.select_all();
    assert!(workspace.capture_template(&owner).is_err());
    let owner = workspace.new_document(true).interactive_owner;
    workspace.edit_schematic(Edit::SelectAll {}, false)?;
    let (data, parts, wires) = workspace.capture_template(&owner)?;
    assert_eq!((parts, wires), (4, 7));
    let target = workspace.new_document(false).interactive_owner;
    assert!(workspace.stage_template(&owner, &data).is_err());
    assert!(workspace.stage_template(&target, b"broken").is_err());
    assert!(workspace.stage_template(&target, &data[..5]).is_err());
    assert!(!workspace.snapshot().can_undo);
    let native = workspace.new_native_document(None)?.interactive_owner;
    assert!(workspace.stage_template(&native, &data).is_err());
    Ok(())
}

#[test]
fn templates_require_shared_wiring_and_recheck_references_after_preview() -> Result<(), String> {
    let mut workspace = Workspace::default();
    let owner = pair(&mut workspace)?;
    workspace.edit_schematic(
        Edit::Place {
            kind: "R".into(),
            at: Point::new(10, 20),
        },
        false,
    )?;
    let sheet = &mut workspace.active_mut().sheet;
    sheet.draw_wire(Point::new(13, 10), Point::new(13, 20), WireKind::Wire);
    sheet.select(sheet.document().parts()[0].id, false);
    sheet.select(sheet.document().parts()[1].id, true);
    assert!(matches!(workspace.capture_template(&owner), Err(why) if why.contains("disconnect")));
    let sheet = &mut workspace.active_mut().sheet;
    sheet.select(sheet.document().wires()[0].id, true);
    let (data, parts, wires) = workspace.capture_template(&owner)?;
    assert_eq!((parts, wires), (2, 1));
    let target = workspace.new_document(false).interactive_owner;
    let preview = workspace
        .stage_template(&target, &data)?
        .pending_selection
        .ok_or("Missing preview")?;
    workspace.active_mut().sheet.place("R", Point::new(0, 0));
    let result = workspace.place_clipboard_selection(
        &target,
        preview.id,
        Point::new(10, 10),
        PasteLabels::Preserve,
        None,
    );
    assert!(matches!(result, Err(why) if why.contains("Template names changed")));
    assert_eq!(workspace.snapshot().parts.len(), 1);
    Ok(())
}

#[test]
fn templates_native_selection_can_be_placed_and_undone() -> Result<(), String> {
    let mut workspace = Workspace::default();
    let owner = workspace.new_native_document(None)?.interactive_owner;
    let sheet = &mut workspace.active_mut().sheet;
    sheet.place("R", Point::new(2, 3));
    sheet.place("R", Point::new(2, 8));
    sheet.draw_wire(Point::new(2, 3), Point::new(2, 8), WireKind::Wire);
    sheet.select_all();
    let (data, parts, wires) = workspace.capture_template(&owner)?;
    assert_eq!((parts, wires), (2, 1));
    let target = workspace.new_native_document(None)?.interactive_owner;
    let placed = insert(&mut workspace, &target, &data, 20)?;
    assert_eq!(placed.wires[0].from, placed.parts[0].at);
    assert_eq!(placed.wires[0].to, placed.parts[1].at);
    let undo = workspace.edit_schematic(Edit::Undo {}, false)?;
    assert!(undo.parts.is_empty() && undo.wires.is_empty());
    Ok(())
}
