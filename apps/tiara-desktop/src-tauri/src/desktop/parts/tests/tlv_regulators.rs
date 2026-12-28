use super::*;
use tiara_circuit::{library_symbol, schematic_document::Point};

const SOT: &str = "SOT";
const DSE: &str = "DSE";
const DRV: &str = "DRV";

// Correct footprints next to lookalikes with the wrong leads, body, pitch or pad.
const CANDIDATES: [(&str, &str); 12] = [
    ("Package_TO_SOT_SMD", "SOT-23-5"),
    ("Package_TO_SOT_SMD", "SOT-23-5_HandSoldering"),
    ("Package_TO_SOT_SMD", "TSOT-23-5"),
    ("Package_TO_SOT_SMD", "SOT-23-6"),
    ("Package_TO_SOT_SMD", "SOT-23-3"),
    ("Package_TO_SOT_SMD", "SOT-353_SC-70-5"),
    ("Package_SON", "WSON-6_1.5x1.5mm_P0.5mm"),
    ("Package_SON", "WSON-6-1EP_2x2mm_P0.65mm_EP1x1.6mm"),
    (
        "Package_SON",
        "WSON-6-1EP_2x2mm_P0.65mm_EP1x1.6mm_ThermalVias",
    ),
    ("Package_SON", "WSON-6-1EP_3x3mm_P0.95mm"),
    ("Package_SON", "WSON-8-1EP_2x2mm_P0.5mm_EP0.9x1.6mm"),
    ("Package_DFN_QFN", "DFN-6-1EP_2x2mm_P0.65mm_EP1x1.6mm"),
];

// The library spells these two outputs as whole volts ("3V").
const WHOLE_VOLTS: [&str; 2] = ["TLV70030_WSON6", "TLV70230_SOT23-5"];
// TLV755 SOT-23-5 codes whose description carries "Low IQ Small Size".
const LOW_IQ_755: [&str; 3] = ["09", "10", "12"];
// The decimal point follows the first voltage digit.
// 09 = 0.9 V, 185 = 1.85 V, 285 = 2.85 V, 475 = 4.75 V.
const TLV755_CODES: [&str; 11] = [
    "09", "10", "12", "15", "18", "19", "25", "28", "29", "30", "33",
];

struct Series {
    family: &'static str,
    sheet: &'static str,
    rating: &'static str,
    package: &'static str,
    suffix: &'static str,
    codes: &'static [&'static str],
}

const fn series(
    family: &'static str,
    sheet: &'static str,
    rating: &'static str,
    package: &'static str,
    suffix: &'static str,
    codes: &'static [&'static str],
) -> Series {
    Series {
        family,
        sheet,
        rating,
        package,
        suffix,
        codes,
    }
}

const SERIES: [Series; 11] = [
    series(
        "TLV700",
        "tlv700",
        "200mA",
        SOT,
        "_SOT23-5",
        &["12", "13", "15", "18", "19", "25", "30", "32", "33", "36"],
    ),
    series(
        "TLV700",
        "tlv700",
        "200mA",
        DSE,
        "_WSON6",
        &["12", "15", "18", "25", "28", "29", "30", "31", "33", "36"],
    ),
    series(
        "TLV702",
        "tlv702",
        "300mA",
        SOT,
        "_SOT23-5",
        &[
            "12", "15", "18", "25", "28", "30", "31", "33", "35", "37", "45", "475",
        ],
    ),
    series(
        "TLV702",
        "tlv702",
        "300mA",
        DSE,
        "_WSON6",
        &["25", "28", "29", "33", "36", "37"],
    ),
    series("TLV702", "tlv702", "300mA", DSE, "PDSE", &["42"]),
    series(
        "TLV712",
        "tlv712",
        "300mA",
        SOT,
        "_SOT23-5",
        &["09", "10", "11"],
    ),
    series(
        "TLV713",
        "tlv713p",
        "150mA",
        SOT,
        "PDBV",
        &[
            "10", "11", "12", "15", "185", "18", "25", "285", "28", "30", "33",
        ],
    ),
    series("TLV755", "tlv755p", "500mA", SOT, "PDBV", &TLV755_CODES),
    series("TLV755", "tlv755p", "500mA", DRV, "PDRV", &TLV755_CODES),
    series("TLV757", "tlv757p", "1A", SOT, "PDBV", &TLV755_CODES),
    series(
        "TLV757",
        "tlv757p",
        "1A",
        DRV,
        "PDRV",
        &[
            "09", "10", "12", "15", "18", "19", "25", "28", "30", "33", "40",
        ],
    ),
];

