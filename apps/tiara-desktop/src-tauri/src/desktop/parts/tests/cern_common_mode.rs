use super::cern::{check, find, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture};
use tiara_parts::drawing::{Drawing, Geometry};

#[test]
fn common_mode_chokes_keep_winding_ends_and_relative_phase() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("choke.tsm");
    let items = library("Inductors & Transformers")?;
    // Each pair runs from the marked end to the return. The first layout has no dots.
    for (layout, [a, b, c, d]) in [
        ("1-4 2-3", ["1", "4", "2", "3"]),
        ("1Dot-10 5Dot-6", ["1", "10", "5", "6"]),
        ("1Dot-12 6Dot-7", ["1", "12", "6", "7"]),
        ("1Dot-2 3Dot-4", ["1", "2", "3", "4"]),
        ("1Dot-3 2Dot-4", ["1", "3", "2", "4"]),
        ("1Dot-2 4Dot-3", ["1", "2", "4", "3"]),
        ("1Dot-4 2Dot-3", ["1", "4", "2", "3"]),
        ("1Dot-4 3Dot-2", ["1", "4", "3", "2"]),
        ("Type1", ["1", "2", "3", "4"]),
        ("Type2", ["1", "2", "4", "3"]),
    ] {
        let name = format!("Inductor Common Mode {layout}");
        let item = find(&items, &name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name);
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        assert_eq!(symbol.field("Value"), "${VALUE}");
        assert!(symbol.bonds.is_empty() && symbol.package_bonds.is_empty());
        let (first, standard) = probe_unit(item, 1, 1, &[], &saved)?;
        let (second, iec) = probe_unit(item, 1, 2, &[], &saved)?;
        assert_eq!(first, second, "{name}");
        assert_eq!(standard.pins, iec.pins);
        assert_eq!(iec.pins.len(), 4);
        let vertical = layout.starts_with("Type");
        let (numbers, left, top, right, bottom, length) = if vertical {
            (
                [a, b, c, d],
                -5_080_000,
                -2_540_000,
                12_700_000,
                -7_620_000,
                5_080_000,
            )
        } else {
            ([a, c, b, d], 0, 3_810_000, 7_620_000, 0, 1_905_000)
        };
        for (number, (x, y, angle)) in numbers.into_iter().zip([
            (left, top, 0),
            (left, bottom, 0),
            (right, top, 180),
            (right, bottom, 180),
        ]) {
            check(&iec, number, number, "passive")?;
            let pin = iec.terminal(number).ok_or("lost winding pin")?;
            assert_eq!(pin.position_nm, [x, y]);
            assert_eq!(pin.length_nm, length);
            assert_eq!(pin.angle, angle);
            assert_eq!(pin.shape, "line");
            assert!(!pin.hidden);
        }
        for (is_iec, body) in [(false, &standard), (true, &iec)] {
            let mut dots: Vec<_> = body
                .artwork
                .graphics
                .iter()
                .filter_map(|g| match g.geometry {
                    Geometry::Circle { center, .. } => Some(center),
                    _ => None,
                })
                .collect();
            dots.sort_unstable();
            let expected = match (layout, is_iec) {
                ("1-4 2-3", _) => vec![],
                ("Type1" | "Type2", false) => {
                    vec![[3_175_000, -2_540_000], [4_445_000, -2_540_000]]
                }
                ("Type1" | "Type2", true) => vec![[2_540_000, -1_524_000], [5_080_000, -1_524_000]],
                _ => vec![[1_270_000, -952_500], [1_270_000, 2_857_500]],
            };
            assert_eq!(dots, expected, "{name}");
        }
        check_windings(&iec, vertical, &name)?;
    }
    Ok(())
}

fn check_windings(iec: &Drawing, vertical: bool, name: &str) -> Result<(), String> {
    // DIN EN 60617-4, 04-03-01 and 04-03-03. Both coils face one shared core.
    let mut arcs = Vec::new();
    let mut lines = Vec::new();
    for g in &iec.artwork.graphics {
        match &g.geometry {
            Geometry::Arc { start, mid, end } => arcs.push([*start, *mid, *end]),
            Geometry::Polyline { points } => lines.push(points.as_slice()),
            Geometry::Circle { .. } => (),
            _ => return Err(name.to_owned()),
        }
    }
    assert_eq!(arcs.len(), 8);
    assert_eq!(lines.len(), 5);
    let core = if vertical {
        [[3_810_000, -2_413_000], [3_810_000, -7_747_000]]
    } else {
        [[1_778_000, 1_905_000], [5_842_000, 1_905_000]]
    };
    assert!(lines.contains(&core.as_slice()));
    for side in [-1, 1] {
        for j in 0..4 {
            let arc = if vertical {
                let x = 3_810_000 + side * 1_270_000;
                let y = -2_540_000 - j * 1_270_000;
                [
                    [x, y],
                    [x - side * 635_000, y - 635_000],
                    [x, y - 1_270_000],
                ]
            } else {
                let x = 1_905_000 + j * 952_500;
                let y = 1_905_000 + side * 1_270_000;
                [[x, y], [x + 476_250, y - side * 476_250], [x + 952_500, y]]
            };
            assert!(arcs.contains(&arc), "{name}");
        }
        if vertical {
            let x = 3_810_000 + side * 1_270_000;
            for y in [-2_540_000, -7_620_000] {
                assert!(lines.contains(&[[x + side * 2_540_000, y], [x, y]].as_slice()));
            }
        } else {
            let y = 1_905_000 + side * 1_905_000;
            for x in [1_905_000, 5_715_000] {
                assert!(lines.contains(&[[x, y], [x, y - side * 635_000]].as_slice()));
            }
        }
    }
    Ok(())
}
