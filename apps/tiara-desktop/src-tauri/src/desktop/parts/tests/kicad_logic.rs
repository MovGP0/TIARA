use super::{Asset, Fixture, files, placement};
use std::path::Path;
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::{Drawing, Geometry};

#[test]
fn kicad_logic_styles_keep_their_terminals_after_reload() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("kicad-logic.tsm");
    let mut reviewed = 0;
    for lib in ["74xx", "74xGxx"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../../libraries/kicad/{lib}.kicad_sym"));
        for item in files::load(&path, None)? {
            let Asset::Symbol(component) = &item.asset else {
                continue;
            };
            let names = &component.body_styles;
            if !names.iter().any(|name| name == "IEC 60617") {
                continue;
            }
            reviewed += 1;
            let last = u16::try_from(names.len()).map_err(|e| e.to_string())?;
            if item.name == "7400" {
                assert_eq!(names, &["Standard", "De Morgan", "IEC 60617"]);
            }
            let units = component
                .pins
                .iter()
                .map(|p| p.unit)
                .max()
                .ok_or("missing gate pins")?;
            for unit in 1..=units {
                let mut original = None;
                for style in 1..=last {
                    let entry = placement(&item, unit, style)?;
                    let mut editor = crate::Editor::default();
                    let state = editor.place_model(&entry, Point::new(40, 40))?;
                    editor.save(&saved)?;
                    let restored = crate::Editor::default().open(&saved)?;
                    assert_eq!(
                        state.parts, restored.parts,
                        "{} unit {unit} style {style}",
                        item.name
                    );
                    let part = &restored.parts[0];
                    let body = library_symbol::embedded(part).ok_or("missing drawing")?;
                    assert_eq!(body.style, style);
                    assert_eq!(body.style_name, names[usize::from(style - 1)]);
                    let endpoints: std::collections::BTreeMap<_, _> = part
                        .pin_places()
                        .into_iter()
                        .map(|(number, at)| (number.to_owned(), at))
                        .collect();
                    assert_eq!(
                        &endpoints,
                        original.get_or_insert_with(|| endpoints.clone()),
                        "{} unit {unit}",
                        item.name
                    );
                    if body.style_name == "IEC 60617" {
                        verify_iec(body, &item.name);
                    } else if body.style_name == "De Morgan" && item.name == "7400" && unit <= 4 {
                        assert_eq!(
                            body.pins.iter().filter(|p| p.shape == "inverted").count(),
                            2
                        );
                    }
                }
            }
        }
    }
    assert!(reviewed >= 92);
    Ok(())
}

fn verify_iec(body: &Drawing, name: &str) {
    let graphics = &body.artwork.graphics;
    let Some((start, end)) = graphics.iter().find_map(|g| match g.geometry {
        Geometry::Rectangle { start, end } => Some((start, end)),
        _ => None,
    }) else {
        panic!("missing {name} rectangle")
    };
    let mark = graphics.iter().find_map(|g| match &g.geometry {
        Geometry::Text { label } => Some(label.value.as_str()),
        _ => None,
    });
    if body.pins.iter().all(|p| p.electrical == "power_in") {
        assert_eq!(body.pins.len(), 2);
        assert!(mark.is_none());
    } else {
        assert!(matches!(mark, Some("1" | "&" | "≥1" | "=1")));
        if name == "7400" {
            assert_eq!(mark, Some("&"));
            assert!(
                body.pins
                    .iter()
                    .any(|p| p.electrical == "output" && p.shape == "inverted")
            );
        }
    }
    let top = start[1].max(end[1]);
    let bottom = start[1].min(end[1]);
    for pin in &body.pins {
        let [x, y] = pin.position_nm;
        let length = pin.length_nm;
        let connected = match pin.angle {
            0 => x + length == start[0] && (bottom..top).contains(&y),
            180 => x - length == end[0] && (bottom..top).contains(&y),
            90 => y + length == bottom && (start[0]..end[0]).contains(&x),
            270 => y - length == top && (start[0]..end[0]).contains(&x),
            _ => false,
        };
        assert!(connected, "{name} pin {}", pin.number);
    }
}
