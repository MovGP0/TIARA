use super::*;
use tiara_circuit::{device_catalogue::Entry, library_symbol, schematic_document::Point};

const THT: &str = "Package_TO_SOT_THT";
const SMD: &str = "Package_TO_SOT_SMD";
const SO: &str = "Package_SO";
const SOIC8: &str = "SOIC-8_3.9x4.9mm_P1.27mm";
const ST: &str = "https://www.st.com/resource/en/datasheet/l79l.pdf";
const TI_LM: &str = "https://www.ti.com/lit/ds/symlink/lm79l.pdf";
const TI_MC: &str = "https://www.ti.com/lit/ds/symlink/mc79l.pdf";
const MCP: &str =
    "https://ww1.microchip.com/downloads/en/DeviceDoc/MCP1700-Data-Sheet-20001826F.pdf";
const TO92_INLINE: &[&str] = &["TO-92_Inline", "TO-92_Inline_Wide"];
const SOT89: &[&str] = &["SOT-89-3", "SOT-89-3_Handsoldering"];
const SOIC: &[&str] = &[SOIC8];

// Lookalikes with the wrong lead form, lead count, body, pad or pin count.
const CANDIDATES: [(&str, &str); 14] = [
    (THT, "TO-92"),
    (THT, "TO-92-2"),
    (THT, "TO-92_Inline"),
    (THT, "TO-92_Inline_Wide"),
    (THT, "TO-92_Wide"),
    (SMD, "SOT-23"),
    (SMD, "SOT-89-3"),
    (SMD, "SOT-89-3_Handsoldering"),
    (SMD, "SOT-89-5"),
    (SO, SOIC8),
    (SO, "SOIC-8-1EP_3.9x4.9mm_P1.27mm_EP2.29x3mm"),
    (SO, "SOIC-8-N7_3.9x4.9mm_P1.27mm"),
    (SO, "SOIC-8_5.3x5.3mm_P1.27mm"),
    (SO, "SOIC-14_3.9x8.7mm_P1.27mm"),
];

// Pads 2, 3, 6 and 7 are internally connected. Pads 4 and 8 have no connection.
fn check_stack(entry: &Entry) -> Result<(), String> {
    let mut editor = crate::Editor::default();
    let state = editor.place_model(entry, Point::new(100, 100))?;
    let part = state.parts.first().ok_or("no part placed")?;
    let body = library_symbol::embedded(part).ok_or("lost symbol")?;
    let places = part.pin_places();
    let at = |number: &str| {
        places
            .iter()
            .find(|(id, _)| *id == number)
            .map(|p| p.1)
            .ok_or_else(|| format!("pad {number} not placed"))
    };
    let input = at("2")?;
    for number in ["3", "6", "7"] {
        assert_eq!(at(number)?, input, "IN pin {number}");
    }
    assert_eq!(body.pins.len(), 6);
    for number in ["4", "8"] {
        if body.pins.iter().any(|p| p.number == number) {
            return Err(format!("NC pin {number} kept in placed symbol"));
        }
        if places.iter().any(|(id, _)| *id == number) {
            return Err(format!("NC pin {number} has a wired endpoint"));
        }
    }
    let output = at("1")?;
    let ground = at("5")?;
    if output == input || ground == input || output == ground {
        return Err("OUT, IN and GND endpoints must be distinct".into());
    }
    Ok(())
}

fn check_pins(item: &Item, package: &str) -> Result<(), String> {
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(item.name.clone());
    };
    let labels: &[(&str, &str)] = if package == "SO8" {
        &[
            ("OUT", "power_out"),
            ("IN", "power_in"),
            ("IN", "passive"),
            ("NC", "no_connect"),
            ("GND", "power_in"),
            ("IN", "passive"),
            ("IN", "passive"),
            ("NC", "no_connect"),
        ]
    } else {
        &[("GND", "power_in"), ("VI", "power_in"), ("VO", "power_out")]
    };
    assert_eq!(symbol.pins.len(), labels.len(), "{}", item.name);
    for (number, &(label, kind)) in (1_u32..).zip(labels) {
        let id = number.to_string();
        let pin = symbol
            .pins
            .iter()
            .find(|pin| pin.number == id)
            .ok_or_else(|| format!("{} missing pin {id}", item.name))?;
        assert_eq!(
            (pin.name.as_str(), pin.electrical.as_str()),
            (label, kind),
            "{} pin {id}",
            item.name
        );
        assert_eq!(
            pin.hidden,
            matches!(kind, "passive" | "no_connect"),
            "{} pin {id}",
            item.name
        );
    }
    let entry = placement(item, 1, 1)?;
    if package == "SO8" {
        check_stack(&entry)?;
    }
    Ok(())
}

