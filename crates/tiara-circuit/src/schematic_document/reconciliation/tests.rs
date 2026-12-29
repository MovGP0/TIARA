use super::*;
use crate::{
    macro_interface::PinBinding,
    schematic_document::{Pin, Point, Rotation, WireKind, block::BlockSymbol},
    symbol_library::SymbolLibrary,
};

fn place(sheet: &mut Sheet, name: &str, x: i32) -> Result<Id, String> {
    let body = BlockSymbol::body(name, ["", "OUT", "", "IN"])?;
    let symbol = body.macro_interface().ok_or("Missing interface")?.symbol();
    let pins = SymbolLibrary::at(None)
        .drawing_of(&symbol)
        .ok_or("Missing drawing")?
        .pins;
    Ok(sheet.place_macro(body, pins, Point::new(x, 12))?)
}

fn edited(sheet: &mut Sheet, id: Id, value: &str) {
    sheet.select(id, false);
    assert!(sheet.enter_macro());
    let resistor = sheet.place("R", Point::new(4, 6));
    sheet.set_value(resistor, value);
    assert!(sheet.leave_macro());
}

fn body_mut(sheet: &mut Sheet, id: Id) -> &mut Document {
    sheet
        .document
        .macro_bodies
        .get_mut(&id)
        .unwrap_or_else(|| panic!("Missing block"))
}

fn schematic(extra_component: bool, reversed: bool) -> Result<Sheet, String> {
    let mut body = Sheet::default();
    if extra_component {
        body.place("R", Point::new(0, 3));
    }
    let pins = vec![
        Pin::new("A", Point::new(-1, 0)),
        Pin::new("B", Point::new(1, 0)),
    ];
    let terminals: Vec<String> = vec!["IN".into(), "OUT".into()];
    let ports = terminals
        .iter()
        .zip(&pins)
        .map(|(label, pin)| body.place_as("BlockPin", pin.offset, Rotation::None, false, label))
        .collect();
    let definition = body.document.with_macro_interface(Interface {
        name: "Buffer".into(),
        source: Source::Schematic { ports },
        pins: pins
            .iter()
            .enumerate()
            .map(|(index, pin)| PinBinding {
                name: pin.name.clone(),
                terminal: if reversed { 1 - index } else { index },
            })
            .collect(),
        terminals,
        library: None,
        device: None,
        layout: None,
    })?;
    let mut host = Sheet::default();
    host.place_macro(definition, pins, Point::new(15, 20))?;
    Ok(host)
}

#[test]
fn terminal_permutation_must_match_even_if_host_pin_names_are_identical() -> Result<(), String> {
    let mut target = schematic(false, false)?;
    let mut working = target.document.clone();
    let swapped = schematic(true, true)?;
    assert_eq!(swapped.document.parts, working.parts);
    let row = &compare(&working, &swapped.document)[0];
    assert!(
        row.reason
            .as_deref()
            .is_some_and(|s| s.contains("terminal mapping"))
    );
    assert!(copy(&mut working, swapped.document(), &[row.id]).is_err());
    assert_eq!(working, target.document);
    let compatible = schematic(true, false)?;
    let id = compatible.document.parts[0].id;
    let new_ports = compatible.document.macro_bodies[&id].macro_ports();
    assert_ne!(new_ports, working.macro_bodies[&id].macro_ports());
    copy(&mut working, compatible.document(), &[id.number()])?;
    assert!(commit(&mut target, &working)?);
    assert_eq!(target.document.macro_bodies[&id].macro_ports(), new_ports);
    target.document.validate_macro_interfaces()?;
    Ok(())
}

#[test]
fn accept_multiple_blocks_uses_local_ids_and_preserves_every_host_and_wire() -> Result<(), String> {
    let mut target = Sheet::default();
    let first = place(&mut target, "A", 15)?;
    let second = place(&mut target, "B", 50)?;
    target.document.parts[0].rotation = Rotation::Half;
    target.document.parts[0].mirrored = true;
    let here = target.document.parts[0].joins()[0];
    target
        .draw_wire(here, Point::new(30, 40), WireKind::Wire)
        .ok_or("Missing wire")?;
    target.select(second, false);
    target.mark_saved();
    let before = target.document.clone();
    let mut source = Sheet::default();
    source.place("V", Point::default());
    let a = place(&mut source, "A", 70)?;
    let b = place(&mut source, "B", 100)?;
    assert_ne!(a, first);
    edited(&mut source, a, "1k");
    edited(&mut source, b, "2k");
    source.select(b, false);
    assert!(source.enter_macro());
    place(&mut source, "Nested", 35)?;
    assert!(source.leave_macro());
    let original = source.document.clone();
    let mut working = before.clone();
    copy(&mut working, &source.document, &[b.number(), a.number()])?;
    assert_eq!(source.document, original);
    assert_eq!(target.document, before);
    assert!(
        compare(&working, &source.document)
            .iter()
            .all(|row| row.reason.is_some())
    );
    assert!(commit(&mut target, &working)?);
    let after = target.document.clone();
    assert_eq!(after.parts, before.parts);
    assert_eq!(after.wires, before.wires);
    assert_eq!(after.selection, before.selection);
    assert_eq!(after.macro_bodies[&first].parts[2].value, "1k");
    assert_eq!(after.macro_bodies[&second].parts[2].value, "2k");
    assert_eq!(current(&after.macro_bodies[&second])[0].name, "Nested");
    assert!(target.is_modified());
    assert!(!commit(&mut target, &working)?);
    target.undo();
    assert_eq!(target.document, before);
    assert!(!target.is_modified());
    target.redo();
    assert_eq!(target.document, after);
    Ok(())
}

