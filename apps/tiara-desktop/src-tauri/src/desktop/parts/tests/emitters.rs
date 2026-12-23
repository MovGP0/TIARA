use super::{Asset, Fixture, files, verify_wired_styles};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Fill, Geometry};

#[test]
fn emitter_styles_preserve_wiring_and_optical_direction() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("emitter.tsm");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad");
    let mut counts = (0, 0, 0);
    for library in ["LED", "Diode_Laser"] {
        let items = files::load(&root.join(format!("{library}.kicad_sym")), None)?;
        counts.0 += items.len();
        for item in &items {
            let name = item.name.as_str();
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(name.to_owned());
            };
            let units = symbol
                .pins
                .iter()
                .map(|pin| pin.unit)
                .max()
                .unwrap_or(1)
                .max(1);
            for unit in 1..=units {
                let drawing = verify_wired_styles(item, unit, &saved)?;
                counts.1 += 1;
                counts.2 += drawing.pins.len();
                check_rays(name, &drawing);
                if units == 10 {
                    assert_eq!(
                        drawing.terminal(&unit.to_string()).map(|p| p.name.as_str()),
                        Some("A")
                    );
                    assert_eq!(
                        drawing
                            .terminal(&(21 - unit).to_string())
                            .map(|p| p.name.as_str()),
                        Some("K")
                    );
                }
                if matches!(name, "QLS6A-FKW" | "QLS6B-FKW" | "CLS6B-FKW") {
                    for (i, color) in ["AB", "KB", "AR", "KR", "AG", "KG"].iter().enumerate() {
                        assert_eq!(
                            drawing
                                .terminal(&(i + 1).to_string())
                                .map(|p| p.name.as_str()),
                            Some(*color),
                            "{name}"
                        );
                    }
                }
                if name.starts_with("LED_Cree_") {
                    assert_eq!(drawing.terminal("3").map(|p| p.name.as_str()), Some("PAD"));
                }
                if library == "Diode_Laser" {
                    check_laser(name, &drawing);
                }
            }
        }
    }
    assert_eq!(counts, (69, 123, 450));
    Ok(())
}

fn check_rays(name: &str, drawing: &Drawing) {
    // An optical arrow has a filled triangular head with the point first.
    let mut outward = 0;
    let mut inward = 0;
    for g in &drawing.artwork.graphics {
        let Geometry::Polyline { points } = &g.geometry else {
            continue;
        };
        if g.fill != Fill::Outline {
            continue;
        }
        let &[tip, a, b, end] = points.as_slice() else {
            panic!("unexpected arrowhead on {name}")
        };
        assert_eq!(tip, end);
        assert!(tip[0] > a[0] && tip[0] > b[0], "{name}");
        if tip[1] > a[1] && tip[1] > b[1] {
            outward += 1;
        } else {
            assert!(tip[1] < a[1] && tip[1] < b[1], "{name}");
            inward += 1;
        }
    }
    let count = if name.starts_with("LED_Cree_") {
        4
    } else if drawing.pins.len() == 20 {
        10
    } else if drawing.pins.iter().any(|p| p.name == "K2") {
        2
    } else if drawing
        .pins
        .iter()
        .any(|p| matches!(p.name.as_str(), "G" | "GK" | "KG"))
    {
        3
    } else {
        1
    };
    assert_eq!(outward, 2 * count, "{name}");
    assert_eq!(inward, if name == "PLT5_488" { 2 } else { 0 }, "{name}");
}

fn check_laser(name: &str, drawing: &Drawing) {
    let mut tips = Vec::new();
    let mut crossbars = 0;
    for g in &drawing.artwork.graphics {
        let Geometry::Polyline { points } = &g.geometry else {
            continue;
        };
        if g.fill != Fill::None {
            continue;
        }
        match points.as_slice() {
            [a, _, tip, end] if a == end => tips.push(*tip),
            // The monitor's incoming rays slope the same way, below the laser.
            [a, b] if a[0] < b[0] && a[1] > b[1] && b[1] > 0 => crossbars += 1,
            _ => {}
        }
    }
    assert_eq!(crossbars, 1, "{name} lost coherent emission mark");
    if name == "PLT5_488" {
        tips.sort_unstable();
        assert_eq!(tips, [[1_200_000, -2_540_000], [1_200_000, 2_540_000]]);
        assert_eq!(
            drawing.terminal("2").map(|p| p.position_nm),
            Some([-5_080_000, 0])
        );
    } else {
        assert_eq!(tips, [[-1_250_000, 0]]);
        assert_eq!(drawing.pins.len(), 2, "{name}");
    }
}
