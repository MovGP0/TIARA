use super::{Asset, Fixture, files, placement};
use std::path::Path;
use tiara_circuit::{library_symbol, netlist, schematic_document::Point};
use tiara_parts::drawing::{Drawing, Fill, Geometry};

#[test]
fn diode_library_styles_keep_every_unit_and_physical_connection() -> Result<(), String> {
    verify_diode_styles("Diode", |_| true, (763, 820), check_polarity)
}

#[test]
fn dual_diodes_keep_their_common_pad_and_current_direction() -> Result<(), String> {
    verify_diode_styles(
        "Device",
        |name| {
            name.starts_with("D_Dual_")
                || name.starts_with("D_Schottky_Dual_")
                || name.starts_with("D_Zener_Dual_")
        },
        (90, 120),
        check_dual_diode,
    )
}

fn verify_diode_styles(
    library: &str,
    include: fn(&str) -> bool,
    counts: (usize, usize),
    check: fn(&str, u16, &Drawing),
) -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("diode-units.tsm");
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad")
        .join(format!("{library}.kicad_sym"));
    let mut items = files::load(&path, None)?;
    items.retain(|item| include(&item.name));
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
                    check(name, unit, body);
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
    assert_eq!((items.len(), unit_count), counts);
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

fn check_dual_diode(name: &str, unit: u16, body: &Drawing) {
    let stem = name
        .trim_end_matches("_Parallel")
        .trim_end_matches("_Split");
    let (_, order) = stem.rsplit_once('_').unwrap_or_else(|| panic!("{name}"));
    let split = name.ends_with("_Split");
    let common = if name.contains("_Series_") {
        "common"
    } else if name.contains("_CommonAnode_") {
        "A"
    } else {
        "K"
    };
    assert_eq!(body.pins.len(), if split { 2 } else { 3 });
    for pin in &body.pins {
        let expected = match pin.number.as_str() {
            "1" => order.get(0..1),
            "2" => order.get(1..2),
            "3" => order.get(2..3),
            _ => panic!("{name} unexpected pad"),
        };
        let label = if expected == Some("C") {
            Some("common")
        } else {
            expected
        };
        assert_eq!(Some(pin.name.as_str()), label, "{name} pad {}", pin.number);
        if split {
            assert_eq!(pin.unit, if pin.name == common { 0 } else { unit });
        }
    }

    // A series pair reverses direction on its second split unit. The lower
    // branch of the folded (Parallel) drawing runs back to the midpoint.
    let x = 1_270_000;
    let mut tips: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Polyline { points } if points.len() == 4 && points[0] == points[3] => {
                Some(points[2])
            }
            _ => None,
        })
        .collect();
    tips.sort_unstable();
    check_diode_strokes(name, body, &tips);
    if split {
        let cathode = if common == "common" && unit == 2 {
            -x
        } else {
            x
        };
        assert_eq!(tips, [[cathode, 0]], "{name} unit {unit}");
    } else if name.ends_with("_Parallel") {
        let lower = if common == "A" { 2 * x } else { 0 };
        let upper = if common == "K" { 0 } else { 2 * x };
        assert_eq!(tips, [[lower, -2 * x], [upper, 2 * x]], "{name}");
    } else {
        let left = if common == "A" { -3 * x } else { -x };
        let right = if common == "K" { x } else { 3 * x };
        assert_eq!(tips, [[left, 0], [right, 0]], "{name}");
    }
}

// IEC 05-02-01 is a single open hook with five axis-aligned segments.
// The middle segment must pass through the cathode tip.
fn check_diode_strokes(name: &str, body: &Drawing, tips: &[[i32; 2]]) {
    let schottky = name.starts_with("D_Schottky");
    let mut bars = Vec::new();
    for graphic in &body.artwork.graphics {
        match &graphic.geometry {
            Geometry::Circle { .. } => {} // Junction dot
            Geometry::Polyline { points } if schottky && points.len() == 6 => {
                let p = points;
                assert_eq!(p[0][0], p[1][0]);
                assert_eq!(p[1][1], p[2][1]);
                assert_eq!(p[2][0], p[3][0]);
                assert_eq!(p[3][1], p[4][1]);
                assert_eq!(p[4][0], p[5][0]);
                assert!(p[0][0] < p[2][0] && p[4][0] > p[2][0]);
                assert!(p[1][1] < p[0][1] && p[0][1] < p[5][1] && p[5][1] < p[4][1]);
                bars.push([p[2][0], i32::midpoint(p[2][1], p[3][1])]);
            }
            Geometry::Polyline { points } => assert!((2..=4).contains(&points.len()), "{name}"),
            _ => panic!("{name} unexpected diode geometry"),
        }
    }
    if schottky {
        bars.sort_unstable();
        assert_eq!(bars, tips, "{name}");
    }
}

