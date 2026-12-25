// The same test-only pin library serves the circuit, simulation and desktop tests.
pub(super) fn symbols() -> tiara_circuit::symbol_library::SymbolLibrary {
    use std::collections::BTreeMap;
    use tiara_circuit::schematic_document::Pin;
    use tiara_circuit::symbol_library::{DEFAULT_LIBRARY, SymbolDrawing, SymbolLibrary};

    let pins: BTreeMap<String, Vec<Pin>> = serde_json::from_str(include_str!("pins.json")).unwrap();
    let drawings = pins
        .into_iter()
        .map(|(code, pins)| {
            let drawing = SymbolDrawing {
                designator: "U".into(),
                figures: Vec::new(),
                pins,
            };
            (code, drawing)
        })
        .collect();
    SymbolLibrary::holding(DEFAULT_LIBRARY, drawings)
}
