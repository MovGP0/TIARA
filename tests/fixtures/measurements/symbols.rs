//! Terminal geometry for the generated measurement and startup examples.
use std::collections::BTreeMap;
use tiara_circuit::{
    schematic_document::{Pin, Point},
    symbol_library::{DEFAULT_LIBRARY, SymbolDrawing, SymbolLibrary},
};

pub fn symbols() -> SymbolLibrary {
    let plus = Pin::new("+", Point::default());
    let meter = SymbolDrawing {
        designator: "ZM".into(),
        figures: vec![],
        pins: vec![plus.clone(), Pin::new("-", Point::new(0, 5))],
    };
    let marker = |name: &str| SymbolDrawing {
        designator: name.into(),
        figures: vec![],
        pins: vec![plus.clone()],
    };
    let storage = |name: &str| SymbolDrawing {
        designator: name.into(),
        figures: vec![],
        pins: vec![
            Pin::new("1", Point::default()),
            Pin::new("2", Point::new(5, 0)),
        ],
    };
    SymbolLibrary::holding(
        DEFAULT_LIBRARY,
        BTreeMap::from([
            ("8".into(), meter.clone()),
            ("98".into(), meter),
            ("37".into(), storage("C")),
            ("38".into(), storage("L")),
            ("81".into(), marker("IC")),
            ("83".into(), marker("NS")),
        ]),
    )
}
