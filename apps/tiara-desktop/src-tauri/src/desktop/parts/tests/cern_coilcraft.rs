use super::Fixture;
use super::Item;
use super::cern::library;
use super::cern_windings::{Site, marks, winding};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Geometry};

fn verify(items: &[Item], file: &Path, model: &str, sites: &[Site<'_>]) -> Result<Drawing, String> {
    let (standard, iec) = winding(items, file, &format!("XFMR_COILCRAFT_{model}"), sites)?;
    for drawing in [&standard, &iec] {
        let pcb_links =
            drawing.artwork.graphics.iter().any(
                |g| matches!(&g.geometry, Geometry::Text{label} if label.value.contains("PCB")),
            );
        assert_eq!(
            pcb_links,
            matches!(
                model,
                "CS2106L" | "GA3459-BL" | "FA2925-AL" | "POE600F" | "FCT1"
            ),
            "{model}"
        );
    }
    if model == "GA3459-BL" {
        // Pin 6 is the shield return. The polarity dot is beside the lower end (7).
        marks(
            &standard,
            &[[12700, -15240], [13970, -1270], [13970, -7620]],
        );
    }
    Ok(iec)
}

#[test]
fn wideband_primary_and_secondary_taps_are_package_specific() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("coilcraft.tsm");
    let body = verify(
        &items,
        &file,
        "1812WBT2",
        &[
            ("1", "PDOT", -4, -2),
            ("2", "P", -4, -6),
            ("3", "S", 12, -6),
            ("4", "SDOT", 12, -2),
        ],
    )?;
    marks(&body, &[[2540, -1270], [7620, -1270]]);
    let body = verify(
        &items,
        &file,
        "PWB_TYPE B",
        &[
            ("1", "PDOT", -4, -2),
            ("2", "NC", -4, -6),
            ("3", "P", -4, -10),
            ("4", "S", 12, -10),
            ("5", "SCT", 12, -6),
            ("6", "SDOT", 12, -2),
        ],
    )?;
    marks(&body, &[[2540, -1270], [7620, -1270]]);
    let body = verify(
        &items,
        &file,
        "TTWB_TYPE B",
        &[
            ("1", "PDOT", -4, -2),
            ("2", "NC", -4, -6),
            ("3", "P", -4, -10),
            ("4", "S", 12, -10),
            ("5", "SCT", 12, -6),
            ("6", "SDOT", 12, -2),
        ],
    )?;
    marks(&body, &[[2540, -1270], [7620, -1270]]);
    let body = verify(
        &items,
        &file,
        "WBC_TYPE A",
        &[
            ("1", "SDOT", 12, -2),
            ("2", "NC", 12, -6),
            ("3", "S", 12, -10),
            ("4", "P", -4, -10),
            ("5", "NC", -4, -6),
            ("6", "PDOT", -4, -2),
        ],
    )?;
    marks(&body, &[[2540, -1270], [7620, -1270]]);
    let body = verify(
        &items,
        &file,
        "WBC_TYPE B",
        &[
            ("1", "SDOT", 12, -2),
            ("2", "SCT", 12, -6),
            ("3", "S", 12, -10),
            ("4", "P", -4, -10),
            ("5", "NC", -4, -6),
            ("6", "PDOT", -4, -2),
        ],
    )?;
    marks(&body, &[[2540, -1270], [7620, -1270]]);
    let body = verify(
        &items,
        &file,
        "WBT",
        &[
            ("1", "SDOT", 12, -2),
            ("2", "SCT", 12, -6),
            ("3", "S", 12, -10),
            ("4", "P", -4, -10),
            ("5", "PCT", -4, -6),
            ("6", "PDOT", -4, -2),
        ],
    )?;
    marks(&body, &[[2540, -1270], [7620, -1270]]);
    Ok(())
}

#[test]
fn planar_and_miniature_transformers_preserve_tap_polarity() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("coilcraft.tsm");
    let body = verify(
        &items,
        &file,
        "A0152-AL",
        &[
            ("1", "PRI_DOT", -4, -2),
            ("2", "PRI_CT", -4, -6),
            ("3", "PRI", -4, -10),
            ("4", "SEC_DOT", 12, -2),
            ("5", "SEC_CT", 12, -6),
            ("6", "SEC", 12, -10),
        ],
    )?;
    marks(
        &body,
        &[[2540, -3429], [2540, -8509], [7620, -3429], [7620, -8509]],
    );
    let body = verify(
        &items,
        &file,
        "Q4470-CLD",
        &[
            ("1", "PRI_DOT", -4, -2),
            ("2", "PRI_CT", -4, -6),
            ("3", "PRI", -4, -10),
            ("4", "SEC", 12, -10),
            ("5", "SEC_CT", 12, -6),
            ("6", "SEC_DOT", 12, -2),
        ],
    )?;
    marks(
        &body,
        &[[2540, -3429], [2540, -8509], [7620, -3429], [7620, -8509]],
    );
    let body = verify(
        &items,
        &file,
        "POE120PL",
        &[
            ("1", "AUX_DOT", -4, -14),
            ("2", "PRI_DOT", -4, -2),
            ("4", "PRI_TAP", -4, -6),
            ("5", "PRI", -4, -10),
            ("6", "AUX", -4, -18),
            ("8", "SEC_DOT", 14, -14),
            ("10", "SEC", 14, -10),
        ],
    )?;
    marks(
        &body,
        &[[3175, -3429], [3175, -8509], [3175, -18669], [9525, -16891]],
    );
    Ok(())
}

