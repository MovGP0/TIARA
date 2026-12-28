//! Traco Power TEA 1HI, TMV, TMV-EN and TRI 1 SIP-7 converters, checked against the
//! selection and pin tables in Traco’s 15 April 2026 datasheets.

use std::collections::BTreeSet;

use super::enabled_ldo::Pin;
use super::*;

const LIBRARY: &str = "Converter_DCDC";
const SHEETS: &str = "https://www.tracopower.com/products/";
const WATTS: u8 = 1;
const COUNT: usize = 41;
const REINFORCED: usize = 21;

const SINGLE: &[Pin] = &[
    ("1", "+Vin", "power_in", false),
    ("2", "-Vin", "power_in", false),
    ("5", "-Vout", "power_out", false),
    ("7", "+Vout", "power_out", false),
];

const DUAL: &[Pin] = &[
    ("1", "+Vin", "power_in", false),
    ("2", "-Vin", "power_in", false),
    ("5", "-Vout", "power_out", false),
    ("6", "Com", "power_out", false),
    ("7", "+Vout", "power_out", false),
];

/// TRI 1 puts the negative output on pin 6.
const TRI: &[Pin] = &[
    ("1", "+Vin", "power_in", false),
    ("2", "-Vin", "power_in", false),
    ("6", "-Vout", "power_out", false),
    ("7", "+Vout", "power_out", false),
];

/// Output code, volts, maximum milliamps per rail and whether the output is dual.
type Out = (&'static str, u8, u16, bool);

/// Isolation ratings in volts, with the units and durations the datasheets state.
#[derive(Clone, Copy)]
enum Isolation {
    /// A 60 s test in VDC.
    Dc(u16),
    /// A working voltage and a 60 s test, both in VAC.
    Ac { working: u16, test: u16 },
    /// A working voltage in VAC, a 60 s test in VAC and a 1 s test in VDC.
    Both { working: u16, ac: u16, dc: u16 },
}

impl Isolation {
    fn text(self) -> String {
        match self {
            Self::Dc(test) => format!("{test}VDC isolation test (60s)"),
            Self::Ac { working, test } => {
                format!("{working}VAC working, {test}VAC isolation test (60s)")
            }
            Self::Both { working, ac, dc } => {
                format!("{working}VAC working, isolation tests {ac}VAC (60s) and {dc}VDC (1s)")
            }
        }
    }
}

struct Family {
    prefix: &'static str,
    suffix: &'static str,
    label: &'static str,
    sheet: &'static str,
    reinforced: bool,
    isolation: Isolation,
    inputs: &'static [u8],
    outputs: &'static [Out],
    single: &'static [Pin],
    stem: fn(u8, bool) -> &'static str,
}

const fn tea1hi_stem(_: u8, _: bool) -> &'static str {
    "Converter_DCDC_TRACO_TEA1-xxxxHI_THT"
}

const fn tmv_stem(vin: u8, dual: bool) -> &'static str {
    match (vin != 24, dual) {
        (true, false) => "Converter_DCDC_TRACO_TMV-051xS_121xS_Single_THT",
        (true, true) => "Converter_DCDC_TRACO_TMV-051xD_121xD_Dual_THT",
        (false, false) => "Converter_DCDC_TRACO_TMV-241xS_Single_THT",
        (false, true) => "Converter_DCDC_TRACO_TMV-241xD_Dual_THT",
    }
}

const fn tmv_en_stem(_: u8, dual: bool) -> &'static str {
    if dual {
        "Converter_DCDC_TRACO_TMV-xxxxDEN_Dual_THT"
    } else {
        "Converter_DCDC_TRACO_TMV-xxxxEN_Single_THT"
    }
}

const fn tri1_stem(_: u8, _: bool) -> &'static str {
    "Converter_DCDC_TRACO_TRI1-xxxx_THT"
}

const TMV_OUTPUTS: &[Out] = &[
    ("05S", 5, 200, false),
    ("12S", 12, 84, false),
    ("15S", 15, 67, false),
    ("05D", 5, 100, true),
    ("12D", 12, 42, true),
    ("15D", 15, 34, true),
];

