//! Traco Power TMA, TBA 1E, TBA 2, TRA 3 and TEA 1E SIP-7 converters, checked against the
//! selection and pin tables in Traco’s 15 April 2026 datasheets.

use std::collections::BTreeSet;

use super::enabled_ldo::Pin;
use super::*;

const LIBRARY: &str = "Converter_DCDC";
const SHEETS: &str = "https://www.tracopower.com/products/";
const COUNT: usize = 73;
const NRND: usize = 12;

const SINGLE: &[Pin] = &[
    ("1", "+Vin", "power_in", false),
    ("2", "-Vin", "power_in", false),
    ("4", "-Vout", "power_out", false),
    ("6", "+Vout", "power_out", false),
];

const DUAL: &[Pin] = &[
    ("1", "+Vin", "power_in", false),
    ("2", "-Vin", "power_in", false),
    ("4", "-Vout", "power_out", false),
    ("5", "Com", "power_out", false),
    ("6", "+Vout", "power_out", false),
];

/// Output code, volts, maximum milliamps per rail and whether the output is dual.
type Out = (&'static str, u8, u16, bool);

struct Family {
    prefix: &'static str,
    suffix: &'static str,
    label: &'static str,
    watts: u8,
    sheet: &'static str,
    vtest: u16,
    nrnd: bool,
    inputs: &'static [u8],
    outputs: &'static [Out],
    stem: fn(u8, bool) -> &'static str,
}

const fn tma_stem(vin: u8, dual: bool) -> &'static str {
    match (vin < 15, dual) {
        (true, false) => "Converter_DCDC_TRACO_TMA-05xxS_12xxS_Single_THT",
        (true, true) => "Converter_DCDC_TRACO_TMA-05xxD_12xxD_Dual_THT",
        (false, false) => "Converter_DCDC_TRACO_TMA-15xxS_24xxS_Single_THT",
        (false, true) => "Converter_DCDC_TRACO_TMA-15xxD_24xxD_Dual_THT",
    }
}

const fn tba1_stem(_: u8, dual: bool) -> &'static str {
    if dual {
        "Converter_DCDC_TRACO_TBA1-xxxxE_Dual_THT"
    } else {
        "Converter_DCDC_TRACO_TBA1-xxxxE_Single_THT"
    }
}

const fn tba2_stem(_: u8, dual: bool) -> &'static str {
    if dual {
        "Converter_DCDC_TRACO_TBA2-xxxx_Dual_THT"
    } else {
        "Converter_DCDC_TRACO_TBA2-xxxx_Single_THT"
    }
}

const fn tra3_stem(_: u8, _: bool) -> &'static str {
    "Converter_DCDC_TRACO_TRA3-xxxx_THT"
}

const fn tea1_stem(_: u8, _: bool) -> &'static str {
    "Converter_DCDC_TRACO_TEA1-xxxxE_THT"
}

const FAMILIES: [Family; 5] = [
    Family {
        prefix: "TMA-",
        suffix: "",
        label: "TMA",
        watts: 1,
        sheet: "tma",
        vtest: 1000,
        nrnd: false,
        inputs: &[5, 12, 15, 24],
        outputs: &[
            ("05S", 5, 200, false),
            ("12S", 12, 84, false),
            ("15S", 15, 67, false),
            ("05D", 5, 100, true),
            ("12D", 12, 42, true),
            ("15D", 15, 34, true),
        ],
        stem: tma_stem,
    },
    Family {
        prefix: "TBA1-",
        suffix: "E",
        label: "TBA 1E",
        watts: 1,
        sheet: "tba1e",
        vtest: 1500,
        nrnd: false,
        inputs: &[5, 12, 24],
        outputs: &[
            ("11", 5, 200, false),
            ("12", 12, 84, false),
            ("13", 15, 66, false),
            ("21", 5, 100, true),
            ("22", 12, 41, true),
            ("23", 15, 33, true),
        ],
        stem: tba1_stem,
    },
    Family {
        prefix: "TBA2-",
        suffix: "",
        label: "TBA 2",
        watts: 2,
        sheet: "tba2",
        vtest: 1500,
        nrnd: false,
        inputs: &[5, 12, 24],
        outputs: &[
            ("11", 5, 400, false),
            ("12", 12, 165, false),
            ("13", 15, 130, false),
            ("21", 5, 200, true),
            ("22", 12, 80, true),
            ("23", 15, 65, true),
        ],
        stem: tba2_stem,
    },
    Family {
        prefix: "TRA3-",
        suffix: "",
        label: "TRA 3",
        watts: 3,
        sheet: "tra3",
        vtest: 1000,
        nrnd: true,
        inputs: &[5, 12, 24],
        outputs: &[
            ("11", 5, 600, false),
            ("19", 9, 333, false),
            ("12", 12, 250, false),
            ("13", 15, 200, false),
        ],
        stem: tra3_stem,
    },
    Family {
        prefix: "TEA1-",
        suffix: "E",
        label: "TEA 1E",
        watts: 1,
        sheet: "tea1e",
        vtest: 1500,
        nrnd: false,
        inputs: &[5],
        outputs: &[("05", 5, 200, false)],
        stem: tea1_stem,
    },
];

