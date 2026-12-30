use super::*;
use crate::schematic_document::{Pin, virtual_connections::ConnectionEnd};
use crate::schematic_file::read_bytes_with_symbols;

fn place(sheet: &mut Sheet, kind: &str, at: Point, value: &str) -> Id {
    let shape = draft_symbols::placement(kind).unwrap();
    let pins = shape
        .pins
        .iter()
        .map(|p| Pin::new(&p.name, Point::new(p.x, p.y)))
        .collect();
    sheet.place_pinned_with_value(kind, at, pins, value)
}

fn end(id: Id, pin: usize) -> ConnectionEnd {
    ConnectionEnd { id, pin: Some(pin) }
}

fn reopen(sheet: &Sheet) -> Result<Document, String> {
    let mut symbols = SymbolLibrary::default();
    let bytes = export_circuit(sheet.document(), &mut symbols)?;
    read_bytes_with_symbols(&bytes, &mut symbols).map_err(|why| why.to_string())
}

#[test]
fn design_procedure_survives_tsc_export_without_running() -> Result<(), String> {
    let mut sheet = Sheet::default();
    place(&mut sheet, "R", Point::new(0, 0), "1k");
    let design = crate::schematic_document::design::DesignProcedure {
        title: "Custom resistance Ω".into(),
        code: "R1:=3k".into(),
        inputs: Vec::new(),
    };
    sheet.apply_design(design.clone(), false)?;
    let saved = reopen(&sheet)?;
    assert_eq!(saved.design_procedure()?, Some(design.clone()));
    assert_eq!(saved.parts()[0].value, "1k");
    assert_eq!(sheet.document().design_procedure()?, Some(design));
    Ok(())
}

#[test]
fn materializes_shared_names_and_single_addresses_and_preserves_ordinals() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let v = place(&mut sheet, "V", Point::new(0, 0), "10");
    let r1 = place(&mut sheet, "R", Point::new(12, 0), "1k");
    let r2 = place(&mut sheet, "R", Point::new(24, 0), "2k");
    let ground = place(&mut sheet, "GND", Point::new(24, 6), "");
    sheet.set_virtual_label(end(v, 1), "@VIN")?;
    sheet.set_virtual_label(end(r1, 1), "@VIN")?;
    sheet.set_virtual_label(end(r2, 1), "R1.2")?;
    sheet.set_virtual_label(end(r2, 2), "V1:-")?;
    sheet.set_virtual_label(end(ground, 1), "R2:2")?;
    let original = sheet.document().clone();
    let saved = reopen(&sheet)?;
    assert!(sheet.document().same_contents(&original));
    assert!(!saved.has_virtual_labels());
    assert_eq!(saved.parts()[0].kind, "VS");
    assert_eq!(saved.parts()[0].value, "10");
    assert_eq!(saved.parts()[0].pin_places()[0].1, Point::new(0, -3));
    let nets = netlist::nets(&saved);
    assert_eq!(nets.len(), 3);
    assert!(
        nets.iter()
            .any(|net| net.parts.contains(&r2) && net.parts.contains(&r1) && net.parts.len() == 2)
    );
    assert!(nets.iter().any(|net| net.parts.contains(&v)
        && net.parts.contains(&r2)
        && net.parts.contains(&ground)));
    Ok(())
}

#[test]
fn physical_and_virtual_wires_survive_reordered_records_and_deleted_ids() -> Result<(), String> {
    let mut sheet = Sheet::default();
    place(&mut sheet, "R", Point::new(0, 0), "1k");
    sheet.delete_selection();
    let wire = sheet
        .draw_wire(Point::new(5, 0), Point::new(10, 0), WireKind::Wire)
        .unwrap();
    let resistor = place(&mut sheet, "R", Point::new(2, 0), "22");
    let other = sheet
        .draw_wire(Point::new(30, 0), Point::new(40, 0), WireKind::Wire)
        .unwrap();
    let v = place(&mut sheet, "V", Point::new(20, 0), "5");
    sheet.set_virtual_label(end(v, 2), &format!("W{}", wire.number()))?;
    sheet.set_virtual_label(
        ConnectionEnd {
            id: other,
            pin: None,
        },
        "V1.1",
    )?;
    sheet.set_virtual_label(end(resistor, 1), &format!("W{}", other.number()))?;
    let result = reopen(&sheet)?;
    let nets = netlist::nets(&result);
    assert_eq!(nets.len(), 2);
    assert!(nets.iter().all(|n| n.pins.len() == 2));
    Ok(())
}

