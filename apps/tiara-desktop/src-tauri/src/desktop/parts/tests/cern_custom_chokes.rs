use super::Fixture;
use super::cern::{check, find, library};
use super::cern_windings::{marks, winding};
use super::wiring::probe_groups;
use tiara_parts::drawing::Geometry;

#[test]
fn three_phases_have_six_endpoints_for_twelve_sites() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let saved = f.0.join("chokes.tsm");
    let pairs: &[&[&str]] = &[
        &["1", "2"],
        &["3", "4"],
        &["5", "6"],
        &["7", "8"],
        &["10", "9"],
        &["11", "12"],
    ];
    for name in ["IND_CERN_HCRANDH001-0", "IND_TECHPOWER_C20800136"] {
        let item = find(&items, name)?;
        let (a, standard) = probe_groups(item, 1, 1, &[], &saved, pairs)?;
        let (b, iec) = probe_groups(item, 1, 2, &[], &saved, pairs)?;
        assert_eq!(a, b);
        assert_eq!(standard.pins, iec.pins);
        assert!(iec.has_stacks());
        assert_eq!(iec.pins.len(), 12);
        // The large, central plated hole has no confirmed electrical assignment.
        assert!(iec.terminal("P1").is_none());
        for ((pads, label), y) in pairs
            .iter()
            .zip(["1,2", "3,4", "5,6", "7,8", "9,10", "11,12"])
            .zip([-2, -6, -10, -14, -18, -22])
        {
            for id in *pads {
                check(&iec, id, label, "passive")?;
                let p = iec.terminal(id).ok_or("missing paired terminal")?;
                assert_eq!(p.position_nm, [-5_080_000, y * 1_270_000]);
                assert_eq!(p.shape, "line");
                assert_eq!(p.angle, 0);
            }
        }
        marks(&standard, &[[4445, -2540], [4445, -12700], [4445, -22860]]);
        marks(&iec, &[[3556, -1651], [3556, -11811], [3556, -21971]]);
        assert_eq!(
            iec.artwork
                .graphics
                .iter()
                .filter(|g| matches!(g.geometry, Geometry::Arc { .. }))
                .count(),
            12
        );
    }
    Ok(())
}

#[test]
fn nkl_keeps_both_windings_and_eth_reserves_the_fixation_tabs() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let saved = f.0.join("toroid.tsm");
    let (a, b) = winding(
        &items,
        &saved,
        "IND_NKL_R1003VKS",
        &[
            ("1", "1", -2, -2),
            ("2", "2", -2, -6),
            ("3", "3", 6, -2),
            ("4", "4", 6, -6),
        ],
    )?;
    marks(&a, &[[1905, -1905], [3175, -1905]]);
    marks(&b, &[[1524, -1651], [3556, -1651]]);
    let item = find(&items, "IND_CERN_ETH_Toroidal")?;
    let (a, standard) = probe_groups(item, 1, 1, &[], &saved, &[])?;
    let (b, iec) = probe_groups(item, 1, 2, &[], &saved, &[])?;
    assert_eq!(a, b);
    assert_eq!(standard.pins, iec.pins);
    assert_eq!(iec.pins.len(), 4);
    marks(&standard, &[[1143, -3302]]);
    marks(&iec, &[[2921, -1651]]);
    for (number, lead, label, y) in [("1", "MECH1", "Mech1", -2), ("2", "MECH2", "Mech2", -6)] {
        check(&iec, number, number, "passive")?;
        check(&iec, lead, label, "no_connect")?;
        let p = iec.terminal(lead).ok_or("missing mounting site")?;
        assert_eq!(p.position_nm, [12_700_000, y * 1_270_000]);
        assert_eq!(p.shape, "line");
    }
    // Only the two winding leads are drawn. No core bars or bridge between feet.
    for body in [&standard, &iec] {
        assert_eq!(
            body.artwork
                .graphics
                .iter()
                .filter(|g| matches!(g.geometry, Geometry::Polyline { .. }))
                .count(),
            2
        );
    }
    Ok(())
}
