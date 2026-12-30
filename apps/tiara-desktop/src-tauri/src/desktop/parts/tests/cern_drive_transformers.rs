use super::Fixture;
use super::cern::library;
use super::cern_windings::{marks, winding};

#[test]
fn it_pulse_parts_distinguish_reversed_polarity_and_the_unused_lead() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_SCHAFFNER_IT243",
        &[
            ("5", "PRI_DOT", -4, -4),
            ("6", "PRI", -4, -8),
            ("1", "SEC1_DOT", 16, -2),
            ("3", "SEC2_DOT", 16, -4),
            ("4", "SEC2", 16, -8),
            ("2", "SEC1", 16, -10),
        ],
    )?;
    marks(&standard, &[[3810, -5080], [8890, -5080], [11430, -5080]]);
    marks(&iec, &[[5334, -4191], [9271, -4191], [11811, -4191]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_SCHAFFNER_IT248",
        &[
            ("3", "PRI_DOT", -4, -2),
            ("4", "PRI", -4, -6),
            ("1", "SEC", 10, -2),
            ("2", "SEC_DOT", 10, -6),
        ],
    )?;
    marks(&standard, &[[3175, -2540], [4445, -7620]]);
    marks(&iec, &[[1016, -1651], [6604, -8509]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_SCHAFFNER_IT313",
        &[
            ("3", "PRI_DOT", -4, -4),
            ("4", "PRI", -4, -8),
            ("1", "SEC1_DOT", 16, -2),
            ("5", "SEC2_DOT", 16, -4),
            ("6", "SEC2", 16, -8),
            ("2", "SEC1", 16, -10),
        ],
    )?;
    marks(&standard, &[[3810, -5080], [8890, -5080], [11430, -5080]]);
    marks(&iec, &[[5334, -4191], [9271, -4191], [11811, -4191]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_SCHAFFNER_IT370",
        &[
            ("1", "PRI_DOT", -4, -2),
            ("3", "NC", -4, -6),
            ("5", "PRI", -4, -10),
            ("10", "SEC_DOT", 10, -2),
            ("6", "SEC", 10, -10),
        ],
    )?;
    marks(&standard, &[[3175, -5080], [4445, -5080]]);
    marks(&iec, &[[1016, -4191], [6604, -4191]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_SCHURTER_IT_35-3",
        &[
            ("1", "PRI_DOT", -4, -2),
            ("2", "PRI", -4, -6),
            ("5", "SEC_DOT", 10, -2),
            ("4", "SEC", 10, -6),
        ],
    )?;
    marks(&standard, &[[3175, -2540], [4445, -2540]]);
    marks(&iec, &[[1016, -1651], [6604, -1651]]);
    Ok(())
}

#[test]
fn vac_drive_parts_keep_distinct_returns_and_dummy_leads() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_VAC_T60403-D4615-X054",
        &[
            ("1", "N1_DOT", -4, -6),
            ("4", "N1", -4, -10),
            ("8", "N2_DOT", 14, -2),
            ("7", "N2", 14, -6),
            ("10", "N3_DOT", 14, -10),
            ("9", "N3", 14, -14),
        ],
    )?;
    marks(&standard, &[[4572, -7620], [8128, -2540], [8128, -12700]]);
    marks(&iec, &[[5080, -7620], [7620, -2540], [7620, -12700]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_VAC_T60403-F5046-X100",
        &[
            ("2", "N1_DOT", -4, -6),
            ("5", "N1", -4, -10),
            ("8", "N2_DOT", 14, -2),
            ("7", "N2", 14, -6),
            ("12", "N3_DOT", 14, -10),
            ("11", "N3", 14, -14),
            ("1", "NC", -4, -2),
            ("6", "NC", -4, -14),
        ],
    )?;
    marks(&standard, &[[4572, -7620], [8128, -2540], [8128, -12700]]);
    marks(&iec, &[[5080, -7620], [7620, -2540], [7620, -12700]]);
    Ok(())
}

#[test]
fn vigortronix_keeps_the_audio_screen_and_unpopulated_mains_positions_separate()
-> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformers.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_VIGORTRONIX_VTX A",
        &[
            ("A1", "PRI2_DOT", -4, -2),
            ("A2", "PRI1_DOT", -4, -6),
            ("A3", "PRI2", -4, -8),
            ("A4", "PRI1", -4, -12),
            ("B4", "SEC2_DOT", 14, -2),
            ("B3", "SEC1_DOT", 14, -6),
            ("B2", "SEC2", 14, -8),
            ("B1", "SEC1", 14, -12),
            ("SCR", "Screen", 14, -14),
        ],
    )?;
    marks(
        &standard,
        &[[4699, -2413], [4699, -10033], [8001, -2413], [8001, -10033]],
    );
    marks(
        &iec,
        &[[4572, -1651], [4572, -9271], [8128, -1651], [8128, -9271]],
    );
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_VIGORTRONIX_VTX-111-004",
        &[
            ("1", "PRI_DOT", -4, -2),
            ("6", "PRI", -4, -6),
            ("3", "SEC_DOT", 12, -2),
            ("4", "SEC", 12, -6),
        ],
    )?;
    marks(&standard, &[[3429, -2413], [6731, -2413]]);
    marks(&iec, &[[2540, -1651], [7620, -1651]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_VIGORTRONIX_VTX-111-010",
        &[
            ("1", "PRI_DOT", -4, -2),
            ("6", "PRI", -4, -6),
            ("3", "SEC_DOT", 12, -2),
            ("4", "SEC", 12, -6),
        ],
    )?;
    marks(&standard, &[[3429, -2413], [6731, -2413]]);
    marks(&iec, &[[2540, -1651], [7620, -1651]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_VIGORTRONIX_VTX-121-2035-1XX",
        &[
            ("1", "PRI", -4, -2),
            ("2", "NP", -4, -6),
            ("3", "NP", -4, -10),
            ("4", "PRI_DOT", -4, -14),
            ("8", "SEC1", 14, -2),
            ("7", "SEC1_DOT", 14, -6),
            ("6", "SEC2", 14, -10),
            ("5", "SEC2_DOT", 14, -14),
        ],
    )?;
    marks(&standard, &[[4699, -17907], [8001, -7747], [8001, -17907]]);
    marks(&iec, &[[2921, -18669], [9779, -8509], [9779, -18669]]);
    Ok(())
}
