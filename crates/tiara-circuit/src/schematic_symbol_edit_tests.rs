use super::*;
use crate::{schematic_document::WireKind, symbol_library::SymbolLibrary};

fn example() -> Result<(Sheet, Id), &'static str> {
    let mut sheet = Sheet::default();
    let mut body = Sheet::holding(BlockSymbol::body("Stage", ["Vcc", "Q,~Q~", "GND", "A,B"])?);
    let at = body.document.parts[1].at;
    body.place("R", Point::new(4, 4));
    body.draw_wire(at, Point::new(4, 4), WireKind::Wire);
    let symbol = body
        .document
        .macro_interface()
        .ok_or("no interface")?
        .symbol();
    let pins = SymbolLibrary::at(None)
        .drawing_of(&symbol)
        .ok_or("drawing")?
        .pins;
    let id = sheet.place_macro(body.project_document(), pins, Point::new(8, 3))?;
    Ok((sheet, id))
}

#[test]
fn rewiring_preserves_inner_ids_and_outer_nets_through_every_transform() -> Result<(), &'static str>
{
    for rotation in Rotation::ALL {
        for mirrored in [true, false] {
            let (mut sheet, id) = example()?;
            sheet.document.parts[0].rotation = rotation;
            sheet.document.parts[0].mirrored = mirrored;
            let old = sheet.document.parts[0].joins()[1];
            let end = Point::new(80, 40);
            let wire = sheet.draw_wire(old, end, WireKind::Wire).ok_or("wire")?;
            sheet.select(id, false);
            let before = sheet.document.clone();
            let original = before.macro_body(id).ok_or("body")?;
            let q = original.macro_ports()[1].0;
            let layout = BlockSymbol::parse("Latch", ["Q, Vcc", "~Q~", "GND", "A,B"])?;
            sheet.edit_symbol(id, &layout)?;
            let after = sheet.document.clone();
            let instance = &after.parts[0];
            assert_eq!(instance.label, "U1");
            assert_eq!(instance.value, "Latch");
            assert_ne!(instance.joins()[0], old);
            assert_eq!(after.wires[0].id, wire);
            assert_eq!(after.wires[0].from, instance.joins()[0]);
            assert_eq!(after.wires[0].to, end);
            let updated = after.macro_body(id).ok_or("body")?;
            assert_eq!(updated.macro_ports()[0].0, q);
            assert_eq!(updated.wires, original.wires);
            assert_eq!(
                updated.parts.iter().find(|p| p.id == q).ok_or("Q")?.at,
                original.parts[1].at
            );
            sheet.undo();
            assert_eq!(sheet.document, before);
            sheet.redo();
            assert_eq!(sheet.document, after);
        }
    }
    Ok(())
}

#[test]
fn renames_keep_terminal_identity_and_unused_ports_can_be_added_or_removed()
-> Result<(), &'static str> {
    let (mut sheet, id) = example()?;
    let original = sheet.document.macro_body(id).ok_or("body")?.macro_ports();
    sheet.edit_symbol(
        id,
        &BlockSymbol::parse("Stage", ["Vcc", "OUT,~Q~", "GND", "A,B"])?,
    )?;
    assert_eq!(
        sheet.document.macro_body(id).ok_or("body")?.macro_ports()[1],
        (original[1].0, "OUT".into())
    );
    sheet.edit_symbol(
        id,
        &BlockSymbol::parse("Stage", ["Vcc", "OUT,~Q~", "GND", "A,B,C"])?,
    )?;
    let body = sheet.document.macro_body(id).ok_or("body")?;
    let extra = body.macro_ports()[6].0;
    assert!(!original.iter().any(|(old, _)| *old == extra));
    assert_eq!(body.parts.len(), 8);
    sheet.edit_symbol(
        id,
        &BlockSymbol::parse("Stage", ["Vcc", "OUT,~Q~", "GND", "A"])?,
    )?;
    assert_eq!(sheet.document.macro_body(id).ok_or("body")?.parts.len(), 6);
    sheet.document.validate_macro_interfaces()
}

#[test]
fn connected_removal_mixed_rename_and_occupied_locations_are_atomic_errors()
-> Result<(), &'static str> {
    let (mut sheet, id) = example()?;
    let before = sheet.document.clone();
    for (fields, reason) in [
        (["Vcc", "~Q~", "GND", "A,B"], CONNECTED),
        (["Vcc,OUT", "~Q~", "GND", "A,B"], AMBIGUOUS),
    ] {
        assert_eq!(
            sheet.edit_symbol(id, &BlockSymbol::parse("Stage", fields)?),
            Err(reason)
        );
        assert_eq!(sheet.document, before);
    }
    let layout = BlockSymbol::parse("Stage", ["Vcc", "~Q~,Q", "GND", "A,B"])?;
    let q = sheet.document.parts[0].joins()[1];
    sheet.place("R", q);
    sheet.select(id, false);
    let before = sheet.document.clone();
    assert_eq!(sheet.edit_symbol(id, &layout), Err(CONTACT));
    assert_eq!(sheet.document, before);
    Ok(())
}

#[test]
fn unchanged_edits_do_not_consume_history_and_copies_are_independent() -> Result<(), &'static str> {
    let (mut sheet, id) = example()?;
    let initial = sheet.document.editable_symbol(id)?;
    sheet.edit_symbol(id, &initial)?;
    sheet.undo();
    assert!(sheet.document.parts.is_empty());
    sheet.redo();
    sheet.copy_selection();
    sheet.paste(Point::new(100, 50));
    let copy = sheet.document.parts[1].id;
    sheet.select(copy, false);
    let mut changed = initial.clone();
    changed.name = "Copy".into();
    sheet.edit_symbol(copy, &changed)?;
    assert_eq!(sheet.document.editable_symbol(id)?, initial);
    assert_eq!(sheet.document.editable_symbol(copy)?, changed);
    Ok(())
}

#[test]
fn enlarging_a_symbol_past_the_coordinate_limit_is_atomic() -> Result<(), &'static str> {
    let (mut sheet, id) = example()?;
    let right = sheet.document.parts[0].pins[1].offset.x;
    sheet.document.parts[0].at.x = i32::MAX - right;
    let before = sheet.document.clone();
    let mut layout = sheet.document.editable_symbol(id)?;
    layout.name = "A much wider symbol".into();
    assert_eq!(sheet.edit_symbol(id, &layout), Err(OUTSIDE));
    assert_eq!(sheet.document, before);
    Ok(())
}

#[test]
fn attached_outer_wire_prevents_removing_an_internally_unused_pin() -> Result<(), &'static str> {
    let (mut sheet, id) = example()?;
    let b = sheet.document.parts[0].joins()[5];
    sheet.draw_wire(b, Point::new(80, 90), WireKind::Wire);
    sheet.select(id, false);
    let before = sheet.document.clone();
    let layout = BlockSymbol::parse("Stage", ["Vcc", "Q,~Q~", "GND", "A"])?;
    assert_eq!(sheet.edit_symbol(id, &layout), Err(CONNECTED));
    assert_eq!(sheet.document, before);
    Ok(())
}
