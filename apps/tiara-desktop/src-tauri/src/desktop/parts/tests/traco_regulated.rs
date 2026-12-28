//! Traco Power THB 10, TRI 15, TRI 20 and TRN 3 regulated converters, checked against the
//! selection, isolation and pin tables in Traco’s 15 April 2026 datasheets.

use std::collections::BTreeSet;

use super::enabled_ldo::Pin;
use super::*;

const LIBRARY: &str = "Converter_DCDC";
const SHEETS: &str = "https://www.tracopower.com/products/";
const COUNT: usize = 80;
const NINE_VOLT: usize = 8;
const PREFIXES: [&str; 4] = ["THB10-", "TRI15-", "TRI20-", "TRN3-"];

/// THB 10, TRI 15 and TRI 20 take the positive input on pin 1.
const SINGLE: &[Pin] = &[
    ("1", "+Vin", "power_in", false),
    ("2", "-Vin", "power_in", false),
    ("3", "+Vout", "power_out", false),
    ("5", "-Vout", "power_out", false),
];

const DUAL: &[Pin] = &[
    ("1", "+Vin", "power_in", false),
    ("2", "-Vin", "power_in", false),
    ("3", "+Vout", "power_out", false),
    ("4", "Com", "power_out", false),
    ("5", "-Vout", "power_out", false),
];

/// TRN 3 uses pin 1 for the negative input.
const TRN_SINGLE: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("2", "+Vin", "power_in", false),
    ("3", "+Vout", "power_out", false),
    ("5", "-Vout", "power_out", false),
];

const TRN_DUAL: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("2", "+Vin", "power_in", false),
    ("3", "+Vout", "power_out", false),
    ("4", "Com", "power_out", false),
    ("5", "-Vout", "power_out", false),
];

/// Input code, nominal volts, and the low and high ends of the input range.
type Input = (&'static str, u8, &'static str, &'static str);

/// Output code, volts, maximum milliamps per rail and whether the output is dual.
type Out = (&'static str, &'static str, u16, bool);

const WIDE: &[Input] = &[
    ("12", 12, "9", "18"),
    ("24", 24, "18", "36"),
    ("48", 48, "36", "75"),
];

/// TRN 3 adds the 05 code, a 9 V nominal input spanning 4.5 to 13.2 V.
const TRN3_INPUTS: &[Input] = &[
    ("05", 9, "4.5", "13.2"),
    ("12", 12, "9", "18"),
    ("24", 24, "18", "36"),
    ("48", 48, "36", "75"),
];

/// Parts whose output current departs from their family table.
const CURRENTS: &[(&str, u16)] = &[("THB10-1211", 1600)];

#[derive(Clone, Copy)]
enum Isolation {
    /// A test voltage applied for 60 s.
    Test(&'static str),
    /// A working voltage with test voltages applied for 60 s and 1 s.
    Rated {
        working: &'static str,
        test: &'static str,
        pulse: &'static str,
    },
}

/// THB 10 working voltage depends on the applicable standard.
const THB_ISOLATION: Isolation = Isolation::Test("4200VAC");

const TRI_ISOLATION: Isolation = Isolation::Rated {
    working: "1000VAC",
    test: "4200VAC",
    pulse: "8000VDC",
};

struct Family {
    prefix: &'static str,
    label: &'static str,
    sheet: &'static str,
    isolation: Isolation,
    reinforced: bool,
    package: &'static str,
    inputs: &'static [Input],
    outputs: &'static [Out],
    stem: fn(bool) -> &'static str,
    single: &'static [Pin],
    dual: &'static [Pin],
}

const fn thb_stem(dual: bool) -> &'static str {
    if dual {
        "Converter_DCDC_TRACO_THB10-xxxx_Dual_THT"
    } else {
        "Converter_DCDC_TRACO_THB10-xxxx_Single_THT"
    }
}

const fn trn_stem(dual: bool) -> &'static str {
    if dual {
        "Converter_DCDC_TRACO_TRN3-xx2x_Dual_THT"
    } else {
        "Converter_DCDC_TRACO_TRN3-xx1x_Single_THT"
    }
}

