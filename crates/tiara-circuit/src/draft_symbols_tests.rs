use super::*;
use crate::schematic_document::{Pin, Point, Sheet};

#[test]
fn shared_draft_asset_has_authored_bodies_and_explicit_terminal_contracts() {
    let source = include_str!("../../../glyph/symbols/draft.json");
    let catalogue: Catalogue = serde_json::from_str(source).unwrap();
    assert_eq!(catalogue.symbols.len(), 11);
    assert!(source.contains("\"spdxLicenseIdentifier\": \"MIT\""));
    for kind in catalogue.symbols.keys().map(String::as_str) {
        let definition = definition(kind).unwrap();
        assert!(!definition.elements.is_empty());
        assert!(definition.bounds.left < definition.bounds.right);
        assert!(definition.bounds.top < definition.bounds.bottom);
        assert!(definition.svg().contains("<path"));
        assert!(!definition.svg().contains("<image"));
        let expected = match kind {
            "Voltmeter" | "Ammeter" | "Ohmmeter" | "ImpedanceMeter" => vec![
                Pin::new("+", Point::new(-3, 0)),
                Pin::new("-", Point::new(3, 0)),
            ],
            "D" => vec![
                Pin::new("A", Point::new(-3, 0)),
                Pin::new("K", Point::new(3, 0)),
            ],
            "GND" => vec![Pin::new("0", Point::new(0, 0))],
            "V" => vec![
                Pin::new("+", Point::new(0, -3)),
                Pin::new("-", Point::new(0, 3)),
            ],
            "I" => vec![
                Pin::new("1", Point::new(0, 3)),
                Pin::new("2", Point::new(0, -3)),
            ],
            _ => vec![
                Pin::new("1", Point::new(-3, 0)),
                Pin::new("2", Point::new(3, 0)),
            ],
        };
        let mut sheet = Sheet::default();
        sheet.place_pinned_with_value(kind, Point::new(10, 20), expected, "owned");
        let mut part = sheet.document().parts()[0].clone();
        assert!(definition.matches(&part));
        assert_eq!(
            definition.native_stock,
            matches!(kind, "R" | "C" | "L" | "V" | "I" | "GND")
        );
        part.pins[0].offset.x += 1;
        assert!(!definition.matches(&part));
    }
    for unknown in ["constructor", "toString", "__proto__", "unknown"] {
        assert!(definition(unknown).is_none());
    }
}
