use super::*;

// APE8865-HF-3 pin diagrams on page 3, in ascending pin-number order.
fn terminals(package: &str) -> &'static [&'static str] {
    match package {
        "N" => &["GND", "VO", "VI"],
        "NL" => &["VO", "GND", "VI"],
        "NR" => &["VI", "VO", "GND"],
        "U4" => &["EN", "GND", "VOUT", "VIN"],
        "U5" | "Y5" => &["VIN", "GND", "~{SHDN}", "BP", "VOUT"],
        _ => &[],
    }
}

fn check_ape_filters(package: &str, pattern: &str, footprint: &str) -> Result<(), String> {
    const LIBRARY: &str = "Package_TO_SOT_SMD";
    const CANDIDATES: [&str; 16] = [
        "SC-70-8",
        "SOT-23-3",
        "SOT-23-5",
        "SOT-23-5_HandSoldering",
        "SOT-23-6",
        "SOT-23-6_Handsoldering",
        "SOT-23-8",
        "SOT-23-8_Handsoldering",
        "SOT-23",
        "SOT-23W",
        "SOT-23W_Handsoldering",
        "SOT-23_Handsoldering",
        "SOT-323_SC-70",
        "SOT-343_SC-70-4",
        "SOT-353_SC-70-5",
        "SOT-363_SC-70-6",
    ];
    let (expected, default): (&[&str], &str) = match package {
        "N" | "NL" | "NR" => (&["SOT-23", "SOT-23_Handsoldering"], "SOT-23"),
        "U4" => (&["SOT-343_SC-70-4"], "SOT-343_SC-70-4"),
        "U5" => (&["SOT-353_SC-70-5"], "SOT-353_SC-70-5"),
        "Y5" => (&["SOT-23-5", "SOT-23-5_HandSoldering"], "SOT-23-5"),
        other => return Err(format!("unknown APE8865 package {other}")),
    };
    if footprint.split_once(':') != Some((LIBRARY, default)) {
        return Err(format!(
            "{package}: footprint {footprint} is not {LIBRARY}:{default}"
        ));
    }
    let filters = FootprintFilters::parse(pattern).map_err(|why| why.to_string())?;
    for candidate in CANDIDATES {
        let wanted = expected.contains(&candidate);
        if filters.matches(LIBRARY, candidate) != wanted {
            return Err(format!(
                "{package}: filter '{pattern}' on {LIBRARY}:{candidate} should match = {wanted}"
            ));
        }
    }
    Ok(())
}

#[test]
fn ape8865_regulators_follow_the_datasheet_pinouts() -> Result<(), String> {
    const DATASHEET: &str =
        "https://www.tme.eu/Document/ced3461ed31ea70a3c416fb648e0cde7/APE8865-3.pdf";
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    let codes = std::iter::once(12_u32).chain(15..=33);
    let expected: std::collections::BTreeSet<_> = ["N", "NL", "NR", "U4", "U5", "Y5"]
        .into_iter()
        .flat_map(|package| codes.clone().map(move |code| (package, code)))
        .collect();
    let mut matched = std::collections::BTreeSet::new();
    for item in &items {
        let Some(rest) = item.name.strip_prefix("APE8865") else {
            continue;
        };
        let name = &item.name;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.clone());
        };
        let (package, code) = rest
            .strip_suffix("-HF-3")
            .and_then(|stem| stem.split_once('-'))
            .ok_or_else(|| format!("{name} lacks a voltage code"))?;
        let code: u32 = code.parse().map_err(|error| format!("{name}: {error}"))?;
        let labels = terminals(package);
        assert!(matched.insert((package, code)), "{name}");
        assert_eq!(symbol.field("Reference"), "U", "{name}");
        assert_eq!(symbol.field("Value"), name, "{name}");
        assert_eq!(symbol.field("Datasheet"), DATASHEET, "{name}");
        let voltage = format!("{}.{}V", code / 10, code % 10);
        let description = symbol.field("Description");
        assert!(
            description.contains("300mA") && description.contains(&voltage),
            "{name}: {description}"
        );
        check_ape_filters(
            package,
            symbol.field("ki_fp_filters"),
            symbol.field("Footprint"),
        )?;
        assert_eq!(symbol.pins.len(), labels.len(), "{name}");
        for (index, &label) in labels.iter().enumerate() {
            let number = (index + 1).to_string();
            let role = match label {
                "VIN" | "VI" | "GND" => "power_in",
                "VOUT" | "VO" => "power_out",
                "EN" | "~{SHDN}" => "input",
                "BP" => "passive",
                _ => return Err(format!("unknown label {label}")),
            };
            let pin = symbol
                .pins
                .iter()
                .find(|pin| pin.number == number)
                .ok_or_else(|| format!("{name} lacks pin {number}"))?;
            assert_eq!(pin.name, label, "{name} pin {number}");
            assert_eq!(pin.electrical, role, "{name} pin {number}");
        }
        placement(item, 1, 1)?;
    }
    assert_eq!(matched.len(), 120);
    assert_eq!(matched, expected);
    Ok(())
}
