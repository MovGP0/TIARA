//! CUI PBO-3 vertical and Murata BAC05 AC-DC modules checked against the
//! manufacturer model and pin tables, including the PBO-3 C1 capacitor pads
//! and the hidden BAC05 NC pad.

use std::collections::BTreeSet;

use super::acdc::{DOWN, Lead, UP, ac, cap, check_module, dc, nc};
use super::*;

const COUNT: usize = 7;

/// Output volts, maximum current in mA and maximum power in W.
type Out = (&'static str, u16, &'static str);

/// PBO-3 pads end 12.7 mm from centre on a 20.32 mm wide body.
const PBO_REACH: i32 = 5;
const PBO_SHEET: &str =
    "https://www.belfuse.com/media/datasheets/products/power-supplies/PBO-3.pdf";
const PBO_MAINS: &str = "85-305VAC or 70-430VDC";

/// The PBO-3 uses AC inputs 1 and 3 and requires C1 between pads 5 and 7.
const PBO_LEADS: &[Lead] = &[
    ac("1", "AC(N)", -3),
    ac("3", "AC(L)", 3),
    cap("5", "+V(CAP)", 2),
    cap("7", "-V(CAP)", -2),
    dc("10", "-Vo", -3),
    dc("12", "+Vo", 3),
];

/// PBO-3 model table from the 2022-09-13 sheet. The order code is the voltage.
const PBO_OUT: [Out; 6] = [
    ("3.3", 600, "1.98"),
    ("5", 600, "3"),
    ("9", 333, "3"),
    ("12", 250, "3"),
    ("15", 200, "3"),
    ("24", 125, "3"),
];

/// BAC05 pads end 10.16 mm from centre on a 15.24 mm wide body.
const BAC_REACH: i32 = 4;
const BAC_NAME: &str = "BAC05S05DC";
const BAC_SHEET: &str = "https://www.murata.com/products/productdata/8809982558238/KAC-BAC05.pdf";
const BAC_MAINS: &str = "85-264VAC or 120-370VDC";
const BAC_OUT: Out = ("5", 1000, "5");

/// The BAC05 has neutral on 1, line on 2, NC on 3 and outputs on 4 and 5.
const BAC_LEADS: &[Lead] = &[
    ac("1", "AC/N", DOWN),
    ac("2", "AC/L", UP),
    nc("3"),
    dc("4", "-Vo", DOWN),
    dc("5", "+Vo", UP),
];

fn rating((volts, milliamps, watts): Out) -> String {
    format!("{volts}V {milliamps}mA {watts}W")
}

fn fields(
    name: &str,
    footprint: &str,
    sheet: &str,
    description: String,
    filter: &str,
    keywords: &str,
) -> [(&'static str, String); 6] {
    [
        ("Value", name.to_owned()),
        ("Footprint", footprint.to_owned()),
        ("Datasheet", sheet.to_owned()),
        ("Description", description),
        ("ki_fp_filters", filter.to_owned()),
        ("ki_keywords", keywords.to_owned()),
    ]
}

#[test]
fn cui_bac_modules_match_pin_tables() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_ACDC.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cui_bac.tsm");
    let mut names = BTreeSet::new();
    for out in PBO_OUT {
        let name = format!("PBO-3-S{}", out.0);
        let description = format!(
            "CUI PBO-3 vertical AC-DC module, {}, {PBO_MAINS}, C1 required between pins 5 and 7, discontinued",
            rating(out)
        );
        check_module(
            &items,
            &name,
            &saved,
            PBO_LEADS,
            PBO_REACH,
            fields(
                &name,
                "Converter_ACDC:Converter_ACDC_CUI_PBO-3-Sxx_THT_Vertical",
                PBO_SHEET,
                description,
                "Converter*ACDC*CUI*PBO*3*Sxx*THT*Vertical*",
                "CUI PBO-3 vertical AC DC SIP power supply discontinued",
            ),
        )?;
        assert!(names.insert(name), "duplicate PBO-3 rows");
    }
    let description = format!(
        "Murata isolated regulated AC-DC module, {}, {BAC_MAINS}",
        rating(BAC_OUT)
    );
    check_module(
        &items,
        BAC_NAME,
        &saved,
        BAC_LEADS,
        BAC_REACH,
        fields(
            BAC_NAME,
            "TIARA:Converter_ACDC_Murata_BAC05SxxDC_THT_Rev2",
            BAC_SHEET,
            description,
            "Converter_ACDC_Murata_BAC05SxxDC_THT_Rev2*",
            "Murata BAC05 AC DC isolated power supply",
        ),
    )?;
    assert!(names.insert(BAC_NAME.to_owned()), "duplicate BAC05 rows");
    let owned: BTreeSet<String> = items
        .iter()
        .filter(|item| item.name.starts_with("PBO-3") || item.name.starts_with("BAC05"))
        .map(|item| item.name.clone())
        .collect();
    assert_eq!(names.len(), COUNT, "CUI and Murata AC-DC rows");
    assert_eq!(owned, names, "CUI and Murata AC-DC records");
    Ok(())
}
