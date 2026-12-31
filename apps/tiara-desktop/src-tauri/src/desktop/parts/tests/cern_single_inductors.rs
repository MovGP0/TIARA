use super::cern::{check, find, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture};
use tiara_parts::drawing::Geometry;

#[test]
fn single_windings_keep_the_marked_end_and_core() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("single.tsm");
    let items = library("Inductors & Transformers")?;
    for name in [
        "Inductor 1Dot",
        "Inductor Noise Suppression",
        "Inductor With Magnetic core 1Dot",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        assert_eq!(symbol.field("Value"), "${VALUE}");
        assert!(symbol.bonds.is_empty() && symbol.package_bonds.is_empty());
        let (a, standard) = probe_unit(item, 1, 1, &[], &saved)?;
        let (b, iec) = probe_unit(item, 1, 2, &[], &saved)?;
        assert_eq!(a, b, "{name}");
        assert_eq!(standard.pins, iec.pins);
        assert!(standard.artwork.graphics.len() > 2);
        assert_eq!(iec.pins.len(), 2);
        let length = 1_905_000;
        for (number, x, angle) in [("1", 0, 0), ("2", 7_620_000, 180)] {
            check(&iec, number, number, "passive")?;
            let pin = iec.terminal(number).ok_or("lost bead pin")?;
            assert_eq!(pin.position_nm, [x, 0]);
            assert_eq!(pin.length_nm, length);
            assert_eq!(pin.angle, angle);
            assert_eq!(pin.shape, "line");
            assert!(!pin.hidden);
        }
        let marked = name.ends_with("1Dot");
        for body in [&standard, &iec] {
            let dots: Vec<_> = body
                .artwork
                .graphics
                .iter()
                .filter_map(|g| match g.geometry {
                    Geometry::Circle { center, .. } => Some(center),
                    _ => None,
                })
                .collect();
            assert_eq!(dots.len(), usize::from(marked));
            if marked {
                assert_eq!(dots, [[1_270_000, 1_270_000]]);
            }
        }
        let mut arcs = Vec::new();
        let mut cores = 0;
        for g in &iec.artwork.graphics {
            match &g.geometry {
                Geometry::Arc { start, mid, end } => arcs.push([*start, *mid, *end]),
                Geometry::Polyline { points } => {
                    assert_eq!(
                        points.as_slice(),
                        [[1_778_000, 1_143_000], [5_842_000, 1_143_000]]
                    );
                    cores += 1;
                }
                Geometry::Circle { .. } => (),
                _ => return Err(name.into()),
            }
        }
        assert_eq!(cores, usize::from(name != "Inductor 1Dot"));
        assert_eq!(arcs.len(), 4);
        for j in 0..4 {
            let x = length + j * 952_500;
            assert!(arcs.contains(&[[x, 0], [x + 476_250, 476_250], [x + 952_500, 0]]));
        }
    }
    Ok(())
}
