use super::Fixture;
use super::cern::library;
use super::cern_windings::{marks, winding};
use tiara_parts::drawing::{Drawing, Geometry};

fn labels(view: &Drawing, text: &str) -> usize {
    view.artwork
        .graphics
        .iter()
        .filter(|g| matches!(&g.geometry, Geometry::Text { label } if label.value == text))
        .count()
}

#[test]
fn minirf_primary_return_and_secondary_tap_are_wireable() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_MINIRF_RFXF3513",
        &[
            ("4", "PDOT", -4, -2),
            ("5", "P", -4, -6),
            ("3", "SDOT", 12, -2),
            ("2", "SCT", 12, -4),
            ("1", "S", 12, -6),
        ],
    )?;
    marks(&standard, &[[4445, -2540], [5715, -2540]]);
    marks(&iec, &[[2540, -1651], [7620, -1651]]);
    Ok(())
}

#[test]
fn macom_baluns_keep_their_distinct_ports_and_external_ground_options() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_MACOM_MABA-007159",
        &[
            ("5", "PRI_DOT", 0, 3),
            ("4", "PRI_GND", 0, 0),
            ("1", "SEC_DOT", 6, 3),
            ("3", "SEC", 6, 0),
            ("2", "NC_GND_REC", 6, -3),
        ],
    )?;
    for view in [&standard, &iec] {
        marks(view, &[[1270, 2540], [6350, 2540]]);
        assert_eq!(labels(view, "GND rec."), 1);
    }
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_MACOM_MABA-009210",
        &[
            ("1", "PRI_IN_DOT", -4, -2),
            ("4", "PRI_GND", -4, -8),
            ("2", "SEC_COUPLED", 16, -2),
            ("3", "SEC_THROUGH_DOT", 16, -8),
        ],
    )?;
    for view in [&standard, &iec] {
        marks(view, &[[1270, -3429], [13970, -9271]]);
        assert_eq!(labels(view, "GND rec."), 0);
        assert_eq!(labels(view, "Z 1:1"), 1);
    }
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_MACOM_MABA-011013",
        &[
            ("1", "PRI_IN_DOT", -4, -2),
            ("2", "PRI_GND", -4, -8),
            ("4", "SEC_DOT", 16, -2),
            ("3", "SEC", 16, -8),
        ],
    )?;
    for view in [&standard, &iec] {
        marks(view, &[[1270, -3429], [13970, -3429]]);
        assert_eq!(labels(view, "GND rec."), 0);
        assert_eq!(labels(view, "Z 1:1"), 1);
    }
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_MACOM_MABA-011118",
        &[
            ("1", "PRI_IN_DOT", -4, -2),
            ("2", "PRI_GND", -4, -8),
            ("3", "NU_GND_REC", -4, -12),
            ("6", "SEC_OUT1", 16, -2),
            ("5", "SEC_OUT2_DOT", 16, -8),
            ("4", "NU_GND_REC", 16, -12),
        ],
    )?;
    for view in [&standard, &iec] {
        marks(view, &[[1270, -3429], [13970, -9271]]);
        assert_eq!(labels(view, "GND rec."), 2);
        assert_eq!(labels(view, "Z 1:2"), 1);
    }
    Ok(())
}

#[test]
fn anaren_keeps_the_bias_port_separate_from_the_unused_contact() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_ANAREN_BD0205F5050A00",
        &[
            ("9", "GND", -4, -2),
            ("10", "GND", -4, -4),
            ("1", "UNBAL", -4, -8),
            ("2", "NC", -4, -10),
            ("3", "GND/DIFF", -4, -12),
            ("4", "GND", -4, -16),
            ("5", "GND", -4, -18),
            ("8", "BAL_P2", 28, -2),
            ("7", "DC_BIAS", 28, -10),
            ("6", "BAL_P1", 28, -18),
        ],
    )?;
    for view in [&standard, &iec] {
        marks(view, &[[19050, -12700]]);
        assert_eq!(labels(view, "DC_BIAS"), 1);
        assert_eq!(labels(view, "GND/DIFF"), 1);
    }
    Ok(())
}
