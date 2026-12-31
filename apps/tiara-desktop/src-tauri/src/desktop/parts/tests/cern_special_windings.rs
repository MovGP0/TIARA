use super::Fixture;
use super::cern::{check, find, library};
use super::cern_windings::{marks, winding};
use super::wiring::probe_groups;
use tiara_parts::drawing::{Drawing, Fill, Geometry};

fn details(body: &Drawing, starts: &[[i32; 2]], arcs: usize) {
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
        arcs
    );
}

#[test]
fn fieldtr_screens_require_an_external_return() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let saved = f.0.join("fieldtr.tsm");
    let item = find(&items, "XFMR_ALSTOM_FIELDTR")?;
    let (a, old) = probe_groups(item, 1, 1, &[], &saved, &[])?;
    let (b, iec) = probe_groups(item, 1, 2, &[], &saved, &[])?;
    assert_eq!(a, b);
    assert_eq!(old.pins, iec.pins);
    // An opaque foreground rectangle masked the windings in KiCad's Standard SVG.
    assert!(old.artwork.graphics.iter().any(|g| g.fill == Fill::Background && matches!(g.geometry, Geometry::Rectangle {..})));
    for body in [&old, &iec] {
        assert!(
            body.artwork
                .graphics
                .iter()
                .any(|g| matches!(&g.geometry,Geometry::Polyline{points}
           if points.ends_with(&[[6_350_000,-15_240_000],[12_700_000,-15_240_000]])))
        );
    }
    assert_eq!(iec.pins.len(), 6);
    for (number, name, x, y) in [
        ("5", "R", -4, -2),
        ("3", "Rn", -4, -10),
        ("7", "B1", -4, -12),
        ("2", "D", 14, -2),
        ("6", "Dn", 14, -10),
        ("8", "B2", 14, -12),
    ] {
        check(
            &iec,
            number,
            name,
            if y == -12 {
                "power_in"
            } else {
                "bidirectional"
            },
        )?;
        let pin = iec.terminal(number).ok_or("lost FIELDTR terminal")?;
        assert_eq!(pin.position_nm, [x * 1_270_000, y * 1_270_000]);
        assert_eq!(pin.angle, if x < 0 { 0 } else { 180 });
        assert_eq!(pin.shape, "line");
    }
    details(&iec, &[[3429, -3302], [9271, -3302], [0, -15240]], 16);
    assert!(iec.artwork.graphics.iter().any(|g|matches!(&g.geometry,Geometry::Polyline{points}
       if points.as_slice()==[[6_350_000,-12_700_000],[6_350_000,-15_240_000],[12_700_000,-15_240_000]])));
    Ok(())
}

#[test]
fn toroids_preserve_all_primary_and_secondary_pairs() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let saved = f.0.join("coils.tsm");
    let (_, iec) = winding(
        &items,
        &saved,
        "XFMR_TALEMA_22172-P1S03K",
        &[
            ("3", "PRI", -4, -2),
            ("6", "PRI", -4, -24),
            ("14", "SEC1", 14, -2),
            ("13", "SEC1", 14, -8),
            ("24", "SEC2", 14, -10),
            ("23", "SEC2", 14, -16),
            ("12", "SEC3", 14, -18),
            ("11", "SEC3", 14, -24),
        ],
    )?;
    details(&iec, &[], 40);
    let (_, iec) = winding(
        &items,
        &saved,
        "XFMR_TALEMA_308-752",
        &[
            ("P1", "P1", -8, -2),
            ("P2", "P2", -8, -24),
            ("S1", "S1", 22, -2),
            ("S2", "S2", 22, -8),
            ("S3", "S3", 22, -10),
            ("S4", "S4", 22, -16),
            ("S5", "S5", 22, -18),
            ("S6", "S6", 22, -24),
        ],
    )?;
    details(&iec, &[], 50);
    let (_, iec) = winding(
        &items,
        &saved,
        "XFMR_TALEMA_308863",
        &[
            ("P1", "P1", -8, -2),
            ("P2", "P2", -8, -16),
            ("S1", "S1", 22, -2),
            ("S2", "S2", 22, -8),
            ("S3", "S3", 22, -10),
            ("S4", "S4", 22, -16),
        ],
    )?;
    details(&iec, &[], 35);
    let (_, iec) = winding(
        &items,
        &saved,
        "XFMR_COMATEC_TTR/0041.385/CRN/01",
        &[
            ("P1", "P1", -10, -2),
            ("P2", "P2", -10, -12),
            ("S1", "S1", 20, -2),
            ("S2", "S2", 20, -6),
            ("S3", "S3", 20, -10),
            ("S4", "S4", 20, -14),
            ("S5", "S5", 20, -18),
            ("S6", "S6", 20, -22),
        ],
    )?;
    details(&iec, &[], 46);
    Ok(())
}

