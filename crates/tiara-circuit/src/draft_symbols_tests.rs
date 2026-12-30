use super::*;
use crate::schematic_document::{Pin, Point, Sheet};

#[test]
fn instrument_assets_follow_the_electrical_channel_order() {
    let catalogue: Catalogue =
        serde_json::from_str(include_str!("../../../glyph/symbols/instruments.json")).unwrap();
    assert_eq!(catalogue.symbols.len(), 13);
    let mut prefixes = std::collections::BTreeSet::new();
    for (kind, _) in bench_instruments() {
        let body = definition(kind).unwrap();
        let device = body.instrument.as_ref().unwrap();
        assert!(is_instrument(kind));
        assert!(!body.native_stock);
        assert!(prefixes.insert(&device.designator));
        assert!(body.svg().contains("<path"));
        let channels = match kind {
            "Oscilloscope" => 4,
            "PowerSupply" => 3,
            "XYRecorder" | "FunctionGenerator" | "SpectrumAnalyzer" | "NetworkAnalyzer" => 2,
            "PatternGenerator" | "LogicAnalyzer" => 16,
            _ => 1,
        };
        let digital = channels == 16;
        assert_eq!(
            body.pins.len(),
            if digital { channels } else { channels * 2 }
        );
        let mut points = std::collections::BTreeSet::new();
        for (i, pin) in body.pins.iter().enumerate() {
            let output = match kind {
                "PowerSupply" | "FunctionGenerator" | "PatternGenerator" | "RFGenerator" => true,
                "NetworkAnalyzer" => i < 2,
                "SpectrumAnalyzer" => i >= 2,
                _ => false,
            };
            assert_eq!(pin.x, if output { 6 } else { -6 });
            assert!(points.insert((pin.x, pin.y)));
            if digital {
                assert_eq!(pin.name, format!("D{i}"));
            } else {
                assert!(pin.name.ends_with(if i % 2 == 0 { '+' } else { '-' }));
            }
            assert!(body.svg().contains(&format!(">{}</text>", pin.name)));
        }
    }
}

#[test]
fn shared_draft_asset_has_authored_bodies_and_explicit_terminal_contracts() {
    let source = include_str!("../../../glyph/symbols/draft.json");
    let catalogue: Catalogue = serde_json::from_str(source).unwrap();
    assert_eq!(catalogue.symbols.len(), 21);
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
            _ if power_default(kind).is_some() => vec![Pin::new("1", Point::new(0, 0))],
            "G" => vec![
                Pin::new("1", Point::new(-3, 0)),
                Pin::new("2", Point::new(3, 0)),
                Pin::new("3", Point::new(-1, 3)),
                Pin::new("4", Point::new(1, 3)),
            ],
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
        assert_eq!(for_part(&part).unwrap().svg(), definition.svg());
        if matches!(kind, "Voltmeter" | "Ohmmeter" | "ImpedanceMeter") {
            part.pins[0].offset = Point::new(-3, -1);
            part.pins[1].offset = Point::new(-3, 1);
            let current = for_part(&part).unwrap();
            assert_ne!(current.svg(), definition.svg());
            assert_eq!(current.svg(), placement(kind).unwrap().svg());
        }
        assert_eq!(
            definition.native_stock,
            matches!(kind, "R" | "C" | "L" | "V" | "I" | "GND")
        );
        part.pins[0].offset.x += 1;
        assert!(!definition.matches(&part));
        assert!(for_part(&part).is_none());
    }
    for unknown in ["constructor", "toString", "__proto__", "unknown"] {
        assert!(definition(unknown).is_none());
    }
}

#[test]
fn generator_adds_sync_pairs_around_the_original_outputs() {
    let symbol = placement("FunctionGenerator").unwrap();
    let pins: Vec<_> = symbol
        .pins
        .iter()
        .map(|p| (p.name.as_str(), p.x, p.y))
        .collect();
    assert_eq!(
        pins,
        [
            ("CH1+", 6, -3),
            ("CH1-", 6, -1),
            ("CH2+", 6, 1),
            ("CH2-", 6, 3),
            ("CNT+", -6, -1),
            ("CNT-", -6, 1),
            ("SY1+", 6, -7),
            ("SY1-", 6, -5),
            ("SY2+", 6, 5),
            ("SY2-", 6, 7)
        ]
    );
    let svg = symbol.svg();
    for (name, _, _) in pins {
        assert!(svg.contains(&format!(">{name}</text>")));
    }
}
