use super::Fixture;
use super::cern::library;
use super::cern_windings::{marks, winding};
use tiara_parts::drawing::{Drawing, Fill, Geometry};

// The manufacturer does not specify both ends of a phase relationship for AQ and AX.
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
fn pulse_distinguishes_the_bms_choke_and_push_pull_taps() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_PULSE_HM2108NL",
        &[
            ("1", "A1", -4, -2),
            ("2", "CT_A", -4, -4),
            ("3", "A2", -4, -6),
            ("6", "B1", 28, -2),
            ("5", "CT_B", 28, -4),
            ("4", "B2", 28, -6),
        ],
    )?;
    phase_marks(
        &standard,
        &[
            [9017, -3175],
            [9017, -5715],
            [12827, -3175],
            [12827, -5715],
            [14097, -3810],
            [14097, -6350],
        ],
    );
    phase_marks(
        &iec,
        &[
            [14605, -3810],
            [14605, -6350],
            [8255, -3175],
            [13335, -3175],
            [8255, -5715],
            [13335, -5715],
        ],
    );
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_PULSE_PH9085",
        &[
            ("1", "PRI_DOT", -4, -2),
            ("2", "PRI_CT", -4, -4),
            ("3", "PRI", -4, -6),
            ("6", "SEC_DOT", 12, -2),
            ("5", "SEC_CT", 12, -4),
            ("4", "SEC", 12, -6),
        ],
    )?;
    phase_marks(
        &standard,
        &[[2667, -3175], [2667, -5715], [7493, -3175], [7493, -5715]],
    );
    phase_marks(
        &iec,
        &[[2794, -3175], [2794, -5715], [7366, -3175], [7366, -5715]],
    );
    Ok(())
}

#[test]
fn current_measurement_keeps_the_external_conductor_out_of_the_board_nets() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_PULSE_PA1005",
        &[
            ("8", "PRI_DOT", -4, -2),
            ("7", "PRI", -4, -6),
            ("1", "SEC_DOT", 12, -2),
            ("3", "SEC", 12, -6),
            ("2", "NC", 12, -4),
            ("4", "NC", 12, -8),
            ("5", "NC", -4, -4),
            ("6", "NC", -4, -8),
        ],
    )?;
    phase_marks(&standard, &[[4445, -2540], [5715, -2540]]);
    phase_marks(&iec, &[[2540, -1651], [7620, -1651]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_PULSE_PE-51688",
        &[("1", "SEC_DOT", 10, -2), ("3", "SEC", 10, -6)],
    )?;
    phase_marks(&standard, &[[5842, -1778]]);
    phase_marks(&iec, &[[4826, -1778]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_TALEMA_AC",
        &[
            ("1", "S1_DOT", 10, -2),
            ("3", "NC", 10, -4),
            ("2", "S2", 10, -6),
        ],
    )?;
    phase_marks(&standard, &[[1524, -1778], [5842, -1778]]);
    phase_marks(&iec, &[[3048, -889], [4826, -1778]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_TALEMA_AQ",
        &[
            ("1", "START", 10, -2),
            ("2", "FINISH", 10, -6),
            ("3", "NC", 10, -8),
            ("4", "NC", 10, -10),
        ],
    )?;
    phase_marks(&standard, &[]);
    phase_marks(&iec, &[]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_TALEMA_AX",
        &[("1", "S1", 10, -2), ("3", "S2", 10, -6)],
    )?;
    phase_marks(&standard, &[]);
    phase_marks(&iec, &[]);
    Ok(())
}

#[test]
fn flyback_leaves_parallel_straps_external() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_WURTH_750311591",
        &[
            ("1", "PRI_A_DOT", -4, -2),
            ("2", "PRI_B_DOT", -4, -4),
            ("4", "PRI_B", -4, -8),
            ("3", "PRI_A", -4, -10),
            ("5", "AUX_DOT", -4, -14),
            ("6", "AUX", -4, -18),
            ("12", "SEC_A_DOT", 18, -4),
            ("11", "SEC_B_DOT", 18, -6),
            ("10", "SEC_C_DOT", 18, -8),
            ("7", "SEC_C", 18, -12),
            ("8", "SEC_B", 18, -14),
            ("9", "SEC_A", 18, -16),
        ],
    )?;
    phase_marks(
        &standard,
        &[
            [3810, -5080],
            [6350, -2540],
            [6350, -17780],
            [8890, -5080],
            [11430, -7620],
            [13970, -10160],
        ],
    );
    phase_marks(
        &iec,
        &[
            [6350, -2540],
            [3810, -5080],
            [6350, -17780],
            [8890, -5080],
            [11430, -7620],
            [13970, -10160],
        ],
    );
    Ok(())
}

#[test]
fn flyback_preserves_the_rev_6b_primary_tap() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_WURTH_750811611",
        &[
            ("3", "PRI_DOT", -4, -2),
            ("2", "PRI_TAP_DOT", -4, -6),
            ("1", "PRI", -4, -10),
            ("6", "AUX6V_DOT", -4, -12),
            ("5", "AUX_TAP_DOT", -4, -16),
            ("4", "AUX14V", -4, -20),
            ("7", "SEC1_DOT", 16, -6),
            ("10", "SEC1", 16, -10),
            ("8", "SEC2_DOT", 16, -12),
            ("11", "SEC2", 16, -16),
            ("9", "NC", 16, -20),
            ("12", "NC", 16, -2),
        ],
    )?;
    phase_marks(
        &standard,
        &[
            [6350, -2540],
            [6350, -7620],
            [6350, -15240],
            [6350, -20320],
            [8890, -7620],
            [8890, -15240],
        ],
    );
    phase_marks(
        &iec,
        &[
            [6350, -2540],
            [6350, -7620],
            [6350, -15240],
            [6350, -20320],
            [8890, -7620],
            [8890, -15240],
        ],
    );
    Ok(())
}

#[test]
fn ep7_keeps_unused_pins_isolated() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_WURTH_7750311692",
        &[
            ("1", "NC", -4, -2),
            ("3", "PRI_DOT", -4, -6),
            ("4", "PRI", -4, -10),
            ("2", "NC", -4, -14),
            ("8", "SEC1_DOT", 12, -2),
            ("6", "SEC1", 12, -6),
            ("7", "SEC2_DOT", 12, -10),
            ("5", "SEC2", 12, -14),
        ],
    )?;
    phase_marks(&standard, &[[3810, -7620], [6350, -2540], [6350, -12700]]);
    phase_marks(&iec, &[[3810, -7620], [6350, -2540], [6350, -12700]]);
    Ok(())
}
