//! RECOM RAC01, RAC04, RAC05 and RAC20 AC-DC modules with the IEC 60617
//! rectifier alternative, checked against their datasheet ratings.

use std::collections::BTreeSet;

use super::acdc::{DOWN, Lead, MID, UP, ac, check_module, dc, nc};
use super::*;

const LIBRARY: &str = "Converter_ACDC";
const COUNT: usize = 31;
const TEMPLATES: usize = 3;
const REACH: i32 = 4;
const GENERIC: &str = "generic";
const SHEETS: &str = "https://recom-power.com/pdf/Powerline_AC-DC/";

/// Family prefixes and the number of symbols in each including templates.
const SCOPE: &[(&str, usize)] = &[("RAC01-", 5), ("RAC04-", 14), ("RAC05-", 5), ("RAC20-", 7)];

/// Order code and the output rating as printed in the selection table.
type Out = (&'static str, &'static str);

/// RAC01 takes line on the lower pad 1 and neutral on the upper pad 2.
const RAC01_LEADS: &[Lead] = &[
    ac("1", "AC(L)", DOWN),
    ac("2", "AC(N)", UP),
    dc("3", "-Vout", DOWN),
    dc("4", "+Vout", UP),
];

/// RAC04 and RAC05 take line on the upper pad 1 and keep a hidden no-connect on pad 3.
const LINE_FIRST: &[Lead] = &[
    ac("1", "AC(L)", UP),
    ac("2", "AC(N)", DOWN),
    nc("3"),
    dc("4", "-Vout", DOWN),
    dc("5", "+Vout", UP),
];

/// RAC20 single outputs take neutral on pad 1 and have no pad 3 at all.
const RAC20_SK_LEADS: &[Lead] = &[
    ac("1", "AC(N)", DOWN),
    ac("2", "AC(L)", UP),
    dc("4", "-Vout", DOWN),
    dc("5", "+Vout", UP),
];

/// RAC20 dual outputs carry the negative rail on pad 3 and common on pad 4.
const RAC20_DK_LEADS: &[Lead] = &[
    ac("1", "AC(N)", DOWN),
    ac("2", "AC(L)", UP),
    dc("3", "-Vout", DOWN),
    dc("4", "Com", MID),
    dc("5", "+Vout", UP),
];

const RAC01_OUT: &[Out] = &[
    ("05", "5V 200mA"),
    ("12", "12V 83mA"),
    ("24", "24V 42mA"),
    ("3.3", "3.3V 303mA"),
    ("xx", GENERIC),
];

const RAC04_OUT: &[Out] = &[
    ("05", "5V 800mA"),
    ("09", "9V 440mA"),
    ("12", "12V 330mA"),
    ("15", "15V 270mA"),
    ("24", "24V 170mA"),
    ("3.3", "3.3V 1210mA"),
    ("xx", GENERIC),
];

const RAC05_OUT: &[Out] = &[
    ("05", "5V 1000mA"),
    ("12", "12V 416mA"),
    ("15", "15V 333mA"),
    ("24", "24V 210mA"),
    ("3.3", "3.3V 1515mA"),
];

const RAC20_SK_OUT: &[Out] = &[
    ("05", "5V 4000mA"),
    ("12", "12V 1670mA"),
    ("15", "15V 1333mA"),
    // Use the selection table currents for the 24 V and 48 V modules.
    ("24", "24V 830mA"),
    ("48", "48V 410mA"),
];

const RAC20_DK_OUT: &[Out] = &[("12", "±12V ±833mA"), ("15", "±15V ±670mA")];

const NARROW: &str = "85-264VAC 47-63Hz only";
const WIDE: &str = "85-305VAC 45-65Hz or 120-430VDC, safety filings for AC";
const UNIVERSAL: &str = "85-264VAC 47-63Hz or 120-370VDC, safety filings for AC";

struct Series {
    prefix: &'static str,
    suffix: &'static str,
    watts: u8,
    dual: bool,
    sheet: &'static str,
    mains: &'static str,
    class: &'static str,
    footprint: &'static str,
    filter: &'static str,
    leads: &'static [Lead],
    outputs: &'static [Out],
}

impl Series {
    /// Output kind and the load note after the rating.
    const fn kind(&self) -> (&'static str, &'static str) {
        if self.dual {
            ("dual", ", 10% minimum load for regulation")
        } else {
            ("single", "")
        }
    }
}

