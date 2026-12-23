use super::{Asset, Fixture, files, placement};
use std::path::Path;
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::{Drawing, Geometry};

#[test]
fn passive_body_styles_preserve_each_terminal_after_reload() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("passive.tsm");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries");
    for (lib, alternate) in [
        ("kicad/Device.kicad_sym", "IEC 60617"),
        ("cern/SchLib/Capacitors.kicad_sym", "Alternate"),
    ] {
        let items = files::load(&root.join(lib), None)?;
        for (name, count) in alternatives(alternate) {
            let item = items
                .iter()
                .find(|it| it.name == name)
                .ok_or_else(|| format!("Missing {name}"))?;
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(name);
            };
            assert_eq!(symbol.body_styles, ["Standard", alternate]);
            let mut first = None;
            for style in [1, 2] {
                let entry = placement(item, 1, style)?;
                let mut editor = crate::Editor::default();
                let state = editor.place_model(&entry, Point::new(50, 50))?;
                editor.save(&saved)?;
                let restored = crate::Editor::default().open(&saved)?;
                assert_eq!(restored.parts, state.parts, "{name} style {style}");
                let part = &restored.parts[0];
                let body = library_symbol::embedded(part).ok_or("lost passive body")?;
                assert_eq!(body.style, style);
                assert_eq!(body.style_name, symbol.body_styles[usize::from(style - 1)]);
                assert_eq!(body.pins.len(), count);
                assert!(
                    body.pins
                        .iter()
                        .all(|pin| pin.electrical == "passive" && !pin.hidden)
                );
                // Lead lengths can change. Electrical attachment points cannot.
                let endpoints: Vec<_> = part
                    .pin_places()
                    .into_iter()
                    .map(|(number, at)| (number.to_owned(), at))
                    .collect();
                if let Some(original) = &first {
                    assert_eq!(&endpoints, original, "{name}");
                } else {
                    first = Some(endpoints);
                }
                check_shape(&name, body, count);
            }
        }
    }
    Ok(())
}

fn alternatives(style: &str) -> Vec<(String, usize)> {
    if style == "Alternate" {
        return [
            ("Capacitor - polarized", 2),
            ("Capacitor - polarized 1+ 0-", 2),
            ("Capacitor - polarized 1+ 5-", 2),
            ("Capacitor - polarized 1+ 23-", 3),
            ("Capacitor - polarized 1+ 234-", 4),
        ]
        .map(|(name, n)| (name.to_owned(), n))
        .to_vec();
    }
    let mut list = vec![];
    for (count, names) in [
        (
            2,
            "C_US C_Small_US C_Polarized_US C_Polarized_Small_US R_US R_Small_US R_Variable_US",
        ),
        (
            3,
            "C_Polarized_US_Series_2C C_Polarized_Small_US_Series_2C R_Potentiometer_US R_Potentiometer_Trim R_Potentiometer_Trim_US",
        ),
        (4, "R_Shunt_US"),
    ] {
        list.extend(
            names
                .split_whitespace()
                .map(|name| (name.to_owned(), count)),
        );
    }
    list.extend((3..=13).map(|size| (format!("R_Network{size:02}_US"), size + 1)));
    list
}

fn check_shape(name: &str, body: &Drawing, count: usize) {
    let graphics = &body.artwork.graphics;
    let rectangles = graphics
        .iter()
        .filter(|g| matches!(g.geometry, Geometry::Rectangle { .. }))
        .count();
    if name.starts_with('R') {
        let network = name.starts_with("R_Network");
        let expected = if body.style == 2 {
            if network { count } else { 1 }
        } else {
            usize::from(network || name == "R_Potentiometer_Trim")
        };
        assert_eq!(rectangles, expected, "{name}");
    } else {
        let arcs = graphics
            .iter()
            .any(|g| matches!(g.geometry, Geometry::Arc { .. }));
        assert_eq!(arcs, body.style == 1, "{name}");
        if let Some(suffix) = name.strip_prefix("Capacitor - polarized") {
            let negative = suffix
                .strip_prefix(" 1+ ")
                .unwrap_or("2")
                .trim_end_matches('-');
            assert_eq!(body.terminal("1").map(|pin| pin.position_nm), Some([0, 0]));
            for number in negative.chars() {
                let pin = body
                    .terminal(&number.to_string())
                    .unwrap_or_else(|| panic!("{name} lost {number}"));
                assert_eq!(pin.position_nm[0], 7_620_000);
            }
        }
    }
}
