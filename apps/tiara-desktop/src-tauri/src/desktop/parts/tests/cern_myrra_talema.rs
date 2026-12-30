use super::Fixture;
use super::cern::library;
use super::cern_windings::{marks, winding};
use tiara_parts::drawing::{Drawing, Geometry};

// A common suffix identifies like phase only within one side of the transformer.
fn relative_phase_labels(view: &Drawing) {
    let graphics = &view.artwork.graphics;
    for pin in &view.pins {
        assert!(
            graphics
                .iter()
                .any(|g| matches!(&g.geometry,Geometry::Text{label} if label.value==pin.name))
        );
    }
    assert!(
        !graphics
            .iter()
            .any(|g| matches!(&g.geometry, Geometry::Circle { .. }))
    );
}
#[test]
fn myrra_ei_keeps_cern_pad_ids_and_marks_only_the_secondaries() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_MYRRA_44000_EI38-13.6",
        &[
            ("1", "PRI_1", -4, -2),
            ("5", "PRI_5", -4, -14),
            ("10", "SEC2_DOT", 14, -2),
            ("9", "SEC2", 14, -6),
            ("7", "SEC1_DOT", 14, -10),
            ("6", "SEC1", 14, -14),
        ],
    )?;
    marks(&standard, &[[9271, -1651], [9271, -11811]]);
    marks(&iec, &[[9779, -1651], [9779, -11811]]);
    for view in [&standard, &iec] {
        assert_eq!(
            view.artwork
                .graphics
                .iter()
                .filter(|g| matches!(&g.geometry, Geometry::Circle { .. }))
                .count(),
            2
        );
    }
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_MYRRA_44000_EI42-14.8",
        &[
            ("1", "PRI_1", -4, -2),
            ("5", "PRI_5", -4, -14),
            ("10", "SEC2_DOT", 14, -2),
            ("9", "SEC2", 14, -6),
            ("7", "SEC1_DOT", 14, -10),
            ("6", "SEC1", 14, -14),
        ],
    )?;
    marks(&standard, &[[9271, -1651], [9271, -11811]]);
    marks(&iec, &[[9779, -1651], [9779, -11811]]);
    for view in [&standard, &iec] {
        assert_eq!(
            view.artwork
                .graphics
                .iter()
                .filter(|g| matches!(&g.geometry, Geometry::Circle { .. }))
                .count(),
            2
        );
    }
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_MYRRA_44000_EI48-16.8",
        &[
            ("1", "PRI_1", -4, -2),
            ("7", "PRI_6", -4, -14),
            ("14", "SEC2_DOT_12", 14, -2),
            ("13", "SEC2_11", 14, -6),
            ("9", "SEC1_DOT_8", 14, -10),
            ("8", "SEC1_7", 14, -14),
        ],
    )?;
    marks(&standard, &[[9271, -1651], [9271, -11811]]);
    marks(&iec, &[[9779, -1651], [9779, -11811]]);
    for view in [&standard, &iec] {
        assert_eq!(
            view.artwork
                .graphics
                .iter()
                .filter(|g| matches!(&g.geometry, Geometry::Circle { .. }))
                .count(),
            2
        );
    }
    Ok(())
}

#[test]
fn myrra_ui_keeps_separate_phase_groups_for_primary_and_secondary() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_MYRRA_45000_UI30",
        &[
            ("1", "P1a", -4, -2),
            ("3", "P1b", -4, -6),
            ("5", "P2b", -4, -10),
            ("7", "P2a", -4, -14),
            ("16", "S1x", 14, -2),
            ("14", "S1y", 14, -6),
            ("12", "S2y", 14, -10),
            ("10", "S2x", 14, -14),
        ],
    )?;
    relative_phase_labels(&standard);
    relative_phase_labels(&iec);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_MYRRA_45000_UI39",
        &[
            ("1", "P1a", -4, -2),
            ("4", "P1b", -4, -6),
            ("6", "P2b", -4, -10),
            ("9", "P2a", -4, -14),
            ("19", "S1x", 14, -2),
            ("17", "S1y", 14, -6),
            ("14", "S2y", 14, -10),
            ("12", "S2x", 14, -14),
        ],
    )?;
    relative_phase_labels(&standard);
    relative_phase_labels(&iec);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_MYRRA_45000_UI48",
        &[
            ("1", "P1a", -4, -2),
            ("4", "P1b", -4, -6),
            ("9", "P2a", -4, -10),
            ("12", "P2b", -4, -14),
            ("23", "S1x", 14, -2),
            ("20", "S1y", 14, -6),
            ("17", "S2x", 14, -10),
            ("14", "S2y", 14, -14),
        ],
    )?;
    relative_phase_labels(&standard);
    relative_phase_labels(&iec);
    Ok(())
}

#[test]
fn talema_preserves_both_primary_and_secondary_pairs() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_TALEMA_70000K",
        &[
            ("4", "PRI1_DOT", -4, -2),
            ("3", "PRI1", -4, -6),
            ("6", "PRI2_DOT", -4, -10),
            ("5", "PRI2", -4, -14),
            ("13", "SEC1_DOT", 14, -2),
            ("14", "SEC1", 14, -6),
            ("11", "SEC2_DOT", 14, -10),
            ("12", "SEC2", 14, -14),
        ],
    )?;
    marks(
        &standard,
        &[[3429, -2413], [3429, -12573], [9271, -2413], [9271, -12573]],
    );
    marks(
        &iec,
        &[[3175, -1651], [3175, -11811], [9525, -1651], [9525, -11811]],
    );
    Ok(())
}
