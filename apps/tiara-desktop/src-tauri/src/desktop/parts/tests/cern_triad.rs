use super::Fixture;
use super::cern::library;
use super::cern_windings::{marks, winding};

#[test]
fn triad_sensors_distinguish_contacted_primaries_and_threaded_conductors() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("triad.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_TRIAD_CSE185L",
        &[
            ("2", "PDOT", -4, -2),
            ("3", "P", -4, -6),
            ("1", "NC", -4, -10),
            ("4", "NC", -4, -12),
            ("8", "SDOT", 10, -2),
            ("5", "S", 10, -6),
            ("7", "NC", 10, -10),
            ("6", "NC", 10, -12),
        ],
    )?;
    marks(&standard, &[[1778, -1778], [5842, -1778]]);
    marks(&iec, &[[953, -1524], [6667, -1524]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_TRIAD_CSE186L",
        &[
            ("A1", "1A", -4, -2),
            ("A2", "2A", -4, -6),
            ("6", "NC", -4, -10),
            ("8", "SDOT", 10, -2),
            ("5", "S", 10, -6),
            ("7", "NC", 10, -10),
        ],
    )?;
    marks(&standard, &[[1778, -1778], [5842, -1778]]);
    marks(&iec, &[[953, -1524], [6667, -1524]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_TRIAD_CST-1005",
        &[
            ("1", "S1", 10, -2),
            ("3", "NC", 10, -4),
            ("2", "S2", 10, -6),
        ],
    )?;
    marks(&standard, &[[1524, -1778], [5842, -1778]]);
    marks(&iec, &[[3048, -889], [4826, -1778]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_TRIAD_CST-1010",
        &[
            ("1", "S1", 10, -2),
            ("3", "NC", 10, -4),
            ("2", "S2", 10, -6),
        ],
    )?;
    marks(&standard, &[[1524, -1778], [5842, -1778]]);
    marks(&iec, &[[3048, -889], [4826, -1778]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_TRIAD_CST206-1A",
        &[("1", "S1", 10, -2), ("2", "S2", 10, -6)],
    )?;
    marks(&standard, &[[1905, -1778], [5334, -1778]]);
    marks(&iec, &[[3048, -889], [4826, -1778]]);
    Ok(())
}

#[test]
fn triad_split_bobbin_and_audio_transformers_keep_taps_and_independent_windings()
-> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("triad.tsm");
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_TRIAD_FS48-750-C2",
        &[
            ("1", "PRI1_DOT", -4, -2),
            ("2", "PRI1", -4, -6),
            ("3", "PRI2_DOT", -4, -10),
            ("4", "PRI2", -4, -14),
            ("5", "SEC1_DOT", 16, -2),
            ("6", "SEC1", 16, -6),
            ("7", "SEC2_DOT", 16, -10),
            ("8", "SEC2", 16, -14),
        ],
    )?;
    marks(
        &standard,
        &[
            [3175, -2540],
            [3175, -12700],
            [12065, -2540],
            [12065, -12700],
        ],
    );
    marks(
        &iec,
        &[
            [4445, -3429],
            [4445, -13589],
            [10795, -3429],
            [10795, -13589],
        ],
    );
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_TRIAD_SP-21",
        &[
            ("1", "PRI_DOT", -4, -4),
            ("2", "PRI_CT", -4, -8),
            ("3", "PRI", -4, -12),
            ("4", "SEC_DOT", 12, -2),
            ("5", "SEC_CT", 12, -8),
            ("6", "SEC", 12, -14),
        ],
    )?;
    marks(&standard, &[[4445, -5080], [5715, -2540]]);
    marks(&iec, &[[2540, -4191], [7620, -4191]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_TRIAD_TY-141P",
        &[
            ("1", "PRI_DOT", -4, -2),
            ("2", "PRI_CT", -4, -4),
            ("3", "PRI", -4, -6),
            ("4", "SEC_DOT", 10, -2),
            ("5", "SEC_CT", 10, -4),
            ("6", "SEC", 10, -6),
        ],
    )?;
    marks(&standard, &[[1524, -1778], [5842, -1778]]);
    marks(&iec, &[[1143, -1651], [6477, -1651]]);
    let (standard, iec) = winding(
        &items,
        &file,
        "XFMR_TRIAD_TY-250P",
        &[
            ("4", "PRI_DOT", -4, -4),
            ("3", "PRI_CT", -4, -8),
            ("2", "PRI", -4, -12),
            ("1", "NC", -4, -14),
            ("5", "SEC1_DOT", 10, -2),
            ("7", "SEC1", 10, -6),
            ("6", "SEC2_DOT", 10, -10),
            ("8", "SEC2", 10, -14),
        ],
    )?;
    marks(&standard, &[[1524, -4318], [5842, -1778], [5842, -11938]]);
    marks(&iec, &[[1143, -4191], [6477, -1651], [6477, -11811]]);
    Ok(())
}