const FAMILIES: [Family; 5] = [
    Family {
        prefix: "TEA1-",
        suffix: "HI",
        label: "TEA 1HI",
        sheet: "tea1hi",
        reinforced: false,
        isolation: Isolation::Dc(4000),
        inputs: &[5],
        outputs: &[("05", 5, 200, false)],
        single: SINGLE,
        stem: tea1hi_stem,
    },
    Family {
        prefix: "TMV",
        suffix: "",
        label: "TMV",
        sheet: "tmv",
        reinforced: false,
        isolation: Isolation::Dc(3000),
        inputs: &[5, 12, 24],
        outputs: TMV_OUTPUTS,
        single: SINGLE,
        stem: tmv_stem,
    },
    Family {
        prefix: "TMV",
        suffix: "",
        label: "TMV",
        sheet: "tmv",
        reinforced: false,
        isolation: Isolation::Dc(3000),
        inputs: &[5],
        outputs: &[("09S", 9, 110, false)],
        single: SINGLE,
        stem: tmv_stem,
    },
    Family {
        prefix: "TMV",
        suffix: "EN",
        label: "TMV-EN",
        sheet: "tmv-en",
        reinforced: true,
        isolation: Isolation::Ac {
            working: 300,
            test: 3000,
        },
        inputs: &[5, 12],
        outputs: &[
            ("05", 5, 200, false),
            ("12", 12, 80, false),
            ("15", 15, 65, false),
            ("05D", 5, 100, true),
            ("12D", 12, 40, true),
            ("15D", 15, 35, true),
        ],
        single: SINGLE,
        stem: tmv_en_stem,
    },
    Family {
        prefix: "TRI1-",
        suffix: "",
        label: "TRI 1",
        sheet: "tri1",
        reinforced: true,
        isolation: Isolation::Both {
            working: 480,
            ac: 3000,
            dc: 8000,
        },
        inputs: &[5, 12, 24],
        outputs: &[
            ("11", 5, 200, false),
            ("12", 12, 84, false),
            ("13", 15, 68, false),
        ],
        single: TRI,
        stem: tri1_stem,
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
    name == "TEA1-0505HI"
        || name.starts_with("TMV")
        || (name.starts_with("TRI1-") && !name.ends_with("SM"))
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
    Ok(format!(
        "Traco {} {WATTS}W unregulated DC/DC converter, {low}-{high}V input, {output}, {}, SIP-7",
        family.label,
        family.isolation.text()
    ))
}

fn keywords(row: &Row) -> String {
    let rails = if row.out.3 { "dual" } else { "single" };
    let tail = if row.family.reinforced {
        " reinforced"
    } else {
        ""
    };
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
    let pins = if dual { DUAL } else { row.family.single };
    super::isolated_converter::check_isolated(item, pins, saved)
}

fn check_owned(items: &[Item], names: &BTreeSet<&str>) {
    for item in items {
        let name: &str = &item.name;
        if in_scope(name) {
            assert!(
                names.contains(name),
                "{name} is not in the Traco TEA 1HI, TMV or TRI 1 tables"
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
    let nine: Vec<&str> = rows
        .iter()
        .filter(|row| row.out.1 == 9)
        .map(|row| row.name.as_str())
        .collect();
    assert_eq!(nine, ["TMV0509S"], "TMV 9 V output is only on 5 V input");
    let reinforced = rows.iter().filter(|row| row.family.reinforced).count();
    assert_eq!(reinforced, REINFORCED, "reinforced Traco rows");
    assert!(
        rows.iter()
            .filter(|row| row.name.starts_with("TRI1-"))
            .all(|row| !row.out.3 && row.family.single == TRI),
        "TRI 1 rows are single with the negative output on pin 6"
    );
}

#[test]
fn traco_tmv_selection_matrix_is_complete() -> Result<(), String> {
    let rows = rows();
    let names: BTreeSet<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    check_matrix(&rows, &names);
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_DCDC_Isolated.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("traco_tmv.tsm");
    for row in &rows {
        check_row(&items, row, &saved)?;
    }
    check_owned(&items, &names);
    Ok(())
}
