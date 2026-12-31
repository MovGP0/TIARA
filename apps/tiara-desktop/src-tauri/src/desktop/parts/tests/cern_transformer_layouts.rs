use super::Fixture;
use super::cern::library;
use super::cern_windings::{marks, winding};
use tiara_parts::drawing::{Drawing, Geometry};

fn turns(iec: &Drawing, side: i32, mid: i32) {
    // Coordinates in 50 mil steps along each winding, with a 25 mil radius.
    let x = 6_350_000 - side * 1_905_000;
    for offset in -2..2 {
        let y = (mid - offset) * 1_270_000;
        assert!(iec.artwork.graphics.iter().any(|g|matches!(g.geometry,
            Geometry::Arc{start,mid,end} if start==[x,y] && mid==[x+side*635_000,y-635_000] && end==[x,y-1_270_000])));
    }
}

fn verify_iec(body: &Drawing, left: &[i32], right: &[i32], dots: &[[i32; 2]]) {
    let g = &body.artwork.graphics;
    assert_eq!(
        g.iter()
            .filter(|v| matches!(v.geometry, Geometry::Arc { .. }))
            .count(),
        4 * (left.len() + right.len())
    );
    assert_eq!(
        g.iter()
            .filter(|v| matches!(v.geometry, Geometry::Circle { .. }))
            .count(),
        dots.len()
    );
    marks(body, dots);
    for mid in left {
        turns(body, 1, *mid);
    }
    for mid in right {
        turns(body, -1, *mid);
    }
}

#[test]
fn single_secondaries_keep_external_and_unused_sites_separate() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("single.tsm");
    let dots = [[3556, -8509], [9144, -8509]];
    let (_, tab) = winding(
        &items,
        &file,
        "Transformer 1xPrim 1xSec NO PIN",
        &[
            ("P1", "P1", -4, -2),
            ("P2", "P2", -4, -6),
            ("S1", "S1", 14, -2),
            ("S2", "S2", 14, -6),
        ],
    )?;
    verify_iec(&tab, &[-4], &[-4], &dots);
    let mut sites = vec![
        ("1", "1", -4, -2),
        ("2", "2", -4, -6),
        ("3", "3", 14, -2),
        ("4", "4", 14, -6),
    ];
    let (_, plain) = winding(&items, &file, "Transformer 1xPrim 1xSec Type1", &sites)?;
    verify_iec(&plain, &[-4], &[-4], &dots);
    sites.push(("MECH", "NC", 14, -10));
    let (_, mounted) = winding(&items, &file, "Transformer 1xPrim 1xSec VCM36", &sites)?;
    verify_iec(&mounted, &[-4], &[-4], &dots);
    let (_, myrra) = winding(
        &items,
        &file,
        "Transformer 1xPrim 1xSec Type2",
        &[
            ("5", "5", -4, -4),
            ("1", "1", -4, -8),
            ("6", "NC", 14, -2),
            ("7", "7", 14, -4),
            ("9", "9", 14, -8),
            ("10", "NC", 14, -10),
        ],
    )?;
    verify_iec(&myrra, &[-6], &[-6], &[]);
    let (_, vc) = winding(
        &items,
        &file,
        "Transformer 1xPrim 1xSec Type3",
        &[
            ("1", "1", -4, -4),
            ("2", "2", -4, -8),
            ("6", "NC", 14, -2),
            ("5", "5", 14, -4),
            ("4", "4", 14, -8),
            ("3", "NC", 14, -10),
        ],
    )?;
    verify_iec(&vc, &[-6], &[-6], &[[3556, -11049], [9144, -11049]]);
    Ok(())
}

#[test]
fn dual_outputs_preserve_the_series_ptc_and_independent_windings() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("dual.tsm");
    let dots = [[3556, -18669], [9144, -8509], [9144, -18669]];
    for (model, [a, b, c, d]) in [
        (1, ["3", "4", "5", "6"]),
        (2, ["6", "5", "4", "3"]),
        (3, ["3", "4", "5", "6"]),
        (4, ["6", "5", "4", "3"]),
    ] {
        let name = format!("Transformer 1xPrim 2xSec Type{model}");
        let (_, body) = winding(
            &items,
            &file,
            &name,
            &[
                ("1", "1", -4, -2),
                ("2", "2", -4, -14),
                (a, a, 14, -2),
                (b, b, 14, -6),
                (c, c, 14, -10),
                (d, d, 14, -14),
            ],
        )?;
        verify_iec(
            &body,
            &[-8],
            &[-4, -12],
            if model == 1 { &[] } else { &dots },
        );
        let g = &body.artwork.graphics;
        assert_eq!(
            g.iter()
                .any(|v| matches!(&v.geometry,Geometry::Text{label} if label.value=="PTC")),
            model == 2
        );
        assert_eq!(
            g.iter().any(|v| matches!(
                v.geometry,
                Geometry::Rectangle {
                    start: [762_000, -1_905_000],
                    end: [3_556_000, -3_175_000]
                }
            )),
            model == 2
        );
    }
    Ok(())
}

#[test]
fn split_primaries_distinguish_avb_spare_and_lp_phase() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("split.tsm");
    let bottom = [[3556, -8509], [3556, -18669], [9144, -8509], [9144, -18669]];
    for layout in [1, 3] {
        let name = format!("Transformer 2xPrim 2xSec Type{layout}");
        let (_, body) = winding(
            &items,
            &file,
            &name,
            &[
                ("1", "P1_1", -4, -2),
                ("2", "P1_2", -4, -6),
                ("3", "P2_3", -4, -10),
                ("4", "P2_4", -4, -14),
                ("8", "S1_8", 14, -2),
                ("7", "S1_7", 14, -6),
                ("6", "S2_6", 14, -10),
                ("5", "S2_5", 14, -14),
            ],
        )?;
        let lp = [[3556, -1651], [3556, -11811], [9144, -8509], [9144, -18669]];
        verify_iec(
            &body,
            &[-4, -12],
            &[-4, -12],
            if layout == 1 { &bottom } else { &lp },
        );
    }
    let (_, avb) = winding(
        &items,
        &file,
        "Transformer 2xPrim 2xSec Type2",
        &[
            ("6", "P1_6", -4, -2),
            ("7", "P1_7", -4, -6),
            ("9", "P2_9", -4, -10),
            ("10", "P2_10", -4, -14),
            ("5", "S1_5", 14, -2),
            ("4", "S1_4", 14, -6),
            ("3", "NC", 14, -8),
            ("2", "S2_2", 14, -10),
            ("1", "S2_1", 14, -14),
        ],
    )?;
    verify_iec(&avb, &[-4, -12], &[-4, -12], &bottom);
    Ok(())
}