#[test]
fn automatic_selection_requires_known_newer_revision_but_older_copies_are_allowed()
-> Result<(), String> {
    let mut target = Sheet::default();
    let id = place(&mut target, "A", 20)?;
    body_mut(&mut target, id).block_modified_ms = Some(42);
    let mut source = target.clone();
    edited(&mut source, id, "10k");
    for (time, automatic) in [
        (None, false),
        (Some(41), false),
        (Some(42), false),
        (Some(43), true),
    ] {
        body_mut(&mut source, id).block_modified_ms = time;
        let rows = compare(target.document(), source.document());
        assert_eq!(rows[0].recommended, automatic);
        assert!(rows[0].reason.is_none());
        let mut working = target.document.clone();
        copy(&mut working, source.document(), &[id.number()])?;
        assert_eq!(current(&working)[0].modified_ms, time);
    }
    body_mut(&mut target, id).block_modified_ms = None;
    assert!(!compare(target.document(), source.document())[0].recommended);
    Ok(())
}

#[test]
fn failed_batch_and_tampered_working_copy_do_not_leak_changes() -> Result<(), String> {
    let mut target = Sheet::default();
    let first = place(&mut target, "A", 20)?;
    let second = place(&mut target, "B", 50)?;
    let mut source = target.clone();
    edited(&mut source, first, "10k");
    edited(&mut source, second, "20k");
    target.document.parts[1].locked = true;
    let mut working = target.document.clone();
    let rows = compare(&working, source.document());
    assert!(
        rows[1]
            .reason
            .as_deref()
            .is_some_and(|s| s.contains("locked"))
    );
    assert!(!rows[1].recommended);
    for other in [second.number(), first.number(), u32::MAX] {
        assert!(copy(&mut working, source.document(), &[first.number(), other]).is_err());
        assert_eq!(&working, target.document());
    }
    copy(&mut working, source.document(), &[first.number()])?;
    working.parts[0].at.x += 1;
    let before = target.document.clone();
    let steps = target.behind.len();
    assert!(commit(&mut target, &working).is_err());
    assert_eq!(target.document, before);
    assert_eq!(target.behind.len(), steps);
    Ok(())
}

#[test]
fn missing_and_ambiguous_keys_do_not_fall_back_to_position_or_part_id() -> Result<(), String> {
    let mut target = Sheet::default();
    let first = place(&mut target, "A", 20)?;
    let mut source = target.clone();
    edited(&mut source, first, "2k");
    source.rename(first, "X1");
    assert!(
        compare(&target.document, &source.document)[0]
            .reason
            .is_some()
    );
    source.rename(first, "U1");
    let other = place(&mut source, "A", 50)?;
    source.rename(other, "U1");
    assert!(
        compare(&target.document, &source.document)
            .iter()
            .all(|row| {
                row.reason
                    .as_deref()
                    .is_some_and(|why| why.contains("Ambiguous"))
                    && !row.recommended
            })
    );
    assert!(copy(&mut target.document, &source.document, &[first.number()]).is_err());
    Ok(())
}

#[test]
fn revision_survives_round_trip_nested_projection_and_history() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let id = place(&mut sheet, "A", 20)?;
    let created = current(sheet.document())[0]
        .modified_ms
        .ok_or("Missing timestamp")?;
    sheet.select(id, false);
    assert!(sheet.enter_macro());
    assert!(sheet.leave_macro());
    assert_eq!(current(sheet.document())[0].modified_ms, Some(created));
    sheet.select(id, false);
    assert!(sheet.enter_macro());
    let nested = place(&mut sheet, "B", 20)?;
    sheet.select(nested, false);
    assert!(sheet.enter_macro());
    sheet.place("R", Point::new(1, 1));
    let projected = sheet.project_document();
    assert_eq!(sheet.project_document(), projected);
    assert!(sheet.leave_macro());
    assert!(sheet.leave_macro());
    assert_eq!(sheet.document(), &projected);
    let updated = current(sheet.document())[0]
        .modified_ms
        .ok_or("Missing timestamp")?;
    assert!(updated > created);
    let bytes = serde_json::to_vec(sheet.document()).map_err(|why| why.to_string())?;
    let restored: Document = serde_json::from_slice(&bytes).map_err(|why| why.to_string())?;
    assert_eq!(current(&restored)[0].modified_ms, Some(updated));
    sheet.undo();
    assert_eq!(current(sheet.document())[0].modified_ms, Some(created));
    sheet.redo();
    assert_eq!(current(sheet.document())[0].modified_ms, Some(updated));
    Ok(())
}

#[test]
fn legacy_revision_is_unchanged_by_host_moves_but_tracks_symbol_edits() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let id = place(&mut sheet, "A", 20)?;
    body_mut(&mut sheet, id).block_modified_ms = None;
    sheet.move_selection(3, 5);
    sheet.rename(id, "X5");
    assert_eq!(current(sheet.document())[0].modified_ms, None);
    sheet.edit_symbol(id, &BlockSymbol::parse("B", ["", "OUT", "", "IN"])?)?;
    assert!(current(sheet.document())[0].modified_ms.is_some());
    sheet.undo();
    assert_eq!(current(sheet.document())[0].modified_ms, None);
    Ok(())
}

#[test]
fn reject_revisions_on_unowned_documents_and_out_of_range_dates() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let id = place(&mut sheet, "A", 20)?;
    sheet.document.block_modified_ms = Some(1);
    assert!(sheet.document.validate_macro_interfaces().is_err());
    sheet.document.block_modified_ms = None;
    body_mut(&mut sheet, id).block_modified_ms = Some(u64::MAX);
    assert!(sheet.document.validate_macro_interfaces().is_err());
    Ok(())
}
