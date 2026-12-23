use super::{Asset, Fixture, files, verify_wired_styles};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Fill, Geometry};

mod packages;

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
fn cern_light_sources_preserve_wiring_and_optical_symbols() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cern-led.tsm");
    let library = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/LEDs & Displays.kicad_sym");
    let mut counts = (0, 0, 0, 0);
    let mut lamps = 0;
    for item in files::load(&library, None)? {
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(item.name);
        };
        if symbol.body_styles.len() == 1 || super::displays::is_display(&item.name) {
            continue;
        }
        if let Some((kind, positions)) = lamp_package(&item.name) {
            let drawing = verify_wired_styles(&item, 1, &saved)?;
            check_signal_lamp(&drawing, kind, positions);
            lamps += 1;
            continue;
        }
        counts.0 += 1;
        let units = symbol.pins.iter().map(|pin| pin.unit).max().unwrap_or(1);
        for unit in 1..=units {
            let drawing = verify_wired_styles(&item, unit, &saved)?;
            let emitters = packages::check(&item.name, unit, &drawing)
                .unwrap_or_else(|| check_cern_polarity(&item.name, &drawing));
            check_rays(&item.name, &drawing, emitters);
            check_cern_pad_names(&item.name, &drawing);
            counts.1 += 1;
            counts.2 += drawing.pins.len();
            counts.3 += emitters;
        }
    }
    assert_eq!(lamps, 6);
    assert_eq!(counts, (120, 240, 600, 337));
    Ok(())
}

// X coordinates in nm, indexed by pad number. CERN's [alt] entries
// are independent symbols with pad 2 at the left, even in Standard.
fn lamp_package(name: &str) -> Option<(&'static str, [i32; 2])> {
    let (kind, positions) = match name.trim_end_matches(" [alt]") {
        "LAMP" => ("IN", [-2_540_000, 7_620_000]),
        "NEON_VCC_A1C" => ("Ne", [-2_540_000, 10_160_000]),
        "LED_SCHNEIDER_ZBVBx7" => ("LED", [-7_620_000, 7_620_000]),
        _ => return None,
    };
    Some((
        kind,
        if name.ends_with(" [alt]") {
            [3_810_000, -3_810_000]
        } else {
            positions
        },
    ))
}

fn check_signal_lamp(drawing: &Drawing, kind: &str, positions: [i32; 2]) {
    assert_eq!(drawing.pins.len(), 2);
    let names = if kind == "LED" {
        ["1", "2"]
    } else {
        ["E1", "E2"]
    };
    for ((number, name), x) in ["1", "2"].into_iter().zip(names).zip(positions) {
        let pin = drawing
            .terminal(number)
            .unwrap_or_else(|| panic!("missing lamp pad {number}"));
        assert_eq!(pin.name, name);
        assert_eq!(pin.electrical, "passive");
        assert_eq!(pin.position_nm, [x, 0]);
        assert_eq!(pin.angle, if x < 0 { 0 } else { 180 });
    }
    // IEC 08-10-01 uses a crossed circle with an adjacent type code.
    let mut labels = Vec::new();
    let mut circles = Vec::new();
    let mut diagonals = Vec::new();
    for g in &drawing.artwork.graphics {
        match &g.geometry {
            Geometry::Text { label } => labels.push(label.value.as_str()),
            Geometry::Circle { center, .. } => circles.push(*center),
            Geometry::Polyline { points } => {
                let &[a, b] = points.as_slice() else {
                    panic!("unexpected lamp outline")
                };
                if a[1] != b[1] {
                    diagonals.push((a, b));
                }
            }
            _ => panic!("unexpected lamp artwork"),
        }
    }
    assert_eq!(labels, [kind]);
    let &[center] = circles.as_slice() else {
        panic!("expected a single lamp circle")
    };
    assert_eq!(diagonals.len(), 2);
    for &(a, b) in &diagonals {
        assert_eq!(a[0] + b[0], 2 * center[0]);
        assert_eq!(a[1] + b[1], 2 * center[1]);
        assert_eq!(a[0].abs_diff(b[0]), a[1].abs_diff(b[1]));
    }
    let rises = |(a, b): ([i32; 2], [i32; 2])| (a[0] < b[0]) == (a[1] < b[1]);
    assert_ne!(rises(diagonals[0]), rises(diagonals[1]));
}

