use super::Fixture;
use super::cern::library;
use super::cern_windings::{marks, winding_unit};
use tiara_parts::drawing::{Drawing, Geometry};

// Dots are the start of each individual section, including the second
// section of a tapped winding. A split header has only 2.54 mm per winding.
fn sections(body: &Drawing, starts: &[[i32; 2]], split: bool) {
    marks(body, starts);
    let graphics = &body.artwork.graphics;
    assert_eq!(
        graphics
            .iter()
            .filter(|v| matches!(v.geometry, Geometry::Circle { .. }))
            .count(),
        starts.len()
    );
    assert_eq!(
        graphics
            .iter()
            .filter(|v| matches!(v.geometry, Geometry::Arc { .. }))
            .count(),
        starts.len() * if split { 2 } else { 4 }
    );
}

#[test]
fn rm_clips_and_unlabelled_contacts_stay_independent() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let saved = f.0.join("rm.tsm");
    let (_, iec) = winding_unit(
        &items,
        &saved,
        "IND_CERN_117uH_RM10",
        1,
        &[
            ("9", "9", -4, -14),
            ("4", "4", -4, -18),
            ("3", "NC", -4, -28),
            ("10", "NC", -4, -30),
            ("13", "13", -4, -34),
            ("6", "6", 12, -2),
            ("1", "1", 12, -6),
            ("5", "5", 12, -10),
            ("2", "2", 12, -14),
            ("8", "8", 12, -18),
            ("11", "11", 12, -22),
            ("7", "7", 12, -26),
            ("12", "12", 12, -30),
            ("14", "14", 12, -34),
        ],
    )?;
    sections(
        &iec,
        &[
            [2413, -18542],
            [7747, -3302],
            [7747, -13462],
            [7747, -23622],
            [7747, -33782],
        ],
        false,
    );
    for name in ["IND_CERN_HCRANQT", "XFMR_CERN_HCRANQS"] {
        let (_, iec) = winding_unit(
            &items,
            &saved,
            name,
            1,
            &[
                ("1", "NC", -4, -2),
                ("2", "NC", -4, -4),
                ("3", "3", -4, -6),
                ("4", "4", -4, -10),
                ("5", "NC", -4, -12),
                ("6", "NC", -4, -14),
                ("13", "13", -4, -16),
                ("12", "12", 12, -2),
                ("11", "11", 12, -4),
                ("10", "10", 12, -6),
                ("9", "9", 12, -10),
                ("8", "8", 12, -12),
                ("7", "7", 12, -14),
                ("14", "14", 12, -16),
            ],
        )?;
        sections(&iec, &[[2413, -8382], [7747, -3302], [7747, -13462]], false);
    }
    let (_, iec) = winding_unit(
        &items,
        &saved,
        "XFMR_CERN_170uH_RM6",
        1,
        &[
            ("1", "1", -4, -2),
            ("2", "2", -4, -6),
            ("3", "3", -4, -10),
            ("4", "4", -4, -14),
            ("9", "9", -4, -16),
            ("8", "8", 12, -2),
            ("6", "6", 12, -6),
            ("7", "7", 12, -10),
            ("5", "5", 12, -14),
            ("10", "10", 12, -16),
        ],
    )?;
    sections(
        &iec,
        &[[2413, -3302], [2413, -17018], [7747, -6858], [7747, -17018]],
        false,
    );
    Ok(())
}

#[test]
fn taps_preserve_both_start_marks_and_separate_common_terminals() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let saved = f.0.join("rm.tsm");
    let (_, iec) = winding_unit(
        &items,
        &saved,
        "XFMR_CERN_HCRAASE001",
        1,
        &[
            ("2", "PDOT", -4, -2),
            ("1", "COM", -4, -6),
            ("3", "P", -4, -10),
            ("7", "NC", -4, -12),
            ("5", "SDOT", 12, -2),
            ("4", "COM", 12, -6),
            ("6", "S", 12, -10),
            ("8", "NC", 12, -12),
        ],
    )?;
    sections(
        &iec,
        &[[2413, -3302], [2413, -8382], [7747, -3302], [7747, -8382]],
        false,
    );
    let (_, iec) = winding_unit(
        &items,
        &saved,
        "XFMR_CERN_HCRAJFX",
        1,
        &[
            ("2", "PDOT", -4, -2),
            ("1", "COM", -4, -6),
            ("6", "NC", -4, -10),
            ("7", "NC", -4, -12),
            ("3", "SDOT", 12, -2),
            ("4", "COM", 12, -6),
            ("5", "S", 12, -10),
            ("8", "NC", 12, -12),
        ],
    )?;
    sections(&iec, &[[2413, -3302], [7747, -3302], [7747, -8382]], false);
    let (_, iec) = winding_unit(
        &items,
        &saved,
        "XFMR_CERN_HCRALWW",
        1,
        &[
            ("6", "PDOT", -4, -2),
            ("7", "COM", -4, -6),
            ("8", "P", -4, -10),
            ("5", "NC", -4, -12),
            ("13", "NC", -4, -16),
            ("12", "SDOT", 12, -2),
            ("1", "COM", 12, -6),
            ("2", "S", 12, -10),
            ("11", "NC", 12, -12),
            ("14", "NC", 12, -16),
        ],
    )?;
    sections(
        &iec,
        &[[2413, -3302], [2413, -8382], [7747, -3302], [7747, -8382]],
        false,
    );
    Ok(())
}

