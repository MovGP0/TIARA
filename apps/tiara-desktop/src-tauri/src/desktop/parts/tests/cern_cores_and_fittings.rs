use super::cern::{check, find, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture};
use tiara_parts::drawing::{Drawing, Geometry};

fn check_unwound_core(view: &Drawing) {
    // DIN EN 60617 04-04-01. A single core line, no winding or wire.
    let mut strokes = 0;
    for g in &view.artwork.graphics {
        match &g.geometry {
            Geometry::Text { .. } => (),
            Geometry::Polyline { points } => {
                strokes += 1;
                assert_eq!(points.len(), 2);
                assert_eq!(points[0][0], points[1][0]);
                assert_eq!(points[0][1].abs_diff(points[1][1]), 2_540_000);
                assert_eq!(g.stroke.width_nm, 381_000);
            }
            _ => panic!("unexpected geometry on a bare magnetic core"),
        }
    }
    assert_eq!(strokes, 1);
}

#[test]
fn only_the_rm6_grounding_clip_has_a_terminal() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("core.tsm");
    let items = library("Inductors & Transformers")?;
    for name in [
        "Core",
        "Core_ETD54",
        "Core_RM6",
        "Core_RM7",
        "Core_Adjusting_Screw_RM6",
        "Core_Clamp",
        "Core_Clamp_RM6",
        "Core_Yoke_ETD54",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert!(symbol.exclude_from_sim && symbol.on_board && symbol.include_in_bom);
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        assert!(symbol.bonds.is_empty() && symbol.package_bonds.is_empty());
        let (a, standard) = probe_unit(item, 1, 1, &[], &saved)?;
        let (b, iec) = probe_unit(item, 1, 2, &[], &saved)?;
        assert_eq!(a, b, "{name}");
        assert_eq!(standard.pins, iec.pins);
        assert!(!standard.artwork.graphics.is_empty() && !iec.artwork.graphics.is_empty());
        if name == "Core_Clamp_RM6" {
            assert_eq!(iec.pins.len(), 1);
            check(&iec, "MECH1", "GROUND", "passive")?;
            let pin = &iec.pins[0];
            assert_eq!(pin.position_nm, [-7_620_000, -12_700_000]);
            assert_eq!(pin.angle, 0);
            assert_eq!(pin.shape, "line");
            assert!(!pin.hidden);
        } else {
            assert!(iec.pins.is_empty() && a.is_empty());
        }
        if symbol.field("Reference") == "CORE" {
            check_unwound_core(&iec);
        }
    }
    Ok(())
}
