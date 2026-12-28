use super::*;
use tiara_circuit::{library_symbol, schematic_document::Point};

const FOOTPRINT: &str = "Package_TO_SOT_SMD:SOT-23-5";
const FILTER: &str = "SOT?23?5*";
// The standard outline and its hand-solder variant next to lookalikes.
const CANDIDATES: [(&str, &str, bool); 9] = [
    ("Package_TO_SOT_SMD", "SOT-23-5", true),
    ("Package_TO_SOT_SMD", "SOT-23-5_HandSoldering", true),
    ("Package_TO_SOT_SMD", "TSOT-23-5", false),
    ("Package_TO_SOT_SMD", "TSOT-23-5_HandSoldering", false),
    ("Package_TO_SOT_SMD", "SOT-23-6", false),
    ("Package_TO_SOT_SMD", "SOT-23-3", false),
    ("Package_TO_SOT_SMD", "SOT-353_SC-70-5", false),
    ("Package_TO_SOT_SMD", "SC-74A-5_1.55x2.9mm_P0.95mm", false),
    ("Package_SON", "WSON-6_1.5x1.5mm_P0.5mm", false),
];

struct Case {
    name: String,
    sheet: &'static str,
    ma: u16,
    volts: Option<String>,
    fourth: &'static str,
    vin: bool,
}

#[derive(Clone, Copy)]
enum Style {
    Coded,
    Hundredths,
    Dotted,
}