// Counts are derived from the package terminals. A controller has one
// internal RGB set, even when it also exposes a separate clock input.
fn cern_emitter_count(name: &str, drawing: &Drawing) -> usize {
    let has = |role: &str| drawing.pins.iter().any(|p| p.name == role);
    match drawing.pins.len() {
        2 if name.starts_with("LED_DIALIGHT_568-0202") => 1,
        2 if has("AR") || has("AY") || has("AG") => 2,
        3 if has("CC") => 2,
        2 | 3 => 1,
        4 if has("AC") || has("CC") || has("DIN") || has("DI") => 3,
        4 => 2,
        6 | 12 | 20 => drawing.pins.len() / 2,
        _ => panic!("unexpected emitter pinout on {name}"),
    }
}

fn check_cern_polarity(name: &str, drawing: &Drawing) -> usize {
    let emitters = cern_emitter_count(name, drawing);
    let mut right = Vec::new();
    let mut left = Vec::new();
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
        assert_ne!(tip[0], a[0], "{name}");
        if tip[0] < a[0] {
            left.push(tip[1]);
        } else {
            right.push(tip[1]);
        }
    }
    // Four-pad devices with opposed dies have independent leads. In a
    // two-pad device both colours share a pair of leads in reverse order.
    if emitters == 2 && drawing.pins.len() == 2 {
        assert_eq!(right, [2_540_000], "{name}");
        assert_eq!(left, [-2_540_000], "{name}");
    } else if name == "LED_LUMEX_SML-LX2530SRELC" {
        assert_eq!(left, [-5_080_000]);
        assert_eq!(right, [-10_160_000]);
    } else if name == "LED_DIALIGHT_592-3030-3XXF" {
        assert_eq!(left, [2_540_000]);
        assert_eq!(right, [-2_540_000]);
    } else if name == "LED Red-Green-Blue 1CR_2CG_3CB_4AC" {
        // Würth 150080M153000 has protection diodes on green and blue.
        assert_eq!(right.len(), 3);
        left.sort_unstable();
        assert_eq!(left, [-2_530_000, 2_550_000]);
    } else {
        // CI on the APA102C is the clock input. A folded light bar has
        // its cathode return on the left and its diode points right.
        let left_cathodes = drawing
            .pins
            .iter()
            .any(|p| p.angle == 0 && p.name.starts_with('C') && p.name != "CI");
        let expected = if left_cathodes {
            (emitters, 0)
        } else {
            (0, emitters)
        };
        assert_eq!((left.len(), right.len()), expected, "{name}");
    }
    emitters
}

fn check_cern_pad_names(name: &str, drawing: &Drawing) {
    let pads = match name {
        "LED_LUMEX_SML-LX2530SRELC" => ["CR", "AIR", "CIR", "AR"],
        "LED_WORLDSEMI_WS2812B" => ["VDD", "DOUT", "VSS", "DIN"],
        "LED_WURTH_1312020030000" => ["DOUT", "VDD", "DIN", "VSS"],
        "LED_WURTH_1313210530000" => ["DOUT", "VSS", "VDD", "DIN"],
        "LED_EVERLIGHT_19-C47_RSGHBHC-5V01_2T" => ["DOUT", "VDD", "DIN", "GND"],
        "LED_HARVATEK_B3DQ3" => ["VSS", "VDD", "DI", "DO"],
        "LED Red-Blue-Green 1AR_2CC_3AB_4AG" => ["AR", "CC", "AB", "AG"],
        "LED Red-Green-Blue 1AC_2CR_3CG_4CB" => ["AC", "CR", "CG", "CB"],
        "LED Red-Green-Blue 1CR_2AC_3CG_4CB" => ["CR", "AC", "CG", "CB"],
        "LED_OPTEK_OVSRRGBCC3" | "LED Red-Green-Blue 1CR_2CG_3CB_4AC" => ["CR", "CG", "CB", "AC"],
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