const DEVICE_DIODES: &str = "D D_Filled D_Schottky D_Schottky_Filled D_Schottky_Small \
    D_Schottky_Small_Filled D_Small D_Small_Filled D_Zener D_Zener_Filled D_Zener_Small \
    D_Zener_Small_Filled D_Bridge_+-AA D_Bridge_+A-A D_Bridge_+AA- D_Bridge_-A+A D_Bridge_-AA+";

#[test]
fn device_single_diodes_and_bridges_keep_pads_and_polarity() -> Result<(), String> {
    verify_diode_styles(
        "Device",
        |name| DEVICE_DIODES.split_whitespace().any(|n| n == name),
        (17, 17),
        check_device_diode,
    )
}

// Single diodes point at cathode pad 1. Each bridge draws one diode toward plus.
fn check_device_diode(name: &str, unit: u16, body: &Drawing) {
    assert_eq!(unit, 1, "{name}");
    let x = 1_270_000;
    let lines: Vec<&[[i32; 2]]> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Polyline { points } => Some(points.as_slice()),
            _ => None,
        })
        .collect();
    let bridge = name.starts_with("D_Bridge_");
    let span = if name.contains("_Small") { 762_000 } else { x };
    let apex = if bridge { span } else { -span };
    // Equilateral height projected across twice the half span, rounded to 10 nm.
    let half_height = if name.contains("_Small") {
        879_880
    } else {
        1_466_470
    };
    let wire = if bridge { 2 * x } else { span };
    assert!(
        lines
            .iter()
            .any(|p| *p == [[-wire, 0], [wire, 0]] || *p == [[wire, 0], [-wire, 0]]),
        "{name}"
    );
    let tips = [[apex, 0]];
    let base = [-apex, half_height];
    assert_eq!(
        body.artwork.graphics.len(),
        if bridge { 4 } else { 3 },
        "{name}"
    );
    assert!(body.artwork.graphics.iter().all(|g| g.fill == Fill::None));
    assert!(
        lines
            .iter()
            .any(|p| *p == [base, [-apex, -half_height], tips[0], base]),
        "{name}"
    );
    let bar = [[apex, -half_height], [apex, half_height]];
    assert!(
        lines
            .iter()
            .any(|p| p.windows(2).any(|s| s == bar || s == [bar[1], bar[0]])),
        "{name}"
    );
    if name.contains("Zener") {
        assert!(
            lines.iter().any(|p| matches!(*p, [lo, hi, tail]
            if *lo==bar[0] && *hi==bar[1] && tail[0]>apex && tail[1]==half_height)),
            "{name}"
        );
    }
    let Some(order) = name.strip_prefix("D_Bridge_") else {
        check_diode_strokes(name, body, &tips);
        assert_eq!(body.pins.len(), 2, "{name}");
        for (number, role) in [("1", "K"), ("2", "A")] {
            assert_eq!(
                body.terminal(number).map(|p| p.name.as_str()),
                Some(role),
                "{name}"
            );
        }
        // A plain bar is straight, a Zener bar bends once and a Schottky bar hooks twice.
        let bars: Vec<_> = lines
            .iter()
            .filter(|p| p.first() != p.last() && p.iter().filter(|q| q[0] == apex).count() >= 2)
            .map(|p| p.len())
            .collect();
        let length =
            2 + usize::from(name.contains("Zener")) + 4 * usize::from(name.contains("Schottky"));
        assert_eq!(bars, [length], "{name}");
        return;
    };
    check_bridge(name, order, body, &lines);
}

fn check_bridge(name: &str, order: &str, body: &Drawing, lines: &[&[[i32; 2]]]) {
    let x = 1_270_000;
    assert_eq!((body.pins.len(), order.len()), (4, 4), "{name}");
    // AC pads carry no label.
    for (number, mark) in ["1", "2", "3", "4"].into_iter().zip(order.chars()) {
        let pad = body
            .terminal(number)
            .unwrap_or_else(|| panic!("{name} pad {number}"));
        let [px, py] = pad.position_nm;
        let (label, position) = match mark {
            '+' => ("+", [6 * x, 0]),
            '-' => ("-", [-6 * x, 0]),
            'A' => ("", [0, 6 * x]),
            _ => panic!("{name}"),
        };
        assert_eq!([px, py.abs()], position, "{name}");
        assert_eq!(pad.name, label, "{name}");
        assert_eq!(pad.length_nm, 2 * x);
    }
    // The diamond joins the inner pin ends and uses only simple polylines.
    let e = 4 * x;
    let corners = [[-e, 0], [0, e], [e, 0], [0, -e], [-e, 0]];
    let segments: Vec<_> = lines.iter().flat_map(|p| p.windows(2)).collect();
    for edge in corners.windows(2) {
        let reverse = [edge[1], edge[0]];
        assert!(
            segments.iter().any(|s| *s == edge || *s == reverse),
            "{name} diamond"
        );
    }
    for g in &body.artwork.graphics {
        assert!(
            matches!(&g.geometry, Geometry::Polyline { points } if points.len() <= 5),
            "{name}"
        );
    }
}
