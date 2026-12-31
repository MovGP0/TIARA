use super::Fixture;
use super::cern::library;
use super::cern_windings::{marks, winding_unit};
use tiara_parts::drawing::{Drawing, Fill, Geometry};

// Core windings, centre taps and line chokes must survive in both body styles.
// In particular, HALO's choke dots sit on the opposite side to Bourns'.
fn check_marks(view: &Drawing, count: usize, first: [i32; 2], last: [i32; 2]) {
    let actual = view
        .artwork
        .graphics
        .iter()
        .filter(|g| g.fill == Fill::Outline && matches!(g.geometry, Geometry::Circle { .. }))
        .count();
    assert_eq!(actual, count);
    marks(view, &[first, last]);
}

#[test]
fn bourns_sm51589pel() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding_unit(
        &items,
        &file,
        "XFMR_BOURNS_SM51589PEL",
        1,
        &[
            ("2", "MX1+", -4, -2),
            ("1", "MCT1", -4, -4),
            ("3", "MX1-", -4, -6),
            ("5", "MX2+", -4, -10),
            ("4", "MCT2", -4, -12),
            ("6", "MX2-", -4, -14),
            ("8", "MX3+", -4, -18),
            ("7", "MCT3", -4, -20),
            ("9", "MX3-", -4, -22),
            ("11", "MX4+", -4, -26),
            ("10", "MCT4", -4, -28),
            ("12", "MX4-", -4, -30),
            ("23", "TD1+", 16, -2),
            ("24", "TCT1", 16, -4),
            ("22", "TD1-", 16, -6),
            ("20", "TD2+", 16, -10),
            ("21", "TCT2", 16, -12),
            ("19", "TD2-", 16, -14),
            ("17", "TD3+", 16, -18),
            ("18", "TCT3", 16, -20),
            ("16", "TD3-", 16, -22),
            ("14", "TD4+", 16, -26),
            ("15", "TCT4", 16, -28),
            ("13", "TD4-", 16, -30),
        ],
    )?;
    check_marks(&standard, 24, [1397, -3175], [6477, -36830]);
    check_marks(&iec, 24, [1270, -3175], [6477, -36830]);
    Ok(())
}

#[test]
fn halo_tg111_e001j24rl() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding_unit(
        &items,
        &file,
        "XFMR_HALO_TG111-E001J24RL",
        1,
        &[
            ("2", "A1+", -4, -2),
            ("1", "ACT1", -4, -4),
            ("3", "A1-", -4, -6),
            ("5", "A2+", -4, -10),
            ("4", "ACT2", -4, -12),
            ("6", "A2-", -4, -14),
            ("8", "A3+", -4, -18),
            ("7", "ACT3", -4, -20),
            ("9", "A3-", -4, -22),
            ("11", "A4+", -4, -26),
            ("10", "ACT4", -4, -28),
            ("12", "A4-", -4, -30),
            ("23", "B1+", 16, -2),
            ("24", "BCT1", 16, -4),
            ("22", "B1-", 16, -6),
            ("20", "B2+", 16, -10),
            ("21", "BCT2", 16, -12),
            ("19", "B2-", 16, -14),
            ("17", "B3+", 16, -18),
            ("18", "BCT3", 16, -20),
            ("16", "B3-", 16, -22),
            ("14", "B4+", 16, -26),
            ("15", "BCT4", 16, -28),
            ("13", "B4-", 16, -30),
        ],
    )?;
    check_marks(&standard, 16, [1397, -3175], [12827, -36830]);
    check_marks(&iec, 16, [1270, -3175], [12827, -36830]);
    Ok(())
}

#[test]
fn pulse_h1260nl() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding_unit(
        &items,
        &file,
        "XFMR_PULSE_H1260NL",
        1,
        &[
            ("1", "TD+", -4, -2),
            ("2", "TDCT", -4, -4),
            ("3", "TD-", -4, -6),
            ("4", "NC", -4, -8),
            ("5", "NC", -4, -10),
            ("6", "RD+", -4, -12),
            ("7", "RDCT", -4, -14),
            ("8", "RD-", -4, -16),
            ("16", "TX+", 28, -2),
            ("15", "TXCT", 28, -4),
            ("14", "TX-", 28, -6),
            ("13", "NC", 28, -8),
            ("12", "NC", 28, -10),
            ("11", "RX+", 28, -12),
            ("10", "RXCT", 28, -14),
            ("9", "RX-", 28, -16),
        ],
    )?;
    check_marks(&standard, 12, [9017, -3175], [14097, -19050]);
    check_marks(&iec, 12, [8890, -3175], [14097, -19050]);
    Ok(())
}

