use super::*;
use std::collections::BTreeMap;

// Microchip DS20001826F (MCP1700) pp1,11,13,18 and DS20005122B (MCP1703A) pp1,3,11,18,29.
const LIBRARY: &str = "Package_TO_SOT_SMD";
const MCP1700_SHEET: &str =
    "https://ww1.microchip.com/downloads/en/DeviceDoc/MCP1700-Data-Sheet-20001826F.pdf";
const MCP1703A_SHEET: &str = "https://ww1.microchip.com/downloads/en/DeviceDoc/20005122B.pdf";
const MCP1700_CODES: [u32; 7] = [120, 180, 250, 280, 300, 330, 500];
const MCP1703A_CODES: [u32; 9] = [120, 150, 180, 250, 280, 300, 330, 400, 500];
const CANDIDATES: [&str; 13] = [
    "SOT-23",
    "SOT-23_Handsoldering",
    "SOT-23-3",
    "SOT-23-5",
    "SOT-23W",
    "SOT-89-3",
    "SOT-89-3_Handsoldering",
    "SOT-89-5",
    "SOT-223",
    "SOT-223-3_TabPin2",
    "SOT-223-5",
    "SOT-223-6_TabPin3",
    "TO-92",
];

fn check_description(
    name: &str,
    family: &str,
    code: u32,
    package: &str,
    description: &str,
) -> Result<(), String> {
    let voltage = format!("{}.{}V", code / 100, (code / 10) % 10);
    let low = code < 250;
    let (rated, other) = if low {
        ("200mA", "250mA")
    } else {
        ("250mA", "200mA")
    };
    let modern = (family == "MCP1703A" && package == "TT").then(|| format!("MCP1703Ax-{code}xxCB"));
    let package_text = match package {
        "TT" | "CB" if family == "MCP1703A" => "SOT-23A",
        "TT" => "SOT-23",
        "MB" => "SOT-89",
        _ => "SOT-223",
    };
    let mut required = vec![voltage.as_str(), package_text, rated];
    let mut forbidden = vec!["Quiscent", other];
    if family == "MCP1703A" {
        required.push("16V");
        if low {
            required.push("Vin>=3.45V");
        }
    } else {
        required.push("Quiescent");
        forbidden.push("SOT-23A");
    }
    match &modern {
        Some(full) => required.push(full.as_str()),
        None if package != "CB" => forbidden.push("CB"),
        None => {}
    }
    if let Some(missing) = required.iter().find(|text| !description.contains(*text)) {
        return Err(format!("{name}: '{description}' lacks {missing}"));
    }
    if let Some(stale) = forbidden.iter().find(|text| description.contains(*text)) {
        return Err(format!("{name}: '{description}' contains {stale}"));
    }
    Ok(())
}

#[test]
fn mcp1700_and_mcp1703a_regulators_follow_the_datasheets() -> Result<(), String> {
    const NARROW: &[&str] = &["SOT-23", "SOT-23_Handsoldering"];
    const WIDE: &[&str] = &["SOT-23-3"];
    const SOT89: &[&str] = &["SOT-89-3", "SOT-89-3_Handsoldering"];
    const SOT223: &[&str] = &["SOT-223-3_TabPin2"];
    const SOT23_PINS: [&str; 3] = ["GND", "VO", "VI"];
    const SOT89_PINS: [&str; 3] = ["GND", "VI", "VO"];

    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;

    let mut layouts = BTreeMap::new();
    let mut checked = 0;

    for (family, package, accepted, labels) in [
        ("MCP1700", "TT", NARROW, SOT23_PINS),
        ("MCP1700", "MB", SOT89, SOT89_PINS),
        ("MCP1703A", "DB", SOT223, ["VI", "GND", "VO"]),
        ("MCP1703A", "MB", SOT89, SOT89_PINS),
        ("MCP1703A", "TT", WIDE, SOT23_PINS),
        ("MCP1703A", "CB", WIDE, SOT23_PINS),
    ] {
        let (sheet, codes) = if family == "MCP1700" {
            (MCP1700_SHEET, &MCP1700_CODES[..])
        } else {
            (MCP1703A_SHEET, &MCP1703A_CODES[..])
        };
        for &code in codes {
            let name = format!("{family}x-{code}xx{package}");
            // The MB base has a separate regression in ap_regulators.
            if name == "MCP1703Ax-330xxMB" {
                continue;
            }
            let mut found = items.iter().filter(|item| item.name == name);
            let item = found.next().ok_or_else(|| format!("{name} is missing"))?;
            if found.next().is_some() {
                return Err(format!("{name} repeats"));
            }
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(format!("{name} is not a symbol"));
            };

            assert_eq!(symbol.field("Reference"), "U", "{name}");
            assert_eq!(symbol.field("Value"), name, "{name}");
            assert_eq!(symbol.field("Datasheet"), sheet, "{name}");
            check_description(&name, family, code, package, symbol.field("Description"))?;
            assert_eq!(
                symbol.field("Footprint"),
                format!("{LIBRARY}:{}", accepted[0]),
                "{name}"
            );
            let filters = FootprintFilters::parse(symbol.field("ki_fp_filters"))
                .map_err(|why| format!("{name}: {why}"))?;
            for candidate in CANDIDATES {
                assert_eq!(
                    filters.matches(LIBRARY, candidate),
                    accepted.contains(&candidate),
                    "{name} {candidate}"
                );
            }
            assert_eq!(symbol.pins.len(), labels.len(), "{name}");
            for (number, label) in (1_u32..).zip(labels) {
                let number = number.to_string();
                let pin = symbol
                    .pins
                    .iter()
                    .find(|pin| pin.number == number)
                    .ok_or_else(|| format!("{name} lacks pin {number}"))?;
                let role = if label == "VO" {
                    "power_out"
                } else {
                    "power_in"
                };
                if pin.name != label || pin.electrical != role {
                    return Err(format!("{name} pin {number} should be {label} {role}"));
                }
            }
            placement(item, 1, 1)?;

            if family == "MCP1703A" && matches!(package, "TT" | "CB") {
                layouts.insert((code, package), &symbol.pins);
            }
            checked += 1;
        }
    }
    for code in MCP1703A_CODES {
        assert_eq!(
            layouts.get(&(code, "TT")),
            layouts.get(&(code, "CB")),
            "{code}"
        );
    }
    assert_eq!(checked, 49);
    Ok(())
}