#[test]
fn parallel_windings_require_external_links() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("coilcraft.tsm");
    let body = verify(
        &items,
        &file,
        "FA2925-AL",
        &[
            ("1", "PRI", -4, -10),
            ("2", "PRI_DOT", -4, -2),
            ("3", "DNC", -4, -14),
            ("4", "DNC", -4, -16),
            ("5", "DNC", 12, -14),
            ("6", "DNC", 12, -16),
            ("7", "SEC1_DOT", 12, -2),
            ("8", "SEC2_DOT", 12, -4),
            ("9", "SEC1", 12, -10),
            ("10", "SEC2", 12, -8),
        ],
    )?;
    marks(&body, &[[2540, -4191], [4064, -4191], [6604, -4191]]);
    let body = verify(
        &items,
        &file,
        "POE600F",
        &[
            ("1", "PRI1_DOT", -4, -4),
            ("2", "PRI2_DOT", -4, -6),
            ("3", "PRI1", -4, -12),
            ("4", "PRI2", -4, -10),
            ("5", "AUX", -4, -18),
            ("6", "AUX_DOT", -4, -14),
            ("7", "SEC1", 18, -14),
            ("8", "SEC2", 18, -12),
            ("9", "SEC3", 18, -10),
            ("10", "SEC3_DOT", 18, -6),
            ("11", "SEC2_DOT", 18, -4),
            ("12", "SEC1_DOT", 18, -2),
        ],
    )?;
    marks(
        &body,
        &[
            [6096, -6731],
            [3556, -6731],
            [6096, -16891],
            [9144, -6731],
            [11684, -6731],
            [14224, -6731],
        ],
    );
    let body = verify(
        &items,
        &file,
        "CS2106L",
        &[
            ("1", "PRI1_DOT", -4, -2),
            ("2", "PRI2_DOT", -4, -4),
            ("3", "PRI2", -4, -8),
            ("4", "PRI1", -4, -10),
            ("5", "SEC", 12, -10),
            ("8", "SEC_DOT", 12, -2),
        ],
    )?;
    marks(&body, &[[1651, -4191], [4191, -4191], [9779, -4191]]);
    let body = verify(
        &items,
        &file,
        "FCT1",
        &[
            ("1", "PRI_DOT", -4, -2),
            ("2", "PRI", -4, -10),
            ("3", "NU", -4, -12),
            ("4", "AUX_DOT", -4, -14),
            ("5", "AUX", -4, -18),
            ("6", "SEC1", 18, -14),
            ("7", "SEC2", 18, -12),
            ("8", "NU", 18, -8),
            ("9", "SEC2_DOT", 18, -4),
            ("10", "SEC1_DOT", 18, -2),
        ],
    )?;
    marks(
        &body,
        &[
            [4191, -4191],
            [4191, -16891],
            [11049, -6731],
            [13589, -6731],
        ],
    );
    Ok(())
}

#[test]
fn feedback_and_shield_contacts_retain_their_own_polarity() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("coilcraft.tsm");
    let body = verify(
        &items,
        &file,
        "FL2015_A",
        &[
            ("1", "PRI", -4, -2),
            ("2", "FB", -4, -12),
            ("3", "PRI_CT", -4, -6),
            ("4", "FB_DOT", -4, -16),
            ("5", "PRI_DOT", -4, -10),
            ("6", "NU", -4, -18),
            ("7", "NU", 16, -4),
            ("8", "SEC", 16, -2),
            ("9", "SEC_DOT", 16, -16),
            ("10", "NU", 16, -18),
        ],
    )?;
    marks(
        &body,
        &[
            [4953, -6731],
            [4953, -11811],
            [4953, -19431],
            [10287, -14859],
        ],
    );
    let body = verify(
        &items,
        &file,
        "GA3459-BL",
        &[
            ("1", "PRI1_DOT", -4, -2),
            ("2", "PRI2_DOT", -4, -4),
            ("3", "PRI3_DOT", -4, -6),
            ("4", "PRI4_DOT", -4, -8),
            ("5", "NU", 16, -4),
            ("6", "SEC_SHIELD", 16, -6),
            ("7", "SEC_DOT", 16, -14),
            ("8", "NU", 16, -16),
            ("9", "PRI4", -4, -12),
            ("10", "PRI3", -4, -14),
            ("11", "PRI2", -4, -16),
            ("12", "PRI1", -4, -18),
        ],
    )?;
    marks(
        &body,
        &[
            [1651, -9271],
            [4191, -9271],
            [6731, -9271],
            [9271, -9271],
            [13081, -16129],
            [13970, -1270],
            [13970, -7620],
        ],
    );
    Ok(())
}