#[test]
fn pulse_h5007nl() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding_unit(
        &items,
        &file,
        "XFMR_PULSE_H5007NL",
        1,
        &[
            ("2", "TD1+", -4, -2),
            ("1", "TCT1", -4, -4),
            ("3", "TD1-", -4, -6),
            ("5", "TD2+", -4, -10),
            ("4", "TCT2", -4, -12),
            ("6", "TD2-", -4, -14),
            ("8", "TD3+", -4, -18),
            ("7", "TCT3", -4, -20),
            ("9", "TD3-", -4, -22),
            ("11", "TD4+", -4, -26),
            ("10", "TCT4", -4, -28),
            ("12", "TD4-", -4, -30),
            ("23", "MX1+", 28, -2),
            ("24", "MCT1", 28, -4),
            ("22", "MX1-", 28, -6),
            ("20", "MX2+", 28, -10),
            ("21", "MCT2", 28, -12),
            ("19", "MX2-", 28, -14),
            ("17", "MX3+", 28, -18),
            ("18", "MCT3", 28, -20),
            ("16", "MX3-", 28, -22),
            ("14", "MX4+", 28, -26),
            ("15", "MCT4", 28, -28),
            ("13", "MX4-", 28, -30),
        ],
    )?;
    check_marks(&standard, 48, [13335, -3810], [22860, -38100]);
    check_marks(&iec, 48, [13335, -3810], [22860, -38100]);
    Ok(())
}

#[test]
fn pulse_hx5020fnl() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding_unit(
        &items,
        &file,
        "XFMR_PULSE_HX5020FNL",
        1,
        &[
            ("1", "TD1+", -4, -2),
            ("2", "TCT1", -4, -4),
            ("3", "TD1-", -4, -6),
            ("4", "TD2+", -4, -10),
            ("5", "TCT2", -4, -12),
            ("6", "TD2-", -4, -14),
            ("7", "TD3+", -4, -18),
            ("8", "TCT3", -4, -20),
            ("9", "TD3-", -4, -22),
            ("10", "TD4+", -4, -26),
            ("11", "TCT4", -4, -28),
            ("12", "TD4-", -4, -30),
            ("14", "TD5+", -4, -34),
            ("15", "TCT5", -4, -36),
            ("16", "TD5-", -4, -38),
            ("17", "TD6+", -4, -42),
            ("18", "TCT6", -4, -44),
            ("19", "TD6-", -4, -46),
            ("20", "TD7+", -4, -50),
            ("21", "TCT7", -4, -52),
            ("22", "TD7-", -4, -54),
            ("23", "TD8+", -4, -58),
            ("24", "TCT8", -4, -60),
            ("25", "TD8-", -4, -62),
            ("48", "MX1+", 28, -2),
            ("49", "MCT1", 28, -4),
            ("50", "MX1-", 28, -6),
            ("47", "MX2+", 28, -10),
            ("46", "MCT2", 28, -12),
            ("45", "MX2-", 28, -14),
            ("42", "MX3+", 28, -18),
            ("43", "MCT3", 28, -20),
            ("44", "MX3-", 28, -22),
            ("41", "MX4+", 28, -26),
            ("40", "MCT4", 28, -28),
            ("39", "MX4-", 28, -30),
            ("35", "MX5+", 28, -34),
            ("36", "MCT5", 28, -36),
            ("37", "MX5-", 28, -38),
            ("34", "MX6+", 28, -42),
            ("33", "MCT6", 28, -44),
            ("32", "MX6-", 28, -46),
            ("29", "MX7+", 28, -50),
            ("30", "MCT7", 28, -52),
            ("31", "MX7-", 28, -54),
            ("28", "MX8+", 28, -58),
            ("27", "MCT8", 28, -60),
            ("26", "MX8-", 28, -62),
            ("13", "NC", -4, -66),
            ("38", "NC", 28, -66),
        ],
    )?;
    check_marks(&standard, 64, [14605, -3810], [12700, -76200]);
    check_marks(&iec, 64, [14605, -3810], [12700, -76200]);
    Ok(())
}

#[test]
fn pulse_hx5020fnl_a_unit_1() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding_unit(
        &items,
        &file,
        "XFMR_PULSE_HX5020FNL_a",
        1,
        &[
            ("1", "TD1+", -10, -2),
            ("2", "TCT1", -10, -4),
            ("3", "TD1-", -10, -6),
            ("48", "MX1+", 22, -2),
            ("49", "MCT1", 22, -4),
            ("50", "MX1-", 22, -6),
            ("13", "NC", -10, -10),
            ("38", "NC", 22, -10),
        ],
    )?;
    check_marks(&standard, 8, [6985, -3810], [5080, -5080]);
    check_marks(&iec, 8, [6985, -3810], [5080, -5080]);
    Ok(())
}