#[test]
fn negative_and_ldo_regulators_follow_package_datasheets() -> Result<(), String> {
    const ST_CODES: &[u32] = &[5, 8, 12, 15];
    const TI_CODES: &[u32] = &[5, 12, 15];
    const MCP_CODES: &[u32] = &[120, 180, 250, 280, 300, 330, 500];
    const STRAIGHT: &[&str] = &["TO-92_Inline"];
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    let mut checked = 0;
    for (family, package, codes, sheet, lib, accepted) in [
        ("L79L", "TO92", ST_CODES, ST, THT, TO92_INLINE),
        ("L79L", "SOT89", ST_CODES, ST, SMD, SOT89),
        ("L79L", "SO8", ST_CODES, ST, SO, SOIC),
        ("MC79L", "SO8", TI_CODES, TI_MC, SO, SOIC),
        ("LM79L", "TO92", TI_CODES, TI_LM, THT, TO92_INLINE),
        ("MCP1700", "TO", MCP_CODES, MCP, THT, STRAIGHT),
    ] {
        for &code in codes {
            let name = if sheet == MCP {
                format!("MCP1700x-{code}xxTO")
            } else {
                format!("{family}{code:02}_{package}")
            };
            let mut matches = items.iter().filter(|item| item.name == name);
            let item = matches.next().ok_or_else(|| format!("{name} is missing"))?;
            assert!(matches.next().is_none(), "{name} appears twice");
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(format!("{name} is not a symbol"));
            };
            assert_eq!(symbol.field("Reference"), "U", "{name}");
            assert_eq!(symbol.field("Value"), name, "{name}");

            check_pins(item, package)?;
            assert_eq!(
                symbol.field("Footprint"),
                format!("{lib}:{}", accepted[0]),
                "{name}"
            );
            assert_eq!(symbol.field("Datasheet"), sheet, "{name}");
            let desc = symbol.field("Description");
            if sheet == MCP {
                let current = if code < 250 { 200 } else { 250 };
                let volts = format!("{}.{}", code / 100, (code / 10) % 10);
                assert_eq!(
                    desc,
                    format!(
                        "{current}mA Low Quiescent Current LDO, {volts}V output, 2.3V to 6V input (allow for dropout), TO-92"
                    ),
                    "{name}"
                );
            } else {
                if sheet == TI_LM {
                    assert!(symbol.field("ki_keywords").contains("regulator"), "{name}");
                }
                let maximum = if sheet == TI_LM || code >= 10 { 35 } else { 30 };
                let body = match package {
                    "TO92" => "TO-92",
                    "SO8" => "SO-8",
                    "SOT89" => "SOT-89",
                    other => return Err(format!("unknown package {other}")),
                };
                assert_eq!(
                    desc,
                    format!(
                        "100mA negative linear regulator, fixed output -{code}V, absolute maximum input -{maximum}V, {body}"
                    ),
                    "{name}"
                );
            }
            let filters = FootprintFilters::parse(symbol.field("ki_fp_filters"))
                .map_err(|why| format!("{name}: {why}"))?;
            for (library, candidate) in CANDIDATES {
                assert_eq!(
                    filters.matches(library, candidate),
                    accepted.contains(&candidate),
                    "{name}: {library}:{candidate}"
                );
            }
        }

        checked += codes.len();
    }
    assert_eq!(checked, 25);
    Ok(())
}