#[test]
fn stock_drafts_can_rotate_and_floating_pins_stay_floating() -> Result<(), String> {
    let mut sheet = Sheet::default();
    for (i, (kind, value)) in [
        ("R", "1k"),
        ("C", "100n"),
        ("L", "1m"),
        ("V", "3"),
        ("I", "1m"),
        ("Voltmeter", ""),
    ]
    .into_iter()
    .enumerate()
    {
        let x = i32::try_from(i).unwrap() * 16;
        place(&mut sheet, kind, Point::new(x, 0), value);
        sheet.rotate_selection(true);
        sheet.mirror_selection();
    }
    let saved = reopen(&sheet)?;
    assert_eq!(saved.parts()[4].kind, "IS");
    assert_eq!(saved.parts()[5].kind, "Voltmeter");
    assert!(netlist::nets(&saved).is_empty());
    assert!(saved.wires().is_empty());
    Ok(())
}

#[test]
fn rejects_accidental_native_contacts_and_unresolved_references() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let r = place(&mut sheet, "R", Point::new(0, 0), "47");
    sheet.set_virtual_label(end(r, 1), "Q1.4")?;
    assert!(reopen(&sheet).is_err_and(|e| e.contains("Q1")));
    sheet.set_virtual_label(end(r, 1), "Q1:4")?;
    assert!(reopen(&sheet).is_err_and(|e| e.contains("Q1")));
    sheet.set_virtual_label(end(r, 1), "@unpaired")?;
    assert!(reopen(&sheet).is_err_and(|e| e.contains("unpaired")));
    sheet.set_virtual_label(end(r, 1), "")?;
    // The exported secondary pad is one square nearer the first pad.
    place(&mut sheet, "GND", Point::new(2, 0), "");
    assert!(reopen(&sheet).is_err_and(|e| e.contains("connections")));
    Ok(())
}

#[test]
fn one_terminal_can_join_shared_names_and_direct_addresses() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let source = place(&mut sheet, "V", Point::new(0, 0), "5");
    let r = place(&mut sheet, "R", Point::new(10, 0), "47");
    let c = place(&mut sheet, "C", Point::new(20, 0), "10n");
    let l = place(&mut sheet, "L", Point::new(30, 0), "1m");
    for (i, label) in ["@VIN", "C1.2", "L1:1"].iter().enumerate() {
        sheet.add_virtual_label(
            end(source, 1),
            label,
            Point::new(0, i32::try_from(i).unwrap()),
        )?;
    }
    sheet.set_virtual_label(end(r, 1), "@VIN")?;
    let saved = reopen(&sheet)?;
    let nets = netlist::nets(&saved);
    assert_eq!(nets.len(), 1);
    assert_eq!(
        nets[0].pins,
        [
            (source, "+".into()),
            (r, "1".into()),
            (c, "2".into()),
            (l, "1".into())
        ]
    );
    Ok(())
}

#[test]
fn a_new_pin_on_an_existing_wire_cannot_join_a_separate_net() {
    let mut sheet = Sheet::default();
    place(&mut sheet, "R", Point::new(0, 0), "47");
    sheet.draw_wire(Point::new(3, 0), Point::new(5, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(2, 0), Point::new(2, 5), WireKind::Wire);
    assert!(reopen(&sheet).is_err_and(|e| e.contains("connections")));
}

#[test]
fn rejects_device_and_label_loss() {
    let mut sheet = Sheet::default();
    let id = place(&mut sheet, "GND", Point::default(), "");
    sheet.rename(id, "custom");
    assert!(reopen(&sheet).is_err_and(|e| e.contains("custom")));
    let mut sheet = Sheet::default();
    place(&mut sheet, "Ammeter", Point::default(), "");
    assert!(reopen(&sheet).is_err_and(|e| e.contains("Ammeter")));
}

#[test]
fn untouched_native_circuit_preserves_exact_bytes() -> Result<(), String> {
    let mut sheet = Sheet::default();
    place(&mut sheet, "R", Point::new(20, 0), "33");
    let mut symbols = SymbolLibrary::default();
    let bytes = export_circuit(sheet.document(), &mut symbols)?;
    let native = read_bytes_with_symbols(&bytes, &mut symbols).map_err(|why| why.to_string())?;
    assert_eq!(export_circuit(&native, &mut symbols)?, bytes);
    Ok(())
}
