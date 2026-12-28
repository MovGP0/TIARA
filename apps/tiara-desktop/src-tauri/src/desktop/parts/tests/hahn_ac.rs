//! Hahn HS 3 W AC-DC modules checked against the manufacturer model table
//! and the series bottom view, with unpolarized AC inputs 1 and 5 and the
//! DC output minus on 7 and plus on 9.

use std::collections::BTreeSet;

use super::acdc::{DOWN, Lead, UP, ac, check_module, dc};
use super::*;

const COUNT: usize = 7;

/// Order code suffix, output volts and maximum current in mA.
type Out = (&'static str, &'static str, u16);

/// HS-400xx pads end 10.16 mm from centre.
const REACH: i32 = 4;
const SHEET: &str =
    "https://www.hahn-trafo.com/hubfs/pdf/serienprodukte/schaltnetzeil-technik/HS_ErP.pdf";
const MAINS: &str = "85-265VAC";
const FOOTPRINT: &str = "TIARA:Converter_ACDC_Hahn_HS-400xx_THT_Rev2";
const FILTER: &str = "Converter_ACDC_Hahn_HS-400xx_THT_Rev2*";
const KEYWORDS: &str = "Hahn HS AC DC power supply";

/// AC inputs 1 and 5 carry no L/N designation. DC minus is 7 and plus is 9.
const LEADS: &[Lead] = &[
    ac("1", "AC", DOWN),
    ac("5", "AC", UP),
    dc("7", "-Vout", DOWN),
    dc("9", "+Vout", UP),
];

/// HS `ErP` 3 W model table in sheet order.
const OUT: [Out; COUNT] = [
    ("40003", "3.3", 900),
    ("40005", "5", 600),
    ("40009", "9", 333),
    ("40012", "12", 250),
    ("40015", "15", 200),
    ("40018", "18", 167),
    ("40024", "24", 125),
];

fn description((_, volts, milliamps): Out) -> String {
    format!("Hahn HS AC-DC module, {volts}V {milliamps}mA, {MAINS}, 3W series")
}

fn fields(name: &str, description: String) -> [(&'static str, String); 6] {
    [
        ("Value", name.to_owned()),
        ("Footprint", FOOTPRINT.to_owned()),
        ("Datasheet", SHEET.to_owned()),
        ("Description", description),
        ("ki_fp_filters", FILTER.to_owned()),
        ("ki_keywords", KEYWORDS.to_owned()),
    ]
}

#[test]
fn hahn_hs_modules_match_pin_tables() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_ACDC.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("hahn_ac.tsm");
    let mut names = BTreeSet::new();
    for out in OUT {
        let name = format!("HS-{}", out.0);
        check_module(
            &items,
            &name,
            &saved,
            LEADS,
            REACH,
            fields(&name, description(out)),
        )?;
        assert!(names.insert(name), "duplicate Hahn HS rows");
    }
    let owned: BTreeSet<String> = items
        .iter()
        .filter(|item| item.name.starts_with("HS-"))
        .map(|item| item.name.clone())
        .collect();
    assert_eq!(names.len(), COUNT, "Hahn HS AC-DC rows");
    assert_eq!(owned, names, "Hahn HS AC-DC records");
    Ok(())
}
