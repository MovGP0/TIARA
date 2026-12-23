use super::*;
use crate::{device_catalogue::Symbol, symbol_library::SymbolLibrary};

#[test]
fn four_edges_and_inverted_terminals_keep_their_order() -> Result<(), &'static str> {
    let body = BlockSymbol::body(" Block 1 ", [" Vcc", "Q, ~Q~", "GND", "A\r\nB"])?;
    let interface = body.macro_interface().ok_or("no interface")?;
    assert_eq!(interface.name, "Block 1");
    assert_eq!(interface.terminals, ["Vcc", "Q", "~Q~", "GND", "A", "B"]);
    let mut library = SymbolLibrary::at(None);
    let drawing = library
        .drawing_of(&interface.symbol())
        .ok_or("no drawing")?;
    assert_eq!(
        library.cached_drawing_of(&interface.symbol()),
        Some(&drawing)
    );
    assert_eq!(
        drawing.pins.iter().map(|p| p.facing).collect::<Vec<_>>(),
        [
            Facing::Up,
            Facing::Right,
            Facing::Right,
            Facing::Down,
            Facing::Left,
            Facing::Left
        ]
    );
    assert!(drawing.figures.iter().any(|f| matches!(f,Figure::Text(t) if t.formatted().is_ok_and(|s| s.text=="Q" && s.overbars==[TextRange{start:0,end:1}]))));
    let mut outer = Sheet::default();
    let at = Point::new(1, 2);
    let mut altered = drawing.pins.clone();
    altered[0].offset.x += 1;
    assert!(outer.place_macro(body.clone(), altered, at).is_err());
    let id = outer.place_macro(body, drawing.pins, at)?;
    outer.copy_selection();
    outer.paste(Point::new(50, 0));
    let copy = outer.document().parts()[1].id;
    outer.select(copy, false);
    assert!(outer.enter_macro());
    assert_eq!(outer.document().macro_ports().len(), 6);
    outer.place("R", Point::new(5, 5));
    assert!(outer.leave_macro());
    assert_eq!(
        outer
            .document()
            .macro_body(id)
            .ok_or("original")?
            .parts()
            .len(),
        6
    );
    assert_eq!(
        outer
            .document()
            .macro_body(copy)
            .ok_or("copy")?
            .parts()
            .len(),
        7
    );
    outer.document().validate_macro_interfaces()
}

#[test]
fn block_input_is_bounded_and_unambiguous() -> Result<(), &'static str> {
    for pin in ["", "  ,\n", "A,a", "A~", "~~", "A\tB"] {
        assert!(BlockSymbol::body("B", [pin, "", "", ""]).is_err());
    }
    assert!(BlockSymbol::body(" ", ["X", "", "", ""]).is_err());
    assert!(BlockSymbol::body("B", [&"a,".repeat(513), "", "", ""]).is_err());
    let body = BlockSymbol::body("B", ["~Q~bar", "", "", ""])?;
    let Symbol::Block(mut definition) = body.macro_interface().ok_or("no block")?.symbol() else {
        return Err("wrong symbol");
    };
    definition.counts = [usize::MAX, 1, 1, 1];
    assert!(definition.drawing().is_err());
    Ok(())
}
