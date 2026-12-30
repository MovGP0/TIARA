use super::Fixture;
use super::cern::library;
use super::cern_windings::{marks, winding};

#[test]
fn bias_chokes_keep_the_rf_end_and_exclude_unused_and_mounting_contacts() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("chokes.tsm");
    winding(
        &items,
        &file,
        "IND_MINI-CIRCUITS_ADCH-80",
        &[
            ("1", "NU", 0, 2),
            ("2", "RF+DC", 0, 0),
            ("3", "NU", 0, -2),
            ("4", "NU", 6, -2),
            ("5", "DC", 6, 0),
            ("6", "NU", 6, 2),
        ],
    )?;
    let (standard, iec) = winding(
        &items,
        &file,
        "Inductor 1Dot+2NC",
        &[
            ("1", "RF", 0, 0),
            ("2", "DC", 6, 0),
            ("3", "NC", 0, -2),
            ("4", "NC", 6, -2),
        ],
    )?;
    for view in [&standard, &iec] {
        marks(view, &[[1905, 1905]]);
    }
    Ok(())
}

#[test]
fn murata_balun_preserves_phase_and_a_wireable_unbalanced_return() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("balun.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_MURATA_DXW21BN7511SL07",
        &[
            ("1", "UB", -4, -2),
            ("2", "B1", 12, -2),
            ("3", "B2", 12, -6),
            ("4", "GND", -4, -6),
        ],
    )?;
    marks(&standard, &[[3048, -3810], [3048, -6350]]);
    marks(&iec, &[[2540, -3556], [2540, -6604]]);
    Ok(())
}