const SERIES: &[Series] = &[
    Series {
        prefix: "RAC01-",
        suffix: "SGB",
        watts: 1,
        dual: false,
        sheet: "RAC01-GB",
        mains: NARROW,
        class: "B",
        footprint: "RECOM_RAC01-xxSGB_THT",
        filter: "RECOM*RAC01*SGB*THT*",
        leads: RAC01_LEADS,
        outputs: RAC01_OUT,
    },
    Series {
        prefix: "RAC04-",
        suffix: "SGA",
        watts: 4,
        dual: false,
        sheet: "RAC04-GA",
        mains: WIDE,
        class: "A",
        footprint: "RECOM_RAC04-xxSGx_THT",
        filter: "RECOM*RAC04*SG*",
        leads: LINE_FIRST,
        outputs: RAC04_OUT,
    },
    Series {
        prefix: "RAC04-",
        suffix: "SGB",
        watts: 4,
        dual: false,
        sheet: "RAC04-GB",
        mains: WIDE,
        class: "B",
        footprint: "RECOM_RAC04-xxSGx_THT",
        filter: "RECOM*RAC04*SG*",
        leads: LINE_FIRST,
        outputs: RAC04_OUT,
    },
    Series {
        prefix: "RAC05-",
        suffix: "SK",
        watts: 5,
        dual: false,
        sheet: "RAC05-K",
        mains: UNIVERSAL,
        class: "B",
        footprint: "RECOM_RAC05-xxSK_THT",
        filter: "RECOM*RAC05*SK*",
        leads: LINE_FIRST,
        outputs: RAC05_OUT,
    },
    Series {
        prefix: "RAC20-",
        suffix: "SK",
        watts: 20,
        dual: false,
        sheet: "RAC20-K",
        mains: UNIVERSAL,
        class: "B",
        footprint: "Recom_RAC20-xxSK_THT",
        filter: "Recom*RAC20*SK*THT*",
        leads: RAC20_SK_LEADS,
        outputs: RAC20_SK_OUT,
    },
    Series {
        prefix: "RAC20-",
        suffix: "DK",
        watts: 20,
        dual: true,
        sheet: "RAC20-K",
        mains: UNIVERSAL,
        class: "B",
        footprint: "Recom_RAC20-xxDK_THT",
        filter: "Recom*RAC20*DK*THT*",
        leads: RAC20_DK_LEADS,
        outputs: RAC20_DK_OUT,
    },
];

struct Spec {
    name: String,
    rating: &'static str,
    series: &'static Series,
}

fn specs() -> Vec<Spec> {
    SERIES
        .iter()
        .flat_map(|series| {
            series.outputs.iter().map(move |&(code, rating)| Spec {
                name: format!("{}{code}{}", series.prefix, series.suffix),
                rating,
                series,
            })
        })
        .collect()
}

fn check_matrix(specs: &[Spec], names: &BTreeSet<&str>) {
    assert_eq!(names.len(), specs.len(), "duplicate RECOM AC-DC rows");
    assert_eq!(names.len(), COUNT, "RECOM AC-DC rows");
    for &(prefix, count) in SCOPE {
        let found = names.iter().filter(|name| name.starts_with(prefix)).count();
        assert_eq!(found, count, "{prefix} rows");
    }
    let templates = specs.iter().filter(|spec| spec.rating == GENERIC).count();
    assert_eq!(templates, TEMPLATES, "RECOM generic templates");
}

fn expected(spec: &Spec) -> [(&'static str, String); 6] {
    let rating = spec.rating;
    let Series {
        watts,
        sheet,
        mains,
        class,
        footprint,
        filter,
        ..
    } = spec.series;
    let (kind, load) = spec.series.kind();
    let described = if rating == GENERIC {
        "generic template"
    } else {
        rating
    };
    [
        ("Value", spec.name.clone()),
        ("Footprint", format!("{LIBRARY}:{LIBRARY}_{footprint}")),
        ("Datasheet", format!("{SHEETS}{sheet}.pdf")),
        (
            "Description",
            format!(
                "RECOM {watts}W {kind} output AC-DC module, {described}{load}, {mains}, \
                 EMC Class {class}, 3kVAC 60s isolation test"
            ),
        ),
        (
            "ki_keywords",
            format!(
                "RECOM {sheet} AC-DC isolated power supply {kind} {watts}W {rating} Class {class}"
            ),
        ),
        ("ki_fp_filters", format!("Converter*ACDC*{filter}")),
    ]
}

fn check_owned(items: &[Item], names: &BTreeSet<&str>) {
    let owned: BTreeSet<&str> = items
        .iter()
        .map(|item| item.name.as_str())
        .filter(|name| name.starts_with("RAC"))
        .collect();
    assert_eq!(&owned, names, "RECOM AC-DC records");
}

#[test]
fn recom_ac_matrix_is_complete() -> Result<(), String> {
    let specs = specs();
    let names: BTreeSet<&str> = specs.iter().map(|spec| spec.name.as_str()).collect();
    check_matrix(&specs, &names);
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_ACDC.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("recom_ac.tsm");
    for spec in &specs {
        check_module(
            &items,
            &spec.name,
            &saved,
            spec.series.leads,
            REACH,
            expected(spec),
        )?;
    }
    check_owned(&items, &names);
    Ok(())
}
