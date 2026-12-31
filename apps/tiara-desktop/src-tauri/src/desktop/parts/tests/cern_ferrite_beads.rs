use super::cern::{check, find, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture};
use tiara_parts::drawing::Geometry;

#[test]
fn ferrite_beads_keep_the_conductor_and_two_distinct_contacts() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("ferrite.tsm");
    let items = library("Inductors & Transformers")?;
    for name in ["Ferrite Bead", "Ferrite Bead Type2", "Ferrite Bead [alt]"] {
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
        let length = if name.ends_with("[alt]") {
            1_524_000
        } else {
            1_270_000
        };
        for (number, x, angle) in [("1", 0, 0), ("2", 7_620_000, 180)] {
            check(&iec, number, number, "passive")?;
            let pin = iec.terminal(number).ok_or("lost bead pin")?;
            assert_eq!(pin.position_nm, [x, 0]);
            assert_eq!(pin.length_nm, length);
            assert_eq!(pin.angle, angle);
            assert_eq!(pin.shape, "line");
            assert!(!pin.hidden);
        }
        // DIN EN 60617-4, 04-03-10. The conductor runs through an open sleeve.
        let mut lines = Vec::new();
        for g in &iec.artwork.graphics {
            let Geometry::Polyline { points } = &g.geometry else {
                return Err(name.into());
            };
            assert_eq!(g.stroke.width_nm, 127_000);
            lines.push(points.as_slice());
        }
        assert_eq!(lines.len(), 2);
        assert!(lines.contains(&[[length, 0], [7_620_000 - length, 0]].as_slice()));
        assert!(
            lines.contains(
                &[
                    [2_540_000, -635_000],
                    [2_540_000, 635_000],
                    [5_080_000, 635_000],
                    [5_080_000, -635_000]
                ]
                .as_slice()
            )
        );
    }
    Ok(())
}