#[test]
fn pulse_hx5020fnl_a_unit_2() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding_unit(
        &items,
        &file,
        "XFMR_PULSE_HX5020FNL_a",
        2,
        &[
            ("4", "TD2+", -4, -2),
            ("5", "TCT2", -4, -4),
            ("6", "TD2-", -4, -6),
            ("47", "MX2+", 28, -2),
            ("46", "MCT2", 28, -4),
            ("45", "MX2-", 28, -6),
        ],
    )?;
    check_marks(&standard, 8, [14605, -3810], [12700, -5080]);
    check_marks(&iec, 8, [14605, -3810], [12700, -5080]);
    Ok(())
}

#[test]
fn pulse_hx5020fnl_a_unit_3() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding_unit(
        &items,
        &file,
        "XFMR_PULSE_HX5020FNL_a",
        3,
        &[
            ("7", "TD3+", -4, -2),
            ("8", "TCT3", -4, -4),
            ("9", "TD3-", -4, -6),
            ("42", "MX3+", 28, -2),
            ("43", "MCT3", 28, -4),
            ("44", "MX3-", 28, -6),
        ],
    )?;
    check_marks(&standard, 8, [14605, -3810], [12700, -5080]);
    check_marks(&iec, 8, [14605, -3810], [12700, -5080]);
    Ok(())
}

#[test]
fn pulse_hx5020fnl_a_unit_4() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding_unit(
        &items,
        &file,
        "XFMR_PULSE_HX5020FNL_a",
        4,
        &[
            ("10", "TD4+", -4, -2),
            ("11", "TCT4", -4, -4),
            ("12", "TD4-", -4, -6),
            ("41", "MX4+", 28, -2),
            ("40", "MCT4", 28, -4),
            ("39", "MX4-", 28, -6),
        ],
    )?;
    check_marks(&standard, 8, [14605, -3810], [12700, -5080]);
    check_marks(&iec, 8, [14605, -3810], [12700, -5080]);
    Ok(())
}

#[test]
fn pulse_hx5020fnl_a_unit_5() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding_unit(
        &items,
        &file,
        "XFMR_PULSE_HX5020FNL_a",
        5,
        &[
            ("14", "TD5+", -4, -2),
            ("15", "TCT5", -4, -4),
            ("16", "TD5-", -4, -6),
            ("35", "MX5+", 28, -2),
            ("36", "MCT5", 28, -4),
            ("37", "MX5-", 28, -6),
        ],
    )?;
    check_marks(&standard, 8, [14605, -3810], [12700, -5080]);
    check_marks(&iec, 8, [14605, -3810], [12700, -5080]);
    Ok(())
}

#[test]
fn pulse_hx5020fnl_a_unit_6() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding_unit(
        &items,
        &file,
        "XFMR_PULSE_HX5020FNL_a",
        6,
        &[
            ("17", "TD6+", -4, -2),
            ("18", "TCT6", -4, -4),
            ("19", "TD6-", -4, -6),
            ("34", "MX6+", 28, -2),
            ("33", "MCT6", 28, -4),
            ("32", "MX6-", 28, -6),
        ],
    )?;
    check_marks(&standard, 8, [14605, -3810], [12700, -5080]);
    check_marks(&iec, 8, [14605, -3810], [12700, -5080]);
    Ok(())
}

#[test]
fn pulse_hx5020fnl_a_unit_7() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding_unit(
        &items,
        &file,
        "XFMR_PULSE_HX5020FNL_a",
        7,
        &[
            ("20", "TD7+", -4, -2),
            ("21", "TCT7", -4, -4),
            ("22", "TD7-", -4, -6),
            ("29", "MX7+", 28, -2),
            ("30", "MCT7", 28, -4),
            ("31", "MX7-", 28, -6),
        ],
    )?;
    check_marks(&standard, 8, [14605, -3810], [12700, -5080]);
    check_marks(&iec, 8, [14605, -3810], [12700, -5080]);
    Ok(())
}

#[test]
fn pulse_hx5020fnl_a_unit_8() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding_unit(
        &items,
        &file,
        "XFMR_PULSE_HX5020FNL_a",
        8,
        &[
            ("23", "TD8+", -4, -2),
            ("24", "TCT8", -4, -4),
            ("25", "TD8-", -4, -6),
            ("28", "MX8+", 28, -2),
            ("27", "MCT8", 28, -4),
            ("26", "MX8-", 28, -6),
        ],
    )?;
    check_marks(&standard, 8, [14605, -3810], [12700, -5080]);
    check_marks(&iec, 8, [14605, -3810], [12700, -5080]);
    Ok(())
}

