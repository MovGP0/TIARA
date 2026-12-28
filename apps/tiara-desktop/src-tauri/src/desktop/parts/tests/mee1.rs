//! Murata `KDC_MEE1.N01` selection guide (p. 1), isolation test (p. 2) and SIP pins (p. 14).

use std::collections::BTreeSet;

use super::enabled_ldo::Pin;
use super::*;

const STEM: &str = "Converter_DCDC_Murata_MEE1SxxxxSC_THT";
const SHEET: &str =
    "https://pim.murata.com/asset/pim4/isolatedDCDCconverter/KDC_MEE1_PDF_ISOLATEDDCDCCONVERTER";
const DISCONTINUED: &str = "MEE1S0309SC";
const KEYS: &str = "Murata isolated DC/DC converter";

const MEE1: [(&str, &str, &str, u16); 22] = [
    ("MEE1S0303SC", "3.3", "3.3", 303),
    ("MEE1S0305SC", "3.3", "5", 200),
    ("MEE1S0312SC", "3.3", "12", 83),
    ("MEE1S0315SC", "3.3", "15", 67),
    ("MEE1S0503SC", "5", "3.3", 303),
    ("MEE1S0505SC", "5", "5", 200),
    ("MEE1S0509SC", "5", "9", 111),
    ("MEE1S0512SC", "5", "12", 83),
    ("MEE1S0515SC", "5", "15", 67),
    ("MEE1S1205SC", "12", "5", 200),
    ("MEE1S1209SC", "12", "9", 111),
    ("MEE1S1212SC", "12", "12", 83),
    ("MEE1S1215SC", "12", "15", 67),
    ("MEE1S1505SC", "15", "5", 200),
    ("MEE1S1509SC", "15", "9", 111),
    ("MEE1S1512SC", "15", "12", 83),
    ("MEE1S1515SC", "15", "15", 67),
    ("MEE1S2405SC", "24", "5", 200),
    ("MEE1S2409SC", "24", "9", 111),
    ("MEE1S2412SC", "24", "12", 83),
    ("MEE1S2415SC", "24", "15", 67),
    ("MEE1S0309SC", "3.3", "9", 111),
];

const PINS: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("2", "+Vin", "power_in", false),
    ("3", "-Vout", "power_out", false),
    ("4", "+Vout", "power_out", false),
];

fn voltage_code(volts: &str) -> String {
    let whole = volts.split_once('.').map_or(volts, |(whole, _)| whole);
    format!("{whole:0>2}")
}

fn description(name: &str, vin: &str, vout: &str, ma: u16) -> String {
    let tail = if name == DISCONTINUED {
        ", discontinued"
    } else {
        ""
    };
    format!(
        "Murata MEE1 1W isolated DC/DC converter, {vin}V input, {vout}V output at {ma}mA, 1000VDC isolation test (1s), SIP-4{tail}"
    )
}

fn keywords(name: &str) -> String {
    if name == DISCONTINUED {
        format!("{KEYS} obsolete")
    } else {
        KEYS.to_owned()
    }
}

fn find<'a>(items: &'a [Item], name: &str) -> Result<&'a Item, String> {
    let mut matches = items.iter().filter(|item| item.name == name);
    let item = matches.next().ok_or_else(|| format!("{name} is missing"))?;
    if matches.next().is_some() {
        return Err(format!("{name} appears twice"));
    }
    Ok(item)
}

fn check_row(
    items: &[Item],
    (name, vin, vout, ma): (&str, &str, &str, u16),
    saved: &Path,
) -> Result<(), String> {
    assert_eq!(
        name,
        format!("MEE1S{}{}SC", voltage_code(vin), voltage_code(vout)),
        "{name} code"
    );
    let item = find(items, name)?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    let footprint = format!("Converter_DCDC:{STEM}");
    let desc = description(name, vin, vout, ma);
    let keys = keywords(name);
    let expected = [
        ("Reference", "U"),
        ("Value", name),
        ("Footprint", footprint.as_str()),
        ("Datasheet", SHEET),
        ("Description", desc.as_str()),
        ("ki_keywords", keys.as_str()),
        ("ki_fp_filters", STEM),
    ];
    for (field, value) in expected {
        assert_eq!(symbol.field(field), value, "{name} {field}");
    }
    super::isolated_converter::check_isolated(item, PINS, saved)
}

fn check_owned(items: &[Item], names: &BTreeSet<&str>) {
    for item in items {
        let name: &str = &item.name;
        if name.starts_with("MEE1S") {
            assert!(
                names.contains(name),
                "{name} is not in the Murata MEE1 table"
            );
        }
    }
}

#[test]
fn murata_mee1_selection_matrix_is_complete() -> Result<(), String> {
    let names: BTreeSet<&str> = MEE1.iter().map(|row| row.0).collect();
    assert_eq!(names.len(), MEE1.len(), "duplicate MEE1 rows");
    assert_eq!(names.len(), 22);
    assert!(names.contains(DISCONTINUED));
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_DCDC_Isolated.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("murata_mee1.tsm");
    for row in MEE1 {
        check_row(&items, row, &saved)?;
    }
    check_owned(&items, &names);
    Ok(())
}