struct Family {
    sheet: &'static str,
    ma: u16,
    name: (&'static str, &'static str, &'static str),
    pins: (&'static str, &'static str),
    vin: bool,
    style: Style,
}

const fn family(
    sheet: &'static str,
    ma: u16,
    name: (&'static str, &'static str, &'static str),
    pins: (&'static str, &'static str),
    vin: bool,
    style: Style,
) -> Family {
    Family {
        sheet,
        ma,
        name,
        pins,
        vin,
        style,
    }
}

macro_rules! ti {
    ($doc:literal) => {
        concat!("https://www.ti.com/lit/ds/symlink/", $doc, ".pdf")
    };
}

macro_rules! diodes {
    ($doc:literal) => {
        concat!("https://www.diodes.com/datasheet/download/", $doc, ".pdf")
    };
}

const MIC550: &str = "https://ww1.microchip.com/downloads/en/DeviceDoc/MIC550X.pdf";

const FAMILIES: &[Family] = &[
    family(
        ti!("tps730"),
        200,
        ("TPS730", "18 285", "DBV"),
        ("NR", "FB"),
        false,
        Style::Coded,
    ),
    family(
        ti!("tps731"),
        150,
        ("TPS731", "01 125 15 18 25 30 31 32 33 50", "DBV"),
        ("NR", "FB"),
        false,
        Style::Coded,
    ),
    family(
        ti!("tps736"),
        400,
        ("TPS736", "01 125 15 16 18 19 25 30 32 33 43", "DBV"),
        ("NR", "FB"),
        false,
        Style::Coded,
    ),
    family(
        ti!("tps79333-ep"),
        200,
        ("TPS793", "18 25 28 285 30 33 475", "-EP"),
        ("BP", "BP"),
        false,
        Style::Coded,
    ),
    family(
        ti!("tps782"),
        150,
        ("TPS782", "18 23 25 27 28 30 33 36", "DDC"),
        ("GND", "GND"),
        false,
        Style::Coded,
    ),
    family(
        ti!("tlv733p"),
        300,
        ("TLV733", "10 11 12 15 18 25 285 28 30 33", "PDBV"),
        ("NC", "NC"),
        false,
        Style::Coded,
    ),
    family(
        ti!("tlv758p"),
        500,
        ("TLV758", "01", "PDBV"),
        ("NC", "FB"),
        false,
        Style::Coded,
    ),
    family(
        ti!("tlv776"),
        600,
        ("TLV776", "01", "PDBV"),
        ("NC", "FB"),
        false,
        Style::Coded,
    ),
    family(
        ti!("lp5907"),
        250,
        (
            "LP5907MFX-",
            "1.2 1.5 1.8 2.5 2.8 2.85 2.9 3.0 3.1 3.2 3.3 4.5",
            "",
        ),
        ("NC", "NC"),
        false,
        Style::Dotted,
    ),
    family(
        ti!("tps7a05"),
        200,
        ("TPS7A05", "08 10 12 15 18 22 25 285 30 31 33", "PDBV"),
        ("NC", "NC"),
        false,
        Style::Coded,
    ),
    family(
        ti!("tps7a20"),
        300,
        ("TPS7A20", "xxx", "DBV"),
        ("NC", "NC"),
        false,
        Style::Coded,
    ),
    family(
        ti!("tps7e81"),
        150,
        ("TPS7E81", "01", "DBV"),
        ("NC", "ADJ"),
        true,
        Style::Coded,
    ),
    family(
        ti!("tps7e81"),
        150,
        ("TPS7E81", "25 33 50", "DBV"),
        ("NC", "ADJ"),
        false,
        Style::Coded,
    ),
    family(
        diodes!("AP2204"),
        150,
        ("AP2204K-", "1.5 1.8 2.5 2.8 3.0 3.3 5.0 ADJ", ""),
        ("NC", "ADJ"),
        true,
        Style::Dotted,
    ),
    family(
        diodes!("AP2112"),
        600,
        ("AP2112K-", "1.2 1.8 2.5 2.6 3.3", ""),
        ("NC", "NC"),
        true,
        Style::Dotted,
    ),
    family(
        diodes!("AP2127"),
        300,
        (
            "AP2127K-",
            "1.0 1.2 1.5 1.8 2.5 2.8 3.0 3.3 4.2 4.75 ADJ",
            "",
        ),
        ("NC", "ADJ"),
        true,
        Style::Dotted,
    ),
    family(
        "https://ww1.microchip.com/downloads/aemDocuments/documents/OTH/ProductDocuments/DataSheets/MIC5317-High-Performance-Single-150mA-LDO-DS20006195B.pdf",
        150,
        ("MIC5317-", "1.0 1.2 1.5 1.8 2.5 2.8 3.0 3.3", "xM5"),
        ("NC", "NC"),
        true,
        Style::Dotted,
    ),
    family(
        MIC550,
        300,
        ("MIC5501-", "3.0", "YM5"),
        ("NC", "NC"),
        true,
        Style::Dotted,
    ),
    family(
        MIC550,
        300,
        ("MIC5504-", "1.2 1.8 2.5 2.8 3.3", "YM5"),
        ("NC", "NC"),
        true,
        Style::Dotted,
    ),
    family(
        "https://www.st.com/resource/en/datasheet/ld39015.pdf",
        150,
        ("LD39015M", "08 10 125 12 15 18 25 33", "R"),
        ("NC", "NC"),
        false,
        Style::Coded,
    ),
    family(
        "https://www.onsemi.com/download/data-sheet/pdf/ncp718-d.pdf",
        300,
        ("NCP718xSN", "120 150 180 250 300 330 500", ""),
        ("NC", "NC"),
        false,
        Style::Hundredths,
    ),
    family(
        "https://datasheet.lcsc.com/datasheet/pdf/868b4358ddc7488ebc1a37e6e380920e.pdf?productCode=C517256",
        600,
        ("LP3987H-", "33", "B5"),
        ("NC", "NC"),
        false,
        Style::Coded,
    ),
    family(
        "https://semic-boutique.com/wp-content/uploads/2021/01/LP3992.pdf",
        300,
        ("LP3992-", "18", "B5"),
        ("NC", "NC"),
        false,
        Style::Coded,
    ),
];

// The first digit gives whole volts. For example, 285 means 2.85 V and 08 means 0.8 V.
fn decimal(code: &str) -> Option<String> {
    let mut chars = code.chars();
    let first = chars.next()?;
    Some(format!("{first}.{}", chars.as_str()))
}

fn volts(style: Style, code: &str) -> Option<String> {
    if matches!(code, "01" | "ADJ" | "xxx") {
        return None;
    }
    match style {
        Style::Dotted => Some(code.to_owned()),
        Style::Coded => decimal(code),
        Style::Hundredths => decimal(code.strip_suffix('0').unwrap_or(code)),
    }
}

fn cases() -> Vec<Case> {
    FAMILIES
        .iter()
        .flat_map(|family| {
            let (pre, codes, post) = family.name;
            codes.split_whitespace().map(move |code| Case {
                name: format!("{pre}{code}{post}"),
                sheet: family.sheet,
                ma: family.ma,
                volts: volts(family.style, code),
                fourth: if matches!(code, "01" | "ADJ") {
                    family.pins.1
                } else {
                    family.pins.0
                },
                vin: family.vin,
            })
        })
        .collect()
}

type Pin = (&'static str, &'static str, bool);

fn fourth_pin(fourth: &str) -> Result<Pin, String> {
    match fourth {
        "NC" => Ok(("NC", "no_connect", true)),
        "GND" => Ok(("GND", "passive", true)),
        "FB" => Ok(("FB", "input", false)),
        "ADJ" => Ok(("ADJ", "input", false)),
        "NR" => Ok(("NR", "passive", false)),
        "BP" => Ok(("BP", "passive", false)),
        other => Err(format!("unknown fourth pin {other:?}")),
    }
}

fn expected_pins(want: &Case) -> Result<[Pin; 5], String> {
    let (input, output) = if want.vin {
        ("VIN", "VOUT")
    } else {
        ("IN", "OUT")
    };
    Ok([
        (input, "power_in", false),
        ("GND", "power_in", false),
        ("EN", "input", false),
        fourth_pin(want.fourth)?,
        (output, "power_out", false),
    ])
}

fn check_placement(item: &Item, fourth: Pin) -> Result<(), String> {
    let name = &item.name;
    let (label, _, hidden) = fourth;
    let entry = placement(item, 1, 1)?;
    let mut editor = crate::Editor::default();
    let state = editor.place_model(&entry, Point::new(100, 100))?;
    let part = state
        .parts
        .first()
        .ok_or_else(|| format!("{name}: no part placed"))?;
    let body = library_symbol::embedded(part).ok_or_else(|| format!("{name}: lost symbol"))?;
    let places = part.pin_places();
    let connected = if label == "NC" { 4 } else { 5 };
    if body.pins.len() != connected || places.len() != connected {
        return Err(format!(
            "{name} should place exactly {connected} connected pads, got {} pins and {} places",
            body.pins.len(),
            places.len()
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
    let pads: &[u32] = if hidden {
        &[1, 2, 3, 5]
    } else {
        &[1, 2, 3, 4, 5]
    };
    let mut seen: Vec<Point> = Vec::with_capacity(pads.len());
    for &pad in pads {
        let point = at(pad)?;
        if seen.contains(&point) {
            return Err(format!("{name}: pad {pad} shares a visible endpoint"));
        }
        seen.push(point);
    }
    if label == "GND" && at(4)? != at(2)? {
        return Err(format!("{name}: stacked GND pad 4 must share pad 2"));
    }
    if label == "NC" && at(4).is_ok() {
        return Err(format!("{name}: NC pad 4 must not be placed"));
    }
    Ok(())
}

fn check_pins(item: &Item, want: &Case) -> Result<(), String> {
    let name = &item.name;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    let labels = expected_pins(want).map_err(|why| format!("{name}: {why}"))?;
    if symbol.pins.len() != labels.len() {
        return Err(format!(
            "{name}: {} pins, expected {}",
            symbol.pins.len(),
            labels.len()
        ));
    }
    for (number, &(label, kind, hidden)) in (1_u32..).zip(&labels) {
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
    check_placement(item, labels[3])
}

fn ap2112_description(want: &Case) -> Result<String, String> {
    let volts = want
        .volts
        .as_deref()
        .ok_or_else(|| format!("{} needs a fixed output", want.name))?;
    let low = match volts {
        "1.2" => "2.5",
        "1.8" => "2.8",
        "2.5" => "3.5",
        "2.6" => "3.6",
        "3.3" => "4.3",
        other => return Err(format!("{}: no line regulation for {other}", want.name)),
    };
    Ok(format!(
        "600mA low dropout linear regulator, active-high enable, {volts}V fixed positive output, 2.5V-6V supply, line regulation specified from {low}V to 6V at 30mA, SOT-23-5"
    ))
}

fn check_description(want: &Case, description: &str) -> Result<(), String> {
    let name = &want.name;
    let normalized = description.replace(" mA", "mA").replace("-mA", "mA");
    let rating = format!("{}mA", want.ma);
    if !description.contains("SOT-23-5") || !normalized.split([',', ' ']).any(|x| x == rating) {
        return Err(format!(
            "{name}: expected SOT-23-5 and {rating} in {description}"
        ));
    }
    let lower = description.to_lowercase();
    let adjustable = matches!(want.fourth, "FB" | "ADJ");
    if adjustable != lower.contains("adjustable") {
        return Err(format!("{name}: incorrect output type in {description}"));
    }
    if let Some(volts) = &want.volts {
        let v = format!("{volts}V");
        let output = format!("{v}out");
        if !description.split([',', ' ']).any(|x| x == v || x == output) {
            return Err(format!("{name}: missing output {v} in {description}"));
        }
    } else if !adjustable && !lower.contains("fixed output") {
        return Err(format!("{name}: missing fixed output"));
    }
    if want.sheet == diodes!("AP2112") && description != ap2112_description(want)? {
        return Err(format!(
            "{name}: incorrect supply or regulation range in {description}"
        ));
    }
    let required = match want.sheet {
        ti!("tps730") => "pin 4 NR on legacy silicon or NC on new silicon",
        ti!("tlv776") => "0.8-3.3V, 1.6-5.5V Input",
        ti!("tps7a20") => "1.6V-6V input",
        ti!("tps7e81") => "3V-40V input",
        diodes!("AP2204") => "2.6V-24V input",
        diodes!("AP2127") => "active-high enable, 2.5V-6V supply",
        MIC550 => "Vin up to 5.5V",
        _ if name.starts_with("MIC5317") => "Vin up to 6V",
        _ if name.starts_with("NCP718") => "2.5V-24V input",
        _ => return Ok(()),
    };
    if !description.contains(required) {
        return Err(format!("{name}: missing {required} in {description}"));
    }
    Ok(())
}

fn check_keywords(want: &Case, keywords: &str) -> Result<(), String> {
    let name = &want.name;
    if keywords != keywords.trim() || keywords.contains("  ") {
        return Err(format!("{name}: spacing in keywords {keywords:?}"));
    }
    let rating = format!("{}mA", want.ma);
    if keywords
        .split_whitespace()
        .filter(|word| *word == rating)
        .count()
        != 1
    {
        return Err(format!("{name}: keywords {keywords:?} need {rating} once"));
    }
    let valid = match want.sheet {
        ti!("tps7e81") => keywords.contains("Low-IQ") && !keywords.contains("Low-Noise"),
        ti!("tps7a20") => keywords.contains("Low-Noise"),
        diodes!("AP2112") | diodes!("AP2127") => keywords.contains("enable"),
        _ => true,
    };
    if !valid {
        return Err(format!("{name}: unexpected keywords {keywords}"));
    }
    Ok(())
}

fn check_filters(filters: &FootprintFilters, name: &str) -> Result<(), String> {
    for (library, candidate, accepted) in CANDIDATES {
        if filters.matches(library, candidate) != accepted {
            return Err(format!(
                "{name}: {library}:{candidate} should be accepted={accepted}"
            ));
        }
    }
    Ok(())
}

fn check_metadata(item: &Item, want: &Case) -> Result<(), String> {
    let name = want.name.as_str();
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    let fields = [
        ("Reference", "U"),
        ("Value", name),
        ("Footprint", FOOTPRINT),
        ("Datasheet", want.sheet),
        ("ki_fp_filters", FILTER),
    ];
    for (field, value) in fields {
        let actual = symbol.field(field);
        if actual != value {
            return Err(format!("{name} {field}: {actual:?} != {value:?}"));
        }
    }
    check_description(want, symbol.field("Description"))?;
    check_keywords(want, symbol.field("ki_keywords"))?;
    let filters = FootprintFilters::parse(symbol.field("ki_fp_filters"))
        .map_err(|why| format!("{name}: {why}"))?;
    check_filters(&filters, name)
}

#[test]
fn sot_regulators_keep_ratings_volts_inputs_and_package_filters() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    let expected = cases();
    assert_eq!(expected.len(), 133);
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
        check_pins(item, want)?;
    }
    Ok(())
}