#[test]
fn wurth_7490100111a() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding_unit(
        &items,
        &file,
        "XFMR_WURTH_7490100111A",
        1,
        &[
            ("1", "TD+", -4, -2),
            ("2", "CTD", -4, -4),
            ("3", "TD-", -4, -6),
            ("4", "NC", -4, -8),
            ("5", "NC", -4, -10),
            ("6", "RD+", -4, -12),
            ("7", "CRD", -4, -14),
            ("8", "RD-", -4, -16),
            ("16", "TX+", 28, -2),
            ("15", "CTX", 28, -4),
            ("14", "TX-", 28, -6),
            ("13", "NC", 28, -8),
            ("12", "NC", 28, -10),
            ("11", "RX+", 28, -12),
            ("10", "CRX", 28, -14),
            ("9", "RX-", 28, -16),
        ],
    )?;
    check_marks(&standard, 12, [9017, -3175], [14097, -19050]);
    check_marks(&iec, 12, [7874, -3175], [14605, -19050]);
    Ok(())
}

#[test]
fn wurth_749010013() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding_unit(
        &items,
        &file,
        "XFMR_WURTH_749010013",
        1,
        &[
            ("1", "TD+", -4, -2),
            ("2", "CTD", -4, -4),
            ("3", "TD-", -4, -6),
            ("4", "NC", -4, -8),
            ("5", "NC", -4, -10),
            ("6", "RD+", -4, -12),
            ("7", "CRD", -4, -14),
            ("8", "RD-", -4, -16),
            ("16", "TX+", 28, -2),
            ("15", "CTX", 28, -4),
            ("14", "TX-", 28, -6),
            ("13", "NC", 28, -8),
            ("12", "NC", 28, -10),
            ("11", "RX+", 28, -12),
            ("10", "CRX", 28, -14),
            ("9", "RX-", 28, -16),
        ],
    )?;
    check_marks(&standard, 12, [9017, -3175], [14097, -19050]);
    check_marks(&iec, 12, [7874, -3175], [14605, -19050]);
    Ok(())
}

#[test]
fn wurth_749014012() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding_unit(
        &items,
        &file,
        "XFMR_WURTH_749014012",
        1,
        &[
            ("1", "RD+", -4, -2),
            ("2", "CRD", -4, -4),
            ("3", "RD-", -4, -6),
            ("4", "NC", -4, -8),
            ("5", "NC", -4, -10),
            ("6", "TD+", -4, -12),
            ("7", "CTD", -4, -14),
            ("8", "TD-", -4, -16),
            ("16", "RX+", 28, -2),
            ("15", "CRX", 28, -4),
            ("14", "RX-", 28, -6),
            ("13", "NC", 28, -8),
            ("12", "NC", 28, -10),
            ("11", "TX+", 28, -12),
            ("10", "CTX", 28, -14),
            ("9", "TX-", 28, -16),
        ],
    )?;
    check_marks(&standard, 12, [9017, -3175], [14097, -19050]);
    check_marks(&iec, 12, [7874, -3175], [14605, -19050]);
    Ok(())
}

#[test]
fn wurth_749020011a() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding_unit(
        &items,
        &file,
        "XFMR_WURTH_749020011A",
        1,
        &[
            ("2", "D1+", -4, -2),
            ("1", "CD1", -4, -4),
            ("3", "D1-", -4, -6),
            ("5", "D2+", -4, -10),
            ("4", "CD2", -4, -12),
            ("6", "D2-", -4, -14),
            ("8", "D3+", -4, -18),
            ("7", "CD3", -4, -20),
            ("9", "D3-", -4, -22),
            ("11", "D4+", -4, -26),
            ("10", "CD4", -4, -28),
            ("12", "D4-", -4, -30),
            ("23", "X1+", 30, -2),
            ("24", "CX1", 30, -4),
            ("22", "X1-", 30, -6),
            ("20", "X2+", 30, -10),
            ("21", "CX2", 30, -12),
            ("19", "X2-", 30, -14),
            ("17", "X3+", 30, -18),
            ("18", "CX3", 30, -20),
            ("16", "X3-", 30, -22),
            ("14", "X4+", 30, -26),
            ("15", "CX4", 30, -28),
            ("13", "X4-", 30, -30),
        ],
    )?;
    check_marks(&standard, 32, [9017, -3175], [14097, -36830]);
    check_marks(&iec, 32, [7874, -3175], [14605, -36830]);
    Ok(())
}