struct Expected {
    name: String,
    datasheet: String,
    description: String,
    keywords: String,
    package: &'static str,
}

fn expected_items() -> Vec<Expected> {
    SERIES
        .iter()
        .flat_map(|series| {
            series.codes.iter().map(move |&code| {
                let name = format!("{}{code}{}", series.family, series.suffix);
                let (whole, fraction) = code.split_at(1);
                let volts = if WHOLE_VOLTS.contains(&name.as_str()) {
                    whole.to_owned()
                } else {
                    format!("{whole}.{fraction}")
                };
                let low_iq = series.family == "TLV757"
                    || (series.family == "TLV755"
                        && series.package == SOT
                        && LOW_IQ_755.contains(&code));
                let title = if low_iq {
                    "Low IQ Small Size Low Dropout"
                } else {
                    "Low Dropout"
                };
                let outline = if series.package == SOT {
                    "SOT-23-5"
                } else {
                    "WSON6"
                };
                Expected {
                    description: format!(
                        "{} {title} Voltage Regulator, Fixed Output {volts}V, {outline}",
                        series.rating
                    ),
                    datasheet: format!("https://www.ti.com/lit/ds/symlink/{}.pdf", series.sheet),
                    keywords: format!("{} LDO Regulator Fixed Positive", series.rating),
                    package: series.package,
                    name,
                }
            })
        })
        .collect()
}

fn layout(package: &str) -> Result<(&'static str, &'static str), String> {
    match package {
        SOT => Ok(("Package_TO_SOT_SMD:SOT-23-5", "SOT?23?5*")),
        DSE => Ok((
            "Package_SON:WSON-6_1.5x1.5mm_P0.5mm",
            "WSON?6_1.5x1.5mm_P0.5mm",
        )),
        DRV => Ok((
            "Package_SON:WSON-6-1EP_2x2mm_P0.65mm_EP1x1.6mm",
            "WSON?6?1EP_2x2mm_P0.65mm_EP1x1.6mm*",
        )),
        other => Err(format!("unknown package {other}")),
    }
}

fn accepts(package: &str, candidate: &str) -> bool {
    match package {
        SOT => candidate.starts_with("SOT-23-5"),
        DSE => candidate == "WSON-6_1.5x1.5mm_P0.5mm",
        DRV => candidate.starts_with("WSON-6-1EP_2x2mm_P0.65mm_EP1x1.6mm"),
        _ => false,
    }
}

fn check_filters(filters: &FootprintFilters, want: &Expected) -> Result<(), String> {
    for (library, candidate) in CANDIDATES {
        let accepted = accepts(want.package, candidate);
        if filters.matches(library, candidate) != accepted {
            return Err(format!(
                "{}: {library}:{candidate} should be accepted={accepted}",
                want.name
            ));
        }
    }
    Ok(())
}

fn check_metadata(item: &Item, want: &Expected) -> Result<(), String> {
    let name = want.name.as_str();
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    let (footprint, filter) = layout(want.package)?;
    let fields = [
        ("Reference", "U"),
        ("Value", name),
        ("Footprint", footprint),
        ("Datasheet", want.datasheet.as_str()),
        ("Description", want.description.as_str()),
        ("ki_keywords", want.keywords.as_str()),
        ("ki_fp_filters", filter),
    ];
    for (field, value) in fields {
        let actual = symbol.field(field);
        if actual != value {
            return Err(format!("{name} {field}: {actual:?} != {value:?}"));
        }
    }
    let filters = FootprintFilters::parse(symbol.field("ki_fp_filters"))
        .map_err(|why| format!("{name}: {why}"))?;
    check_filters(&filters, want)
}

