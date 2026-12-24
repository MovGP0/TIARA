use super::*;
use crate::schematic_document::{Pin as Contact, Sheet as Editor};
use tiara_format_altium_schematic::{Altium, SchDoc};
use tiara_format_ports::{Export, Import};

#[test]
fn mirror_then_rotate_keeps_electrical_endpoint() -> io::Result<()> {
    let mut doc = Editor::default();
    let id = doc.load_part(
        "Resistor",
        Point::new(-5, 2),
        Rotation::Quarter,
        true,
        "R1",
        "10k",
    );
    doc.load_grid_pins(
        id,
        vec![
            Contact::new("A", Point::new(-1, 0)),
            Contact::new("B", Point::new(1, 0)).facing(Facing::Right),
        ],
        false,
    );
    doc.load_wire(
        &[Point::new(-5, 3), Point::new(-3, 3)],
        Some(("OUT".into(), true)),
    );
    let exported = Mapper.to_record(doc.document())?;
    let pin = &exported.components[0].pins[0];
    assert_eq!(pin.direction, Direction::South);
    assert_eq!(pin.at, Location { x: 50, y: 50 });
    assert_eq!(pin.at, exported.wires[0].start);
    assert_eq!(exported.labels[0].text, "OUT");
    let mut bytes = Vec::new();
    Altium.export(&exported, &mut bytes)?;
    let records: SchDoc = Altium.import(&bytes)?;
    assert_eq!(
        records.records()[2].field("Location.Y"),
        Some(b"55".as_slice())
    );
    assert_eq!(
        records.records()[2].field("PinConglomerate"),
        Some(b"35".as_slice())
    );
    Ok(())
}

#[test]
fn disconnected_names_cannot_create_new_joins() {
    let mut doc = Editor::default();
    for y in [0, 5] {
        doc.load_wire(
            &[Point::new(0, y), Point::new(2, y)],
            Some(("OUT".into(), true)),
        );
    }
    assert!(Mapper.to_record(doc.document()).is_err());
}

#[test]
fn unknown_pins_and_oversized_sheet_are_rejected() {
    let mut doc = Editor::default();
    doc.load_pinned_part("X", Point::new(0, 0), "X1", "", Vec::new());
    assert!(Mapper.to_record(doc.document()).is_err());
    let mut doc = Editor::default();
    doc.load_pinned_part(
        "R",
        Point::new(i32::MIN, 0),
        "R1",
        "",
        vec![Contact::new("1", Point::new(-1, 0))],
    );
    assert!(Mapper.to_record(doc.document()).is_err());
}
#[test]
fn ambiguous_junctions_cannot_join_separate_nets() {
    let mut doc = Editor::default();
    doc.load_wire(&[Point::new(0, 0), Point::new(6, 3)], None);
    doc.load_wire(&[Point::new(2, 1), Point::new(2, 4)], None);
    assert!(Mapper.to_record(doc.document()).is_err());
}

#[test]
fn palette_pins_point_out_of_the_body_before_and_after_rotation() -> io::Result<()> {
    use Direction::{East, North, South, West};
    let mut doc = Editor::default();
    for (kind, at) in [("V", Point::new(0, 0)), ("R", Point::new(9, 0))] {
        let symbol =
            crate::draft_symbols::definition(kind).ok_or_else(|| invalid("Missing draft"))?;
        let pins = symbol
            .pins
            .iter()
            .map(|p| Contact::new(&p.name, Point::new(p.x, p.y)))
            .collect();
        doc.place_pinned(kind, at, pins);
    }
    let directions = |sheet: &Sheet| {
        sheet
            .components
            .iter()
            .flat_map(|part| part.pins.iter().map(|p| p.direction))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        directions(&Mapper.to_record(doc.document())?),
        [North, South, West, East]
    );
    doc.rotate_selection(true);
    assert_eq!(
        directions(&Mapper.to_record(doc.document())?),
        [North, South, North, South]
    );
    Ok(())
}

#[test]
fn projection_identifies_the_part_that_needs_explicit_pins() {
    let mut doc = Editor::default();
    doc.place_as("Unknown", Point::new(0, 0), Rotation::None, false, "U42");
    assert!(
        Mapper
            .to_record(doc.document())
            .is_err_and(|e| e.to_string().contains("U42"))
    );
}