#[test]
fn pulse_and_voltage_transformers_keep_separate_screen_and_winding_contacts() -> Result<(), String>
{
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let saved = f.0.join("coils.tsm");
    let (_, iec) = winding(
        &items,
        &saved,
        "XFMR_TCT_SC120006-02",
        &[
            ("1", "PD", -4, -2),
            ("2", "P", -4, -10),
            ("3", "B", -4, -12),
            ("4", "SD", 14, -2),
            ("5", "S", 14, -10),
        ],
    )?;
    details(&iec, &[[2921, -3302], [9779, -3302], [10160, -12700]], 16);
    assert!(iec.artwork.graphics.iter().any(|g|matches!(&g.geometry,Geometry::Polyline{points}
    if points.as_slice()==[[7_620_000,-15_240_000],[10_160_000,-15_240_000],[10_160_000,-12_700_000]])));
    let (_, iec) = winding(
        &items,
        &saved,
        "XFMR_CME_17129",
        &[
            ("4", "PRI", -4, -2),
            ("1", "PRI", -4, -6),
            ("5", "PRI", -4, -10),
            ("8", "PRI", -4, -14),
            ("14", "SEC", 14, -2),
            ("12", "SEC", 14, -6),
            ("16", "SEC", 14, -10),
            ("10", "SEC", 14, -14),
        ],
    )?;
    details(&iec, &[], 16);
    let (_, iec) = winding(
        &items,
        &saved,
        "XFMR_EDA-02116_misc1",
        &[
            ("BLUE", "BLUE", -24, -2),
            ("WHITE", "WHITE", -24, -4),
            ("SCREEN", "SCREEN", -24, -6),
            ("GATE", "GATE", 30, -2),
            ("CATHODE", "CATHODE", 30, -10),
        ],
    )?;
    details(
        &iec,
        &[
            [-9525, -6350],
            [0, -6350],
            [17780, -12700],
            [11938, -1651],
            [16002, -1651],
        ],
        14,
    );
    Ok(())
}

#[test]
fn bobbin_drawings_distinguish_untapped_windings_and_unmapped_leads() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let saved = f.0.join("coils.tsm");
    let (_, iec) = winding(
        &items,
        &saved,
        "IND_EDA-01905-V1-0_misc3",
        &[("L1", "L1", -5, -2), ("L2", "L2", 11, -2)],
    )?;
    details(&iec, &[], 3);
    let (_, iec) = winding(
        &items,
        &saved,
        "IND_EDA-02352-V1-0_misc1",
        &[("3", "3", 0, 0), ("7", "7", 6, 0)],
    )?;
    details(&iec, &[], 3);
    let (_, iec) = winding(
        &items,
        &saved,
        "XFMR_EDA-01905-V1-0_misc4",
        &[
            ("P1", "P1", -7, -2),
            ("P2", "P2", -7, -14),
            ("S1", "S1", 17, -2),
            ("S2", "S2", 17, -14),
        ],
    )?;
    details(&iec, &[[3429, -3302], [9271, -3302]], 24);
    Ok(())
}

#[test]
fn etd_and_ef_windings_keep_opposite_primary_starts_and_four_distinct_taps() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let saved = f.0.join("coils.tsm");
    let (_, iec) = winding(
        &items,
        &saved,
        "XFMR_EDA-01905-V1-0_misc1",
        &[
            ("2", "2", -4, -2),
            ("6", "6", -4, -14),
            ("14", "14", 14, -2),
            ("12", "12", 14, -6),
            ("10", "10", 14, -10),
            ("8", "8", 14, -14),
        ],
    )?;
    details(&iec, &[[3429, -17018], [9271, -6858], [9271, -17018]], 20);
    let (_, iec) = winding(
        &items,
        &saved,
        "XFMR_EDA-01905-V1-0_misc2",
        &[
            ("2", "2", -4, -2),
            ("4", "4", -4, -14),
            ("10", "10", 14, -2),
            ("9", "9", 14, -6),
            ("7", "7", 14, -10),
            ("6", "6", 14, -14),
        ],
    )?;
    details(&iec, &[[3429, -3302], [9271, -6858], [9271, -17018]], 20);
    let (_, iec) = winding(
        &items,
        &saved,
        "XFMR_EDA-01905-V1-0_misc5",
        &[
            ("1", "PDOT", -4, -2),
            ("16", "P", -4, -12),
            ("2", "VCCDOT", -4, -36),
            ("15", "VCC", -4, -40),
            ("14", "S1", 14, -2),
            ("3", "S1DOT", 14, -6),
            ("13", "S2DOT", 14, -10),
            ("4", "S3", 14, -12),
            ("12", "S3DOT", 14, -16),
            ("5", "S4DOT", 14, -20),
            ("11", "S5", 14, -22),
            ("6", "S5DOT", 14, -26),
            ("10", "S6DOT", 14, -30),
            ("7", "S7", 14, -32),
            ("9", "S7DOT", 14, -36),
            ("8", "S8DOT", 14, -40),
        ],
    )?;
    details(
        &iec,
        &[
            [3429, -3302],
            [3429, -46482],
            [9271, -6858],
            [9271, -11938],
            [9271, -19558],
            [9271, -24638],
            [9271, -32258],
            [9271, -37338],
            [9271, -44958],
            [9271, -50038],
        ],
        46,
    );
    Ok(())
}