const FAMILIES: [Family; 4] = [
    Family {
        prefix: "THB10-",
        label: "THB 10",
        sheet: "thb10",
        isolation: THB_ISOLATION,
        reinforced: true,
        package: "2 x 1 inch",
        inputs: WIDE,
        outputs: &[
            ("11", "5.1", 2000, false),
            ("12", "12", 835, false),
            ("22", "12", 417, true),
            ("23", "15", 333, true),
        ],
        stem: thb_stem,
        single: SINGLE,
        dual: DUAL,
    },
    Family {
        prefix: "TRI15-",
        label: "TRI 15",
        sheet: "tri15",
        isolation: TRI_ISOLATION,
        reinforced: true,
        package: "2 x 1 inch",
        inputs: WIDE,
        outputs: &[
            ("11", "5.1", 3000, false),
            ("12", "12", 1250, false),
            ("13", "15", 1000, false),
            ("15", "24", 625, false),
            ("22", "12", 625, true),
            ("23", "15", 500, true),
        ],
        stem: thb_stem,
        single: SINGLE,
        dual: DUAL,
    },
    Family {
        prefix: "TRI20-",
        label: "TRI 20",
        sheet: "tri20",
        isolation: TRI_ISOLATION,
        reinforced: true,
        package: "2 x 1 inch",
        inputs: WIDE,
        outputs: &[
            ("11", "5.1", 4000, false),
            ("12", "12", 1670, false),
            ("13", "15", 1333, false),
            ("15", "24", 840, false),
            ("22", "12", 840, true),
            ("23", "15", 670, true),
        ],
        stem: thb_stem,
        single: SINGLE,
        dual: DUAL,
    },
    Family {
        prefix: "TRN3-",
        label: "TRN 3",
        sheet: "trn3",
        isolation: Isolation::Test("1600VDC"),
        reinforced: false,
        package: "SIP-5",
        inputs: TRN3_INPUTS,
        outputs: &[
            ("10", "3.3", 700, false),
            ("11", "5", 600, false),
            ("12", "12", 250, false),
            ("13", "15", 200, false),
            ("15", "24", 125, false),
            ("21", "5", 300, true),
            ("22", "12", 125, true),
            ("23", "15", 100, true),
        ],
        stem: trn_stem,
        single: TRN_SINGLE,
        dual: TRN_DUAL,
    },
];

struct Row {
    name: String,
    input: Input,
    out: Out,
    family: &'static Family,
}

fn rows() -> Vec<Row> {
    FAMILIES
        .iter()
        .flat_map(|family| {
            family.inputs.iter().flat_map(move |&input| {
                family.outputs.iter().map(move |&out| Row {
                    name: format!("{}{}{}", family.prefix, input.0, out.0),
                    input,
                    out,
                    family,
                })
            })
        })
        .collect()
}

fn in_scope(name: &str) -> bool {
    PREFIXES.iter().any(|prefix| name.starts_with(prefix))
}

fn current(row: &Row) -> u16 {
    CURRENTS
        .iter()
        .find(|(name, _)| *name == row.name)
        .map_or(row.out.2, |&(_, ma)| ma)
}

fn description(row: &Row) -> String {
    let family = row.family;
    let (code, nominal, low, high) = row.input;
    let input = if code == "05" {
        format!("{low}-{high}V input ({nominal}V nominal)")
    } else {
        format!("{low}-{high}V input")
    };
    let (_, volts, _, dual) = row.out;
    let ma = current(row);
    let output = if dual {
        format!("±{volts}V output at {ma}mA max per rail")
    } else {
        format!("{volts}V output at {ma}mA max")
    };
    let isolation = match family.isolation {
        Isolation::Test(test) => format!("{test} isolation test (60s)"),
        Isolation::Rated {
            working,
            test,
            pulse,
        } => format!("{working} working, isolation tests {test} (60s) and {pulse} (1s)"),
    };
    format!(
        "Traco {} series regulated DC/DC converter, {input}, {output}, {isolation}, {}",
        family.label, family.package
    )
}

fn keywords(row: &Row) -> String {
    let rails = if row.out.3 { "dual" } else { "single" };
    let tail = if row.family.reinforced {
        " reinforced"
    } else {
        ""
    };
    format!("Traco isolated DC/DC regulated {rails}{tail}")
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
    let family = row.family;
    let dual = row.out.3;
    let stem = (family.stem)(dual);
    let footprint = format!("{LIBRARY}:{stem}");
    let sheet = format!("{SHEETS}{}.pdf", family.sheet);
    let desc = description(row);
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
    let pins = if dual { family.dual } else { family.single };
    super::isolated_converter::check_isolated(item, pins, saved)
}

fn check_owned(items: &[Item], names: &BTreeSet<&str>) {
    for item in items {
        let name: &str = &item.name;
        if in_scope(name) {
            assert!(
                names.contains(name),
                "{name} is not in the Traco regulated tables"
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
    for (name, _) in CURRENTS {
        assert!(names.contains(name), "{name} exception has no row");
    }
    let nine: Vec<&Row> = rows
        .iter()
        .filter(|row| row.name.starts_with("TRN3-05"))
        .collect();
    assert_eq!(nine.len(), NINE_VOLT, "TRN3 05 count");
    assert!(
        nine.iter().all(|row| row.input.1 == 9),
        "TRN3 05 inputs are 9 V nominal"
    );
}

#[test]
fn traco_regulated_selection_matrix_is_complete() -> Result<(), String> {
    let rows = rows();
    let names: BTreeSet<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    check_matrix(&rows, &names);
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_DCDC_Isolated.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("traco_regulated.tsm");
    for row in &rows {
        check_row(&items, row, &saved)?;
    }
    check_owned(&items, &names);
    Ok(())
}