fn check_pins(item: &Item, package: &str) -> Result<(), String> {
    type Pin = (&'static str, &'static str, bool);
    const IN: Pin = ("IN", "power_in", false);
    const GND: Pin = ("GND", "power_in", false);
    const STACK: Pin = ("GND", "passive", true);
    const EN: Pin = ("EN", "input", false);
    const OUT: Pin = ("OUT", "power_out", false);
    const NC: Pin = ("NC", "no_connect", true);
    const SOT_PINS: [Pin; 5] = [IN, GND, EN, NC, OUT];
    const DSE_PINS: [Pin; 6] = [IN, GND, OUT, NC, NC, EN];
    const DRV_PINS: [Pin; 7] = [OUT, NC, GND, EN, NC, IN, STACK];
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{} is not a symbol", item.name));
    };
    let name = &item.name;
    let (labels, visible_pads): (&[Pin], [u32; 4]) = match package {
        SOT => (&SOT_PINS, [1, 2, 3, 5]),
        DSE => (&DSE_PINS, [1, 2, 3, 6]),
        DRV => (&DRV_PINS, [1, 3, 4, 6]),
        other => return Err(format!("{name}: unknown package {other:?}")),
    };
    if symbol.pins.len() != labels.len() {
        return Err(format!(
            "{name}: {} pins, expected {}",
            symbol.pins.len(),
            labels.len()
        ));
    }
    for (number, &(label, kind, hidden)) in (1_u32..).zip(labels) {
        let id = number.to_string();
        let mut found = symbol.pins.iter().filter(|pin| pin.number == id);
        let pin = found
            .next()
            .ok_or_else(|| format!("{name} missing pin {id}"))?;
        if found.next().is_some() {
            return Err(format!("{name}: pin {id} appears twice"));
        }
        if pin.name != label || pin.electrical != kind || pin.hidden != hidden {
            return Err(format!(
                "{name} pin {id}: {} {} hidden={}, expected {label} {kind} hidden={hidden}",
                pin.name, pin.electrical, pin.hidden
            ));
        }
    }
    let entry = placement(item, 1, 1)?;
    let mut editor = crate::Editor::default();
    let state = editor.place_model(&entry, Point::new(100, 100))?;
    let part = state.parts.first().ok_or("no part placed")?;
    let body = library_symbol::embedded(part).ok_or("lost symbol")?;
    let places = part.pin_places();
    let connected = visible_pads.len() + usize::from(package == DRV);
    if body.pins.len() != connected || places.len() != connected {
        return Err(format!(
            "{name} should place exactly {connected} connected pads"
        ));
    }
    let at = |number: u32| {
        let id = number.to_string();
        places
            .iter()
            .find(|(pad, _)| *pad == id)
            .map(|p| p.1)
            .ok_or_else(|| format!("{name} pad {id} not placed"))
    };
    let visible = visible_pads
        .into_iter()
        .map(&at)
        .collect::<Result<Vec<_>, _>>()?;
    for (index, point) in visible.iter().enumerate() {
        if visible[index + 1..].contains(point) {
            return Err(format!(
                "{name}: pad {} shares an endpoint",
                visible_pads[index]
            ));
        }
    }
    if package == DRV && at(7)? != at(3)? {
        return Err(format!("{name} exposed pad 7 must share GND pad 3"));
    }
    Ok(())
}

#[test]
fn tlv_regulators_keep_ratings_codes_and_package_filters() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    let expected = expected_items();
    assert_eq!(expected.len(), 97);
    let mut seen = std::collections::HashSet::new();
    for want in &expected {
        if !seen.insert(want.name.as_str()) {
            return Err(format!("{} is expected twice", want.name));
        }
        let mut matches = items.iter().filter(|item| item.name == want.name);
        let item = matches
            .next()
            .ok_or_else(|| format!("{} is missing", want.name))?;
        if matches.next().is_some() {
            return Err(format!("{} appears twice", want.name));
        }
        check_metadata(item, want)?;
        check_pins(item, want.package)?;
    }
    Ok(())
}
