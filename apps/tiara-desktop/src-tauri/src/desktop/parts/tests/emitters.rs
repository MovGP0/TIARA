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
                check_rays(name, &drawing, kicad_emitter_count(name, &drawing));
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

#[test]
fn cern_led_styles_preserve_wiring_and_optical_direction() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cern-led.tsm");
    let library = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/LEDs & Displays.kicad_sym");
    let mut counts = (0, 0, 0, 0);
    for item in files::load(&library, None)? {
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(item.name);
        };
        if symbol.body_styles.len() == 1 {
            continue;
        }
        counts.0 += 1;
        let units = symbol.pins.iter().map(|pin| pin.unit).max().unwrap_or(1);
        for unit in 1..=units {
            let drawing = verify_wired_styles(&item, unit, &saved)?;
            let emitters = match drawing.pins.len() {
                2 | 3 => 1,
                4 if drawing
                    .pins
                    .iter()
                    .any(|p| matches!(p.name.as_str(), "AC" | "CC")) =>
                {
                    3
                }
                4 => 2,
                6 => 3,
                _ => panic!("unexpected emitter pinout on {}", item.name),
            };
            check_rays(&item.name, &drawing, emitters);
            check_cern_polarity(&item.name, &drawing, emitters);
            check_cern_pad_names(&item.name, &drawing);
            counts.1 += 1;
            counts.2 += drawing.pins.len();
            counts.3 += emitters;
        }
    }
    assert_eq!(counts, (86, 174, 413, 214));
    Ok(())
}

fn check_cern_polarity(name: &str, drawing: &Drawing, emitters: usize) {
    // Each package in this group has its emitters facing the same way.
    // The light bars fold their cathode leads back to the left.
    let left_cathodes = drawing
        .pins
        .iter()
        .any(|p| p.angle == 0 && p.name.starts_with('C'));
    let mut forward = 0;
    let mut reverse = 0;
    for graphic in &drawing.artwork.graphics {
        let Geometry::Polyline { points } = &graphic.geometry else {
            continue;
        };
        let &[a, b, tip, end] = points.as_slice() else {
            continue;
        };
        if graphic.fill != Fill::None || a != end || a[0] != b[0] {
            continue;
        }
        assert_eq!(a[1] + b[1], 2 * tip[1], "{name}");
        let bar = drawing.artwork.graphics.iter().any(|g| {
            matches!(&g.geometry, Geometry::Polyline { points }
                if matches!(points.as_slice(), [lo, hi] if lo[0] == tip[0] && hi[0] == tip[0]
                    && lo[1] == b[1] && hi[1] == a[1]))
        });
        assert!(bar, "{name} missing cathode bar");
        if (tip[0] < a[0]) == left_cathodes {
            forward += 1;
        } else {
            reverse += 1;
        }
    }
    assert_eq!(forward, emitters, "{name}");
    // Würth 150080M153000 has protection diodes on green and blue.
    assert_eq!(
        reverse,
        if name == "LED Red-Green-Blue 1CR_2CG_3CB_4AC" {
            2
        } else {
            0
        },
        "{name}"
    );
}

fn check_cern_pad_names(name: &str, drawing: &Drawing) {
    let pads = match name {
        "LED Red-Blue-Green 1AR_2CC_3AB_4AG" => ["AR", "CC", "AB", "AG"],
        "LED Red-Green-Blue 1AC_2CR_3CG_4CB" => ["AC", "CR", "CG", "CB"],
        "LED Red-Green-Blue 1CR_2AC_3CG_4CB" => ["CR", "AC", "CG", "CB"],
        "LED Red-Green-Blue 1CR_2CG_3CB_4AC" => ["CR", "CG", "CB", "AC"],
        "LED x2 Blue-Red 1CB 2AB 3AR 4CR" => ["CB", "AB", "AR", "CR"],
        "LED x2 Blue-Yellow 1CB 2AB 3AY 4CY" => ["CB", "AB", "AY", "CY"],
        "LED x2 Green-Yellow 1AG 2CG 3CY 4AY" => ["AG", "CG", "CY", "AY"],
        "LED x2 Red-Green 1AG 2CG 3AR 4CR" => ["AG", "CG", "AR", "CR"],
        "LED_AVAGO_HLMP-2300" | "LED_AVAGO_HLMP-2400" | "LED_AVAGO_HLMP-2500" => {
            ["1C", "1A", "2C", "2A"]
        }
        _ => return,
    };
    for (number, role) in ["1", "2", "3", "4"].iter().zip(pads) {
        assert_eq!(
            drawing.terminal(number).map(|p| p.name.as_str()),
            Some(role),
            "{name} pad {number}"
        );
    }
}

fn kicad_emitter_count(name: &str, drawing: &Drawing) -> usize {
    if name.starts_with("LED_Cree_") {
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
    }
}

fn check_rays(name: &str, drawing: &Drawing, count: usize) {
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