struct Row {
    name: String,
    vin: u8,
    out: Out,
    family: &'static Family,
}

const fn range(vin: u8) -> Option<(&'static str, &'static str)> {
    match vin {
        5 => Some(("4.5", "5.5")),
        12 => Some(("10.8", "13.2")),
        15 => Some(("13.5", "16.5")),
        24 => Some(("21.6", "26.4")),
        _ => None,
    }
}

fn rows() -> Vec<Row> {
    FAMILIES
        .iter()
        .flat_map(|family| {
            family.inputs.iter().flat_map(move |&vin| {
                family.outputs.iter().map(move |&out| Row {
                    name: format!("{}{vin:02}{}{}", family.prefix, out.0, family.suffix),
                    vin,
                    out,
                    family,
                })
            })
        })
        .collect()
}

fn in_scope(name: &str) -> bool {
    ["TMA-", "TBA2-", "TRA3-"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
        || name == "TEA1-0505E"
        || (name.starts_with("TBA1-") && name.ends_with('E'))
}

fn description(row: &Row) -> Result<String, String> {
    let family = row.family;
    let (low, high) = range(row.vin).ok_or_else(|| format!("{} has no input range", row.name))?;
    let (_, volts, ma, dual) = row.out;
    let output = if dual {
        format!("±{volts}V output at {ma}mA max per rail")
    } else {
        format!("{volts}V output at {ma}mA max")
    };
    let tail = if family.nrnd {
        ", not recommended for new designs"
    } else {
        ""
    };
    Ok(format!(
        "Traco {} {}W unregulated DC/DC converter, {low}-{high}V input, {output}, {}VDC isolation test (60s), SIP-7{tail}",
        family.label, family.watts, family.vtest
    ))
}

fn keywords(row: &Row) -> String {
    let rails = if row.out.3 { "dual" } else { "single" };
    let tail = if row.family.nrnd { " 62368-1 NRND" } else { "" };
    format!("Traco isolated DC/DC unregulated {rails}{tail}")
}

fn find<'a>(items: &'a [Item], name: &str) -> Result<&'a Item, String> {
    let mut matches = items.iter().filter(|item| item.name == name);
    let item = matches.next().ok_or_else(|| format!("{name} is missing"))?;
    if matches.next().is_some() {
        return Err(format!("{name} appears twice"));
    }
    Ok(item)
}

fn check_row(items: &[Item], row: &Row, saved: &Path) -> Result<(), String> {
    let name = row.name.as_str();
    let item = find(items, name)?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    let dual = row.out.3;
    let stem = (row.family.stem)(row.vin, dual);
    let footprint = format!("{LIBRARY}:{stem}");
    let sheet = format!("{SHEETS}{}.pdf", row.family.sheet);
    let desc = description(row)?;
    let keys = keywords(row);
    let expected = [
        ("Reference", "U"),
        ("Value", name),
        ("Footprint", footprint.as_str()),
        ("Datasheet", sheet.as_str()),
        ("Description", desc.as_str()),
        ("ki_keywords", keys.as_str()),
        ("ki_fp_filters", stem),
    ];
    for (field, value) in expected {
        assert_eq!(symbol.field(field), value, "{name} {field}");
    }
    let pins = if dual { DUAL } else { SINGLE };
    super::isolated_converter::check_isolated(item, pins, saved)
}

fn check_owned(items: &[Item], names: &BTreeSet<&str>) {
    for item in items {
        let name: &str = &item.name;
        if in_scope(name) {
            assert!(
                names.contains(name),
                "{name} is not in the Traco SIP tables"
            );
        }
    }
}

fn check_matrix(rows: &[Row], names: &BTreeSet<&str>) {
    assert_eq!(names.len(), rows.len(), "duplicate Traco rows");
    assert_eq!(names.len(), COUNT);
    assert!(
        names.iter().all(|name| in_scope(name)),
        "Traco row outside scope"
    );
    let tra3: Vec<&Row> = rows
        .iter()
        .filter(|row| row.name.starts_with("TRA3-"))
        .collect();
    assert_eq!(tra3.len(), NRND, "TRA3 count");
    assert!(tra3.iter().all(|row| row.family.nrnd), "TRA3 must be NRND");
    assert_eq!(rows.iter().filter(|row| row.family.nrnd).count(), NRND);
}

#[test]
fn traco_sip_selection_matrix_is_complete() -> Result<(), String> {
    let rows = rows();
    let names: BTreeSet<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    check_matrix(&rows, &names);
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_DCDC_Isolated.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("traco_sip.tsm");
    for row in &rows {
        check_row(&items, row, &saved)?;
    }
    check_owned(&items, &names);
    Ok(())
}