#[test]
fn displaced_secondary_keeps_three_distinct_unused_sites() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let saved = f.0.join("rm.tsm");
    let (_, iec) = winding_unit(
        &items,
        &saved,
        "XFMR_CERN_HCRANDA002",
        1,
        &[
            ("2", "PDOT", -4, -2),
            ("1", "COM", -4, -6),
            ("3", "P", -4, -10),
            ("7", "NC", -4, -14),
            ("8", "NC", -4, -16),
            ("5-NC", "NC", 12, -12),
            ("4-NC", "NC", 12, -14),
            ("6-NC", "NC", 12, -16),
            ("5", "5", 16, -4),
            ("4", "4", 16, -6),
            ("6", "6", 16, -8),
        ],
    )?;
    sections(
        &iec,
        &[[2413, -3302], [2413, -8382], [7747, -3302], [7747, -8382]],
        false,
    );
    for path in [
        &[
            [6_858_000, -2_540_000],
            [10_160_000, -2_540_000],
            [12_700_000, -5_080_000],
            [15_240_000, -5_080_000],
        ][..],
        &[[6_858_000, -7_620_000], [15_240_000, -7_620_000]],
        &[
            [6_858_000, -12_700_000],
            [10_160_000, -12_700_000],
            [12_700_000, -10_160_000],
            [15_240_000, -10_160_000],
        ],
    ] {
        assert!(
            iec.artwork.graphics.iter().any(
                |g| matches!(&g.geometry,Geometry::Polyline{points} if points.as_slice()==path)
            )
        );
    }
    Ok(())
}

#[test]
fn rm6_variants_keep_mechanical_sites_and_phase() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let saved = f.0.join("rm.tsm");
    let (_, iec) = winding_unit(
        &items,
        &saved,
        "XFMR_CERN_HCRANDA003",
        1,
        &[
            ("3", "PDOT", -4, -2),
            ("4", "COM", -4, -6),
            ("1", "NC", -4, -10),
            ("2", "NC", -4, -12),
            ("5", "NC", -4, -14),
            ("6", "NC", -4, -16),
            ("MECH1", "NC", -4, -20),
            ("10", "SDOT", 16, -2),
            ("9", "COM", 16, -6),
            ("7", "NC", 16, -10),
            ("8", "NC", 16, -12),
            ("11", "NC", 16, -14),
            ("12", "NC", 16, -16),
            ("MECH2", "NC", 16, -20),
        ],
    )?;
    sections(&iec, &[[4953, -3302], [10287, -3302]], false);
    let (_, iec) = winding_unit(
        &items,
        &saved,
        "XFMR_CERN_HCRANYM001",
        1,
        &[
            ("1", "NC", -4, -2),
            ("2", "NC", -4, -4),
            ("3", "3", -4, -6),
            ("4", "4", -4, -10),
            ("5", "NC", -4, -12),
            ("6", "NC", -4, -14),
            ("13", "13", -4, -16),
            ("12", "NC", 12, -2),
            ("11", "NC", 12, -4),
            ("10", "10", 12, -6),
            ("9", "9", 12, -10),
            ("8", "NC", 12, -12),
            ("7", "NC", 12, -14),
            ("14", "14", 12, -16),
        ],
    )?;
    sections(&iec, &[[2413, -11938], [7747, -11938]], false);
    for name in ["XFMR_CERN_HCRAPJH001", "XFMR_CERN_HCRAQMF"] {
        let (_, iec) = winding_unit(
            &items,
            &saved,
            name,
            1,
            &[
                ("3", "PDOT", -4, -2),
                ("4", "COM", -4, -6),
                ("1", "NC", -4, -10),
                ("2", "NC", -4, -12),
                ("5", "NC", -4, -14),
                ("6", "NC", -4, -16),
                ("10", "SDOT", 16, -2),
                ("9", "COM", 16, -6),
                ("7", "NC", 16, -10),
                ("8", "NC", 16, -12),
                ("11", "NC", 16, -14),
                ("12", "NC", 16, -16),
            ],
        )?;
        sections(&iec, &[[4953, -3302], [10287, -3302]], false);
    }
    Ok(())
}

#[test]
fn split_headers_retain_separate_unit_pins_and_windings() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let saved = f.0.join("rm.tsm");
    for name in ["XFMR_CERN_HCRAPJH001_a", "XFMR_CERN_HCRAQMF_a"] {
        let (_, iec) = winding_unit(
            &items,
            &saved,
            name,
            1,
            &[
                ("1", "NC", -4, -2),
                ("2", "NC", -4, -4),
                ("3", "3", -4, -6),
                ("4", "4", -4, -8),
                ("5", "NC", -4, -10),
                ("6", "NC", -4, -12),
                ("MECH1", "MECH1", -4, -16),
            ],
        )?;
        sections(&iec, &[[2413, -8382]], true);
        let (_, iec) = winding_unit(
            &items,
            &saved,
            name,
            2,
            &[
                ("12", "NC", -4, -2),
                ("11", "NC", -4, -4),
                ("10", "10", -4, -6),
                ("9", "9", -4, -8),
                ("8", "NC", -4, -10),
                ("7", "NC", -4, -12),
                ("MECH2", "MECH2", -4, -16),
            ],
        )?;
        sections(&iec, &[[2413, -8382]], true);
    }
    Ok(())
}
