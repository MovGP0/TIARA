//! Vigortronix VTX-214-010 and VTX-214-015 AC-DC modules checked against the
//! manufacturer selection tables and series data.

use std::collections::BTreeSet;

use super::acdc::{DOWN, Lead, UP, ac, check_module, dc, nc};
use super::*;

const LIBRARY: &str = "Converter_ACDC";
const COUNT: usize = 22;
const REACH: i32 = 4;
const SHEETS: &str = "https://www.vigortronix.com/wp-content/uploads/2022/01/";

/// Family prefixes and the number of symbols in each.
const SCOPE: &[(&str, usize)] = &[("VTX-214-010-", 12), ("VTX-214-015-", 10)];

/// Order code suffix and the output rating as printed in the selection table.
type Out = (&'static str, &'static str);

/// The 10W modules have four pads with the outputs on pads 3 and 4.
const TEN_LEADS: &[Lead] = &[
    ac("1", "L", UP),
    ac("2", "N", DOWN),
    dc("3", "DC+", UP),
    dc("4", "DC-", DOWN),
];

/// The 15W modules keep a hidden no-connect on pad 3 per D0035 pages 1 and 3.
const FIFTEEN_LEADS: &[Lead] = &[
    ac("1", "L", UP),
    ac("2", "N", DOWN),
    nc("3"),
    dc("4", "DC-", DOWN),
    dc("5", "DC+", UP),
];

const TEN_OUT: &[Out] = &[
    ("03", "3.3V 3000mA"),
    ("05", "5V 2000mA"),
    ("06", "6V 1670mA"),
    ("07", "7.5V 1330mA"),
    ("08", "8V 1250mA"),
    ("09", "9V 1110mA"),
    ("10", "10V 1000mA"),
    ("12", "12V 830mA"),
    ("15", "15V 660mA"),
    ("18", "18V 550mA"),
    ("24", "24V 420mA"),
    ("48", "48V 210mA"),
];

const FIFTEEN_OUT: &[Out] = &[
    ("03", "3.3V 4500mA"),
    ("05", "5V 3000mA"),
    ("06", "6V 2500mA"),
    ("07", "7.5V 2000mA"),
    ("09", "9V 1666mA"),
    ("12", "12V 1250mA"),
    ("15", "15V 1000mA"),
    ("18", "18V 833mA"),
    ("24", "24V 625mA"),
    ("48", "48V 315mA"),
];

struct Series {
    size: &'static str,
    watts: u8,
    sheet: &'static str,
    mains: &'static str,
    isolation: &'static str,
    leads: &'static [Lead],
    outputs: &'static [Out],
}

const SERIES: &[Series] = &[
    Series {
        size: "010",
        watts: 10,
        sheet: "D0034-1",
        mains: "90-264VAC 47-63Hz or 120-370VDC",
        isolation: "4kVrms 60s",
        leads: TEN_LEADS,
        outputs: TEN_OUT,
    },
    Series {
        size: "015",
        watts: 15,
        sheet: "D0035",
        mains: "90-265VAC 47-63Hz",
        isolation: "3.6kVrms 60s",
        leads: FIFTEEN_LEADS,
        outputs: FIFTEEN_OUT,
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
                name: format!("VTX-214-{}-1{code}", series.size),
                rating,
                series,
            })
        })
        .collect()
}

fn check_matrix(specs: &[Spec], names: &BTreeSet<&str>) {
    assert_eq!(names.len(), specs.len(), "duplicate Vigortronix rows");
    assert_eq!(names.len(), COUNT, "Vigortronix AC-DC rows");
    for &(prefix, count) in SCOPE {
        let found = names.iter().filter(|name| name.starts_with(prefix)).count();
        assert_eq!(found, count, "{prefix} rows");
    }
}

fn expected(spec: &Spec) -> [(&'static str, String); 6] {
    let rating = spec.rating;
    let Series {
        size,
        watts,
        sheet,
        mains,
        isolation,
        ..
    } = spec.series;
    let family = format!("VTX-214-{size}");
    [
        ("Value", spec.name.clone()),
        (
            "Footprint",
            format!("{LIBRARY}:{LIBRARY}_Vigortronix_{family}-1xx_THT"),
        ),
        (
            "Datasheet",
            format!("{SHEETS}{family}-1-Series-{sheet}.pdf"),
        ),
        (
            "Description",
            format!(
                "Vigortronix {watts}W AC-DC module, {rating}, {mains}, {isolation} isolation test"
            ),
        ),
        (
            "ki_keywords",
            format!("Vigortronix {family} AC-DC isolated power supply {watts}W {rating}"),
        ),
        (
            "ki_fp_filters",
            format!("Converter*ACDC*Vigortronix*VTX*214*{size}*1xx*"),
        ),
    ]
}

fn check_owned(items: &[Item], names: &BTreeSet<&str>) {
    let owned: BTreeSet<&str> = items
        .iter()
        .map(|item| item.name.as_str())
        .filter(|name| name.starts_with("VTX-"))
        .collect();
    assert_eq!(&owned, names, "Vigortronix AC-DC records");
}

#[test]
fn vigortronix_ac_matrix_is_complete() -> Result<(), String> {
    let specs = specs();
    let names: BTreeSet<&str> = specs.iter().map(|spec| spec.name.as_str()).collect();
    check_matrix(&specs, &names);
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_ACDC.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("vigortronix_ac.tsm");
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
