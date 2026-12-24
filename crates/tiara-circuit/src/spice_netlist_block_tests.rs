use super::*;
use crate::schematic_document::{Pin, Point, Sheet, WireKind, block::BlockSymbol};

type Checked = Result<(), Box<dyn std::error::Error>>;

fn stock(kind: &str) -> Vec<Pin> {
    crate::draft_symbols::definition(kind)
        .unwrap()
        .pins
        .iter()
        .map(|p| Pin::new(&p.name, Point::new(p.x, p.y)))
        .collect()
}
fn pair() -> (Sheet, Point, Point) {
    let doc = BlockSymbol::body("Stage", ["", "OUT", "", "IN"]).unwrap();
    let out = doc.parts()[0].at;
    let input = doc.parts()[1].at;
    (Sheet::holding(doc), input, out)
}

fn mapped(sheet: &Sheet, output: &str) -> Result<Wiring, String> {
    let doc = sheet.document();
    let ports = doc
        .macro_ports()
        .into_iter()
        .map(|(id, _)| id)
        .collect::<Vec<_>>();
    Wiring::bind(doc, &ports, &[&output.to_owned(), &"11".to_owned()], "XM3_")
}

#[test]
fn ports_use_saved_pin_ids_and_inner_nodes_are_private() -> Checked {
    let (mut sheet, input, out) = pair();
    let a = Point::new(50, 20);
    let b = a.moved(12, 0);
    sheet.place_pinned_with_value("R", a, stock("R"), "1k");
    sheet.place_pinned_with_value("R", b, stock("R"), "1k");
    sheet.draw_wire(input, a.moved(-3, 0), WireKind::Wire);
    sheet.draw_wire(a.moved(3, 0), b.moved(-3, 0), WireKind::Wire);
    sheet.draw_wire(out, b.moved(3, 0), WireKind::Wire);
    let inner = mapped(&sheet, "42")?;
    let attached = |p| {
        inner
            .nets
            .iter()
            .find(|n| n.holds(p))
            .map(|n| inner.numbers[&n.number].as_str())
    };
    assert_eq!(attached(a.moved(-3, 0)), Some("11"));
    assert_eq!(attached(a.moved(3, 0)), Some("XM3_N2"));
    assert_eq!(attached(b.moved(3, 0)), Some("42"));
    sheet.place_pinned("GND", out, stock("GND"));
    assert!(mapped(&sheet, "42").is_err_and(|e| e.contains("short node 42")));
    mapped(&sheet, "0")?;
    Ok(())
}

#[test]
fn missing_wires_stubs_buses_and_shorted_ports_are_refused() {
    let (mut sheet, input, out) = pair();
    assert!(mapped(&sheet, "1").is_err_and(|e| e.contains("OUT has no inner wire")));
    sheet.draw_wire(input, out, WireKind::Wire);
    assert!(mapped(&sheet, "1").is_err_and(|e| e.contains("shorted")));
    sheet.undo();
    sheet.draw_wire(input, out, WireKind::Bus);
    assert!(mapped(&sheet, "1").is_err_and(|e| e.contains("bus")));
    sheet.undo();
    sheet.draw_wire(input, input.moved(-2, 0), WireKind::Wire);
    sheet.draw_wire(out, out.moved(2, 0), WireKind::Wire);
    assert!(mapped(&sheet, "1").is_err_and(|e| e.contains("no inner component")));
}
