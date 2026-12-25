/// Minimal meter and generator symbols for the test circuits. Stock TIARA
/// symbols provide the remaining terminals, including the voltmeter.
pub(super) fn symbols() -> tiara_circuit::symbol_library::SymbolLibrary {
    use std::collections::BTreeMap;
    use tiara_circuit::schematic_document::{Pin, Point};
    use tiara_circuit::symbol_library::{DEFAULT_LIBRARY, SymbolDrawing, SymbolLibrary};

    let drawing = |name: &str, pins: &[(&str, i32, i32)]| SymbolDrawing {
        designator: name.into(),
        figures: Vec::new(),
        pins: pins
            .iter()
            .map(|&(pin, x, y)| Pin::new(pin, Point::new(x, y)))
            .collect(),
    };
    let ammeter = drawing("A", &[("1", 0, 0), ("2", 0, 5)]);
    let power = drawing("P", &[("1", 0, 0), ("2", 0, 5), ("3", 4, 5), ("4", 4, 10)]);
    let generator = drawing("IG", &[("+", 0, 0), ("-", 5, 0)]);
    SymbolLibrary::holding(
        DEFAULT_LIBRARY,
        BTreeMap::from([
            ("6".into(), ammeter),
            ("7".into(), power),
            ("15".into(), generator),
        ]),
    )
}
