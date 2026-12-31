use super::Fixture;
use super::cern::library;
use super::cern_windings::{marks, winding};
use tiara_parts::drawing::{Drawing, Fill, Geometry};

// Winding starts and tap functions follow the supplier drawings.
fn phase_marks(view: &Drawing, locations: &[[i32; 2]]) {
    let count = view
        .artwork
        .graphics
        .iter()
        .filter(|g| g.fill == Fill::Outline && matches!(g.geometry, Geometry::Circle { .. }))
        .count();
    assert_eq!(count, locations.len());
    marks(view, locations);
}

#[test]
fn era_keeps_the_same_windings_in_each_layout() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_ERA_030 Type1",
        &[
            ("5", "5", -4, -2),
            ("1", "1", -4, -6),
            ("7", "7", 12, -2),
            ("9", "9", 12, -6),
        ],
    )?;
    phase_marks(&standard, &[[3175, -7620], [6985, -2540]]);
    phase_marks(&iec, &[[2540, -6985], [7620, -3175]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_ERA_030 Type1 [alt]",
        &[
            ("5", "5", -4, -2),
            ("1", "1", -4, -6),
            ("7", "7", 12, -2),
            ("9", "9", 12, -6),
        ],
    )?;
    phase_marks(&standard, &[[3175, -7620], [6985, -2540]]);
    phase_marks(&iec, &[[2540, -6985], [7620, -3175]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_ERA_054 Type1",
        &[
            ("7", "7", -4, -4),
            ("1", "1", -4, -8),
            ("8", "NC", 14, -2),
            ("9", "9", 14, -4),
            ("13", "13", 14, -8),
            ("14", "NC", 14, -10),
        ],
    )?;
    phase_marks(&standard, &[[3175, -10160], [9525, -5080]]);
    phase_marks(&iec, &[[3810, -9525], [8890, -5715]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_ERA_054 Type1 [alt]",
        &[
            ("7", "7", -4, -4),
            ("1", "1", -4, -8),
            ("8", "NC", 14, -2),
            ("9", "9", 14, -4),
            ("13", "13", 14, -8),
            ("14", "NC", 14, -10),
        ],
    )?;
    phase_marks(&standard, &[[3175, -10160], [9525, -5080]]);
    phase_marks(&iec, &[[3810, -9525], [8890, -5715]]);
    Ok(())
}

#[test]
fn era_preserves_separate_fifteen_volt_secondaries() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_ERA_EE020 Type2",
        &[
            ("4", "4", -4, -2),
            ("1", "1", -4, -14),
            ("5", "5", 14, -2),
            ("6", "6", 14, -6),
            ("7", "7", 14, -10),
            ("8", "8", 14, -14),
        ],
    )?;
    phase_marks(&standard, &[[3175, -15240], [9525, -2540], [9525, -12700]]);
    phase_marks(&iec, &[[3810, -17145], [8890, -3175], [8890, -13335]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_ERA_EE020 Type2 [alt]",
        &[
            ("4", "4", -4, -2),
            ("1", "1", -4, -14),
            ("5", "5", 14, -2),
            ("6", "6", 14, -6),
            ("7", "7", 14, -10),
            ("8", "8", 14, -14),
        ],
    )?;
    phase_marks(&standard, &[[3175, -15240], [9525, -2540], [9525, -12700]]);
    phase_marks(&iec, &[[3810, -17145], [8890, -3175], [8890, -13335]]);
    Ok(())
}

#[test]
fn audio_taps_and_bus_primaries_are_independent() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_HAMMOND_101",
        &[
            ("1", "PRI_DOT", -4, -2),
            ("2", "PRI_CT", -4, -4),
            ("3", "PRI", -4, -6),
            ("4", "NC", -4, -8),
            ("6", "SEC_DOT", 12, -2),
            ("7", "SEC_CT", 12, -4),
            ("8", "SEC", 12, -6),
            ("5", "NC", 12, -8),
        ],
    )?;
    phase_marks(&standard, &[[4445, -2540], [5715, -2540]]);
    phase_marks(&iec, &[[3429, -1651], [6731, -1651]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_VICOR_29768",
        &[
            ("1", "PRI1_RED_DOT", -4, -2),
            ("2", "PRI1_RED", -4, -6),
            ("3", "PRI2_WHITE_DOT", -4, -8),
            ("4", "PRI2_WHITE", -4, -12),
            ("5", "SEC_BLUE_DOT", 14, -2),
            ("6", "SEC_BLUE", 14, -6),
        ],
    )?;
    phase_marks(&standard, &[[4572, -2540], [4572, -10160], [8128, -2540]]);
    phase_marks(&iec, &[[3810, -3175], [3810, -10795], [8890, -3175]]);
    Ok(())
}

#[test]
fn power_choke_and_coupled_windings_keep_external_straps() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_LAIRD_CMX1211Z321B-10",
        &[
            ("4", "A", -2, 0),
            ("1", "A_DOT", -2, -6),
            ("3", "B", 5, 0),
            ("2", "B_DOT", 5, -6),
        ],
    )?;
    phase_marks(&standard, &[[1270, -6350], [2540, -6350]]);
    phase_marks(&iec, &[[1270, -6985], [2540, -6985]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_SUMIDA_CLS62",
        &[
            ("1", "A_DOT", -2, -2),
            ("4", "A", -2, -6),
            ("2", "B_DOT", 6, -2),
            ("3", "B", 6, -6),
        ],
    )?;
    phase_marks(&standard, &[[1905, -1905], [3175, -1905]]);
    phase_marks(&iec, &[[635, -1651], [4445, -1651]]);
    Ok(())
}
