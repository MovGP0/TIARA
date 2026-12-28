use super::*;

const SMD: &str = "Package_TO_SOT_SMD";
const THT: &str = "Package_TO_SOT_THT";

// Include lookalikes with the wrong body width, lead count or pitch.
const CANDIDATES: [&str; 14] = [
    "SOT-23",
    "SOT-23_Handsoldering",
    "SOT-23W",
    "SOT-23-5",
    "TSOT-23-5",
    "SOT-23-3",
    "TSOT-23",
    "SOT-89-3",
    "SOT-89-3_Handsoldering",
    "SOT-89-5",
    "TO-92",
    "TO-92-2",
    "TO-92_Inline",
    "TO-92_Inline_Wide",
];

// (symbols, default footprint, optional hand-soldering variant)
const GROUPS: [(&[&str], &str, Option<&str>); 4] = [
    (
        &[
            "AP2127N-1.0",
            "AP2127N-1.2",
            "AP2127N-1.5",
            "AP2127N-1.8",
            "AP2127N-2.5",
            "AP2127N-2.8",
            "AP2127N-3.0",
            "AP2127N-3.3",
            "AP7384-28SA",
            "AP7384-33SA",
            "AP7384-50SA",
            "AP7384-70SA",
        ],
        "SOT-23",
        Some("SOT-23_Handsoldering"),
    ),
    (
        &["AP7384-28V", "AP7384-33V", "AP7384-50V", "AP7384-70V"],
        "TO-92_Inline_Wide",
        None,
    ),
    (&["AP2127N3-1.2", "AP2127N3-1.5"], "SOT-23-3", None),
    (
        &["AP2127R-3.3", "MCP1703Ax-330xxMB"],
        "SOT-89-3",
        Some("SOT-89-3_Handsoldering"),
    ),
];

fn library_of(footprint: &str) -> &'static str {
    if footprint.starts_with("TO-92") {
        THT
    } else {
        SMD
    }
}

#[test]
fn regulator_footprints_and_filters_follow_their_packages() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    for (names, default, alternative) in GROUPS {
        let library = library_of(default);
        for &name in names {
            let mut matches = items.iter().filter(|item| item.name == name);
            let item = matches.next().ok_or_else(|| format!("{name} is missing"))?;
            assert!(matches.next().is_none(), "{name} appears twice");
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(format!("{name} is not a symbol"));
            };
            assert_eq!(symbol.field("Value"), name, "{name}");
            let description = symbol.field("Description");
            if description.to_ascii_lowercase().contains("shutdown") {
                return Err(format!("{name} mentions shutdown: {description}"));
            }
            assert_eq!(
                symbol.field("Footprint"),
                format!("{library}:{default}"),
                "{name}"
            );
            let filters = FootprintFilters::parse(symbol.field("ki_fp_filters"))
                .map_err(|why| format!("{name}: {why}"))?;
            for candidate in CANDIDATES {
                let accepted = candidate == default || alternative == Some(candidate);
                let candidate_library = library_of(candidate);
                assert_eq!(
                    filters.matches(candidate_library, candidate),
                    accepted,
                    "{name}: {candidate_library}:{candidate}"
                );
            }
        }
    }
    Ok(())
}
