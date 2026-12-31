use super::Fixture;
use super::cern::library;
use super::cern_windings::{marks, winding};
use tiara_parts::drawing::Geometry;

#[test]
fn current_transformers_preserve_the_numbered_conductor_and_coil_count() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let saved = f.0.join("current.tsm");
    for name in [
        "XFMR_CERN_HCR6BFW",
        "XFMR_CERN_HCRAASF002",
        "XFMR_CERN_HCRAJJU001",
        "XFMR_CERN_HCRAMPO001",
        "XFMR_CERN_HCRAOFE",
    ] {
        let dual = name == "XFMR_CERN_HCRAOFE";
        let last = if dual { -12 } else { -6 };
        let (_, iec) = winding(
            &items,
            &saved,
            name,
            &[("1", "1", 10, -2), ("2", "2", 10, last)],
        )?;
        let g = &iec.artwork.graphics;
        assert_eq!(
            g.iter()
                .filter(|v| matches!(v.geometry, Geometry::Arc { .. }))
                .count(),
            if dual { 4 } else { 2 }
        );
        assert!(
            !g.iter()
                .any(|v| matches!(v.geometry, Geometry::Circle { .. }))
        );
        let y = last * 1_270_000;
        assert!(g.iter().any(|v|matches!(&v.geometry,Geometry::Polyline{points}
            if points.as_slice()==[[7_620_000,-2_540_000],[5_080_000,-2_540_000],[5_080_000,y],[7_620_000,y]])));
    }
    Ok(())
}

#[test]
fn cable_secondary_connects_at_board_sites_or_free_leads() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let saved = f.0.join("cable.tsm");
    for (name, high, low, arcs) in [
        (
            "XFMR_EDA-03141-V2-0_misc1",
            ("3", "S-DOT", 12, -2),
            ("4", "4", 12, -6),
            8,
        ),
        (
            "XFMR_EDA-03141-V2-0_misc1_a",
            ("S1", "S1", 17, -2),
            ("S2", "S2", 17, -6),
            14,
        ),
    ] {
        let (_, iec) = winding(
            &items,
            &saved,
            name,
            &[("1", "P-DOT", -4, -2), ("2", "2", -4, -6), high, low],
        )?;
        marks(&iec, &[[3683, -1651], [6477, -1651]]);
        assert_eq!(
            iec.artwork
                .graphics
                .iter()
                .filter(|v| matches!(v.geometry, Geometry::Arc { .. }))
                .count(),
            arcs
        );
    }
    Ok(())
}
