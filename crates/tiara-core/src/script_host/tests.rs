use super::*;
use crate::schematic_document::{Pin, Point, Sheet, WireKind};

#[test]
fn headless_sheet_keeps_node_ids_across_wire_reordering() -> Result<(), ReadError> {
    let a = Point::new(0, 0);
    let b = Point::new(10, 0);
    let mut sheet = Sheet::default();
    let part = sheet.place_pinned("Resistor", a, vec![Pin::new("1", Point::default())]);
    let other = sheet.place("Probe", b);
    let mut reordered = Sheet::holding(sheet.document().clone());
    let start = Point::new(0, 20);
    let end = Point::new(10, 20);
    sheet.draw_wire(a, b, WireKind::Wire);
    sheet.draw_wire(start, end, WireKind::Bus);
    reordered.draw_wire(end, start, WireKind::Bus);
    reordered.draw_wire(b, a, WireKind::Wire);
    let snapshot = Snapshot::capture(sheet.document(), None)?;
    let host: &dyn Host = &snapshot;
    let node = &host.nodes(0)[0];
    assert_eq!(
        node.id,
        NodeId::Pin {
            part: part.number(),
            pin: "1".into()
        }
    );
    assert_eq!(node.terminals, 2);
    let terminals = host.terminals(&node.id, 0)?;
    assert_eq!(terminals[0].pin.as_deref(), Some("1"));
    assert_eq!(terminals[1].part, other.number());
    assert_eq!(terminals[1].pin, None);
    assert!(host.curves(0).is_empty());
    let second = Snapshot::capture(reordered.document(), None)?;
    assert_eq!(second.nodes(0)[1].id, node.id);
    assert_eq!(second.nodes(0)[0].id, host.nodes(0)[1].id);
    assert_eq!(second.terminals(&node.id, 0)?, terminals);
    assert_eq!(
        Snapshot::capture(&Document::default(), None)?.terminals(&node.id, 0),
        Err(ReadError::MissingNode)
    );
    Ok(())
}

#[test]
fn curve_keys_preserve_duplicate_names_and_gaps() -> Result<(), ReadError> {
    let table = Table {
        columns: ["time", "V(out)", "V(out)"].map(String::from).to_vec(),
        rows: vec![
            vec![0., 1., 2.],
            vec![1., 3.],
            vec![2., 4., f64::NAN],
            vec![f64::INFINITY, 5., 6.],
        ],
    };
    let sheet = Document::default();
    let snapshot = Snapshot::capture(&sheet, Some(&table))?;
    let host: &dyn Host = &snapshot;
    let key = &host.curves(0)[1].id;
    assert_ne!(*key, host.curves(0)[0].id);
    assert_eq!(
        host.samples(key, 0)?,
        [Some(Sample { x: 0., y: 2. }), None, None, None]
    );
    let changed = Table {
        columns: ["time", "I(R1)", "V(out)", "V(out)"]
            .map(String::from)
            .to_vec(),
        rows: vec![vec![0., 3., 1., 2.]],
    };
    let next = Snapshot::capture(&sheet, Some(&changed))?;
    assert_eq!(next.samples(key, 0)?, [Some(Sample { x: 0., y: 2. })]);
    assert_eq!(
        host.samples(&next.curves(0)[0].id, 0),
        Err(ReadError::MissingCurve)
    );
    Ok(())
}

#[test]
fn every_read_is_bounded_even_for_extreme_offsets() -> Result<(), ReadError> {
    let mut sheet = Sheet::default();
    for y in 0..=i32::try_from(PAGE_SIZE).unwrap_or_default() {
        let at = Point::new(0, y);
        sheet.draw_wire(at, Point::new(5, y), WireKind::Wire);
        sheet.place("Probe", Point::default());
    }
    let mut table = Table {
        columns: vec!["x".into(); PAGE_SIZE + 2],
        rows: vec![vec![1., 2.]; PAGE_SIZE + 1],
    };
    let snapshot = Snapshot::capture(sheet.document(), Some(&table))?;
    let host: &dyn Host = &snapshot;
    let node = &host.nodes(0)[0].id;
    let curve = &host.curves(0)[0].id;
    for (offset, expected) in [(0, PAGE_SIZE), (PAGE_SIZE, 1), (usize::MAX, 0)] {
        assert_eq!(host.nodes(offset).len(), expected);
        assert_eq!(host.terminals(node, offset)?.len(), expected);
        assert_eq!(host.curves(offset).len(), expected);
        assert_eq!(host.samples(curve, offset)?.len(), expected);
    }
    table.columns[1] = "Ω".repeat(LABEL_BYTES);
    assert!(matches!(
        Snapshot::capture(sheet.document(), Some(&table)),
        Err(ReadError::LabelTooLong)
    ));
    Ok(())
}
