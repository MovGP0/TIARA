use super::{Asset, Fixture, files, placement};
use std::path::Path;
use tiara_circuit::{library_symbol, netlist, schematic_document::Point};
use tiara_parts::drawing::{Drawing, Geometry};

#[test]
fn diode_library_styles_keep_every_unit_and_physical_connection() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("diode-units.tsm");
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Diode.kicad_sym");
    let items = files::load(&path, None)?;
    let mut unit_count = 0;
    for item in &items {
        let name = item.name.as_str();
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"], "{name}");
        let units = symbol.pins.iter().map(|p| p.unit).max().unwrap_or(1).max(1);
        for unit in 1..=units {
            unit_count += 1;
            let source: Vec<_> = symbol
                .pins
                .iter()
                .filter(|p| p.unit == 0 || p.unit == unit)
                .filter(|p| !(p.hidden && p.electrical == "no_connect"))
                .collect();
            let mut original = None;
            for style in [1, 2] {
                let mut editor = crate::Editor::default();
                let entry = placement(item, unit, style)
                    .map_err(|why| format!("{name} unit {unit} style {style} {why}"))?;
                let state = editor.place_model(&entry, Point::new(50, 50))?;
                editor.save(&saved)?;
                let restored = crate::Editor::default().open(&saved)?;
                assert_eq!(
                    restored.parts, state.parts,
                    "{name} unit {unit} style {style}"
                );
                let part = &restored.parts[0];
                let body = library_symbol::embedded(part).ok_or("lost diode unit")?;
                assert_eq!(body.style, style);
                assert_eq!(body.style_name, symbol.body_styles[usize::from(style - 1)]);
                assert_eq!(body.pins.iter().collect::<Vec<_>>(), source, "{name}");
                assert!(!body.artwork.graphics.is_empty(), "{name}");
                let endpoints: Vec<_> = part
                    .pin_places()
                    .into_iter()
                    .map(|(number, at)| (number.to_owned(), at))
                    .collect();
                if let Some(first) = &original {
                    assert_eq!(&endpoints, first, "{name} unit {unit}");
                    check_polarity(name, unit, body);
                } else {
                    original = Some(endpoints);
                }
                if name == "IDDD04G65C6" {
                    // Two unused pads, three parallel anodes and five parallel cathodes.
                    for (lead, expected) in [
                        ("3", vec!["3", "4", "5"]),
                        ("6", vec!["6", "7", "8", "9", "10"]),
                    ] {
                        let from = part
                            .pin_places()
                            .into_iter()
                            .find(|(n, _)| *n == lead)
                            .ok_or("missing diode lead")?
                            .1;
                        let to = Point::new(from.x, from.y + 1);
                        editor.edit(crate::Edit::Wire { from, to })?;
                        editor.save(&saved)?;
                        let doc = tiara_core::macro_file::read(&saved)
                            .map_err(|why| why.to_string())?
                            .circuit;
                        let net = netlist::net_at(&doc, to).ok_or("missing diode net")?;
                        let mut actual: Vec<_> = net.pins.iter().map(|(_, n)| n.as_str()).collect();
                        actual.sort_unstable();
                        let mut expected = expected;
                        expected.sort_unstable();
                        assert_eq!(actual, expected);
                    }
                }
            }
        }
    }
    assert_eq!(items.len(), 763);
    assert_eq!(unit_count, 820);
    Ok(())
}

fn check_polarity(name: &str, unit: u16, body: &Drawing) {
    let graphics = &body.artwork.graphics;
    let paths: Vec<_> = graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Polyline { points } => Some(points.as_slice()),
            _ => None,
        })
        .collect();
    let mut tips: Vec<_> = paths
        .iter()
        .filter(|p| p.len() == 4 && p[0] == p[3])
        .map(|p| p[2])
        .collect();
    // Drawing order does not determine the physical pin order.
    tips.sort_unstable();
    let x = 1_270_000;
    match (name, unit) {
        ("BAT160A" | "BAT54A", _) | ("BAV756S", 2) => {
            assert_eq!(tips, [[-3 * x, 0], [3 * x, 0]]);
        }
        ("BAT160C" | "BAT54C", _) | ("BAV756S", 1) => {
            assert_eq!(tips, [[-x, 0], [x, 0]]);
        }
        ("BAT160S" | "BAV99" | "BAV99S", _) => {
            assert_eq!(tips, [[-x, 0], [3 * x, 0]]);
        }
        ("BAT54S" | "BAT54SW", _) => {
            assert_eq!(tips, [[-1_905_000, 0], [3 * x, 0]]);
        }
        ("C3D16060D", _) => {
            assert_eq!(tips, [[0, -2 * x], [0, 2 * x]]);
        }
        ("2BZX84Cxx", _) => {
            assert_eq!(tips, [[-2 * x, x], [2 * x, x]]);
        }
        ("1N6263" | "IDDD04G65C6" | "BAT54SDW", _) => {
            assert_eq!(tips, [[-x, 0]]);
            let hook = paths
                .iter()
                .find(|p| p.len() == 6)
                .unwrap_or_else(|| panic!("{name} lost Schottky bar"));
            assert!(hook[0][0] < -x && hook[5][0] > -x);
            assert_eq!((hook[2][0], hook[3][0]), (-x, -x));
        }
        _ => {}
    }
    if name == "BAV99" {
        for (number, role) in [("1", "A1"), ("2", "K2"), ("3", "K1A2")] {
            assert_eq!(body.terminal(number).map(|p| p.name.as_str()), Some(role));
        }
    }
    if name == "BAV99S" {
        let (number, role) = if unit == 1 {
            ("6", "K1A2")
        } else {
            ("3", "K3A4")
        };
        assert_eq!(body.terminal(number).map(|p| p.name.as_str()), Some(role));
    }
}
