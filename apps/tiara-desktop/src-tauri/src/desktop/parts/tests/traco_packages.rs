//! Traco Power TES 1, TRI 1SM and TRI 10 isolated converters, checked against the
//! selection, isolation and pin tables in Traco's datasheets.

use std::collections::BTreeSet;

use super::enabled_ldo::Pin;
use super::*;

const LIBRARY: &str = "Converter_DCDC";
const SHEETS: &str = "https://www.tracopower.com/products/";
const COUNT: usize = 58;
const REINFORCED: usize = 36;

/// The NTC terminal on pin 8 is a hidden no-connect.
const TES1_SINGLE_PINS: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("2", "+Vin", "power_in", false),
    ("4", "-Vout", "power_out", false),
    ("5", "+Vout", "power_out", false),
    ("8", "NTC", "no_connect", true),
];

/// The NTC terminal on pin 10 is a hidden no-connect.
const TES1_DUAL_PINS: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("2", "+Vin", "power_in", false),
    ("4", "Com", "power_out", false),
    ("5", "-Vout", "power_out", false),
    ("7", "+Vout", "power_out", false),
    ("10", "NTC", "no_connect", true),
];

/// Pins 6 and 7 are hidden no-connect terminals.
const TRI1SM_SINGLE_PINS: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("6", "NC", "no_connect", true),
    ("7", "NC", "no_connect", true),
    ("8", "+Vout", "power_out", false),
    ("9", "-Vout", "power_out", false),
    ("14", "+Vin", "power_in", false),
];

/// The common output is a native stack of pins 6 and 9, with 9 hidden.
const TRI1SM_DUAL_PINS: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("6", "Com", "power_out", false),
    ("7", "-Vout", "power_out", false),
    ("8", "+Vout", "power_out", false),
    ("9", "Com", "passive", true),
    ("14", "+Vin", "power_in", false),
];

/// The negative input is a native stack of pins 23 and 24, with 24 hidden.
const TRI10_SINGLE_PINS: &[Pin] = &[
    ("1", "+Vin", "power_in", false),
    ("12", "-Vout", "power_out", false),
    ("13", "+Vout", "power_out", false),
    ("23", "-Vin", "power_in", false),
    ("24", "-Vin", "passive", true),
];

/// The negative input is a native stack of pins 23 and 24, with 24 hidden.
const TRI10_DUAL_PINS: &[Pin] = &[
    ("1", "+Vin", "power_in", false),
    ("11", "Com", "power_out", false),
    ("13", "-Vout", "power_out", false),
    ("15", "+Vout", "power_out", false),
    ("23", "-Vin", "power_in", false),
    ("24", "-Vin", "passive", true),
];

/// Output code, volts, maximum milliamps per rail and whether the output is dual.
type Out = (&'static str, &'static str, u16, bool);

/// Nominal input volts with the low and high ends of its range.
type Input = (u8, &'static str, &'static str);

/// Isolation ratings as the datasheets print them.
#[derive(Clone, Copy)]
struct Isolation {
    /// Working voltage, where the datasheet states one.
    working: Option<&'static str>,
    /// The 60 s isolation test.
    test: &'static str,
    /// The 1 s isolation test.
    pulse: &'static str,
}

impl Isolation {
    fn text(self) -> String {
        let Self {
            working,
            test,
            pulse,
        } = self;
        let prefix = working.map_or_else(String::new, |volts| format!("{volts} working, "));
        format!("{prefix}isolation tests {test} (60s) and {pulse} (1s)")
    }
}

/// A footprint, package and pinout, with the primary pad of any native stack.
struct Layout {
    stem: &'static str,
    package: &'static str,
    pins: &'static [Pin],
    stack: Option<&'static str>,
}

struct Family {
    prefix: &'static str,
    suffix: &'static str,
    label: &'static str,
    sheet: &'static str,
    watts: u8,
    regulated: bool,
    reinforced: bool,
    isolation: Isolation,
    inputs: &'static [Input],
    outputs: &'static [Out],
    single: Layout,
    dual: Layout,
}

const TES1_ISOLATION: Isolation = Isolation {
    working: None,
    test: "1500VDC",
    pulse: "1800VDC",
};

const TES1_SINGLE: Layout = Layout {
    stem: "Converter_DCDC_TRACO_TES1-051x_121x_241x_Single_SMD",
    package: "SMD-8",
    pins: TES1_SINGLE_PINS,
    stack: None,
};

const TES1_DUAL: Layout = Layout {
    stem: "Converter_DCDC_TRACO_TES1-052x_122x_242x_Dual_SMD",
    package: "SMD-10",
    pins: TES1_DUAL_PINS,
    stack: None,
};

const LOW_INPUTS: &[Input] = &[
    (5, "4.5", "5.5"),
    (12, "10.8", "13.2"),
    (24, "21.6", "26.4"),
];

const TRI10_INPUTS: &[Input] = &[(12, "9", "18"), (24, "18", "36"), (48, "36", "75")];

const TES1_OUTPUTS: &[Out] = &[
    ("11", "5", 200, false),
    ("19", "9", 110, false),
    ("12", "12", 84, false),
    ("13", "15", 67, false),
    ("21", "5", 100, true),
    ("22", "12", 42, true),
    ("23", "15", 33, true),
];

const TRI1SM_OUTPUTS: &[Out] = &[
    ("11", "5", 200, false),
    ("12", "12", 84, false),
    ("13", "15", 68, false),
    ("22", "12", 42, true),
    ("23", "15", 33, true),
];

const TRI10_OUTPUTS: &[Out] = &[
    ("10", "3.3", 2700, false),
    ("11", "5.1", 2000, false),
    ("12", "12", 833, false),
    ("13", "15", 666, false),
    ("15", "24", 416, false),
    ("22", "12", 416, true),
    ("23", "15", 333, true),
];

const FAMILIES: [Family; 4] = [
    Family {
        prefix: "TES1-",
        suffix: "",
        label: "TES 1",
        sheet: "tes1",
        watts: 1,
        regulated: false,
        reinforced: false,
        isolation: TES1_ISOLATION,
        inputs: &[(5, "4.5", "5.5")],
        outputs: &[("10", "3.3", 300, false)],
        single: TES1_SINGLE,
        dual: TES1_DUAL,
    },
    Family {
        prefix: "TES1-",
        suffix: "",
        label: "TES 1",
        sheet: "tes1",
        watts: 1,
        regulated: false,
        reinforced: false,
        isolation: TES1_ISOLATION,
        inputs: LOW_INPUTS,
        outputs: TES1_OUTPUTS,
        single: TES1_SINGLE,
        dual: TES1_DUAL,
    },
    Family {
        prefix: "TRI1-",
        suffix: "SM",
        label: "TRI 1SM",
        sheet: "tri1sm",
        watts: 1,
        regulated: false,
        reinforced: true,
        isolation: Isolation {
            working: Some("480VAC"),
            test: "3000VAC",
            pulse: "8000VDC",
        },
        inputs: LOW_INPUTS,
        outputs: TRI1SM_OUTPUTS,
        single: Layout {
            stem: "Converter_DCDC_TRACO_TRI1-xxxxSM_SMD",
            package: "SMD-14",
            pins: TRI1SM_SINGLE_PINS,
            stack: None,
        },
        dual: Layout {
            stem: "Converter_DCDC_TRACO_TRI1-xxxxSM_SMD",
            package: "SMD-14",
            pins: TRI1SM_DUAL_PINS,
            stack: Some("6"),
        },
    },
    Family {
        prefix: "TRI10-",
        suffix: "",
        label: "TRI 10",
        sheet: "tri10",
        watts: 10,
        regulated: true,
        reinforced: true,
        isolation: Isolation {
            working: Some("1000VAC"),
            test: "5000VAC",
            pulse: "9000VDC",
        },
        inputs: TRI10_INPUTS,
        outputs: TRI10_OUTPUTS,
        single: Layout {
            stem: "Converter_DCDC_TRACO_TRI10_Single_THT",
            package: "DIP-24",
            pins: TRI10_SINGLE_PINS,
            stack: Some("23"),
        },
        dual: Layout {
            stem: "Converter_DCDC_TRACO_TRI10_Dual_THT",
            package: "DIP-24",
            pins: TRI10_DUAL_PINS,
            stack: Some("23"),
        },
    },
];

struct Row {
    name: String,
    input: Input,
    out: Out,
    family: &'static Family,
}

impl Row {
    const fn layout(&self) -> &'static Layout {
        if self.out.3 {
            &self.family.dual
        } else {
            &self.family.single
        }
    }
}

fn rows() -> Vec<Row> {
    FAMILIES
        .iter()
        .flat_map(|family| {
            family.inputs.iter().flat_map(move |&input| {
                family.outputs.iter().map(move |&out| Row {
                    name: format!("{}{:02}{}{}", family.prefix, input.0, out.0, family.suffix),
                    input,
                    out,
                    family,
                })
            })
        })
        .collect()
}

fn in_scope(name: &str) -> bool {
    name.starts_with("TES1-")
        || name.starts_with("TRI10-")
        || (name.starts_with("TRI1-") && name.ends_with("SM"))
}

const fn regulation(family: &Family) -> &'static str {
    if family.regulated {
        "regulated"
    } else {
        "unregulated"
    }
}

fn description(row: &Row) -> String {
    let (_, low, high) = row.input;
    let (_, volts, ma, dual) = row.out;
    let output = if dual {
        format!("±{volts}V output at {ma}mA max per rail")
    } else {
        format!("{volts}V output at {ma}mA max")
    };
    let Family { label, watts, .. } = row.family;
    let kind = regulation(row.family);
    let isolation = row.family.isolation.text();
    let package = row.layout().package;
    format!(
        "Traco {label} {watts}W {kind} DC/DC converter, {low}-{high}V input, {output}, {isolation}, {package}"
    )
}

fn keywords(row: &Row) -> String {
    let rails = if row.out.3 { "dual" } else { "single" };
    let tail = if row.family.reinforced {
        " reinforced"
    } else {
        ""
    };
    let kind = regulation(row.family);
    format!("Traco isolated DC/DC {kind} {rails}{tail}")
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
    let layout = row.layout();
    let footprint = format!("{LIBRARY}:{}", layout.stem);
    let sheet = format!("{SHEETS}{}.pdf", row.family.sheet);
    let desc = description(row);
    let keys = keywords(row);
    let expected = [
        ("Reference", "U"),
        ("Value", name),
        ("Footprint", footprint.as_str()),
        ("Datasheet", sheet.as_str()),
        ("Description", desc.as_str()),
        ("ki_keywords", keys.as_str()),
        ("ki_fp_filters", layout.stem),
    ];
    for (field, value) in expected {
        assert_eq!(symbol.field(field), value, "{name} {field}");
    }
    let misplaced = symbol.pins.iter().find(|pin| {
        pin.show_stack_numbers != layout.stack.is_some_and(|number| pin.number == number)
    });
    assert!(
        misplaced.is_none(),
        "{name} shows stack numbers off its primary stacked pad"
    );
    let groups: &[&[&str]] = match layout.stack {
        Some("6") => &[&["6", "9"]],
        Some("23") => &[&["23", "24"]],
        Some(other) => return Err(format!("{name} unexpected stack on {other}")),
        None => &[],
    };
    super::isolated_converter::check_grouped(item, layout.pins, saved, groups)
}

fn check_owned(items: &[Item], names: &BTreeSet<&str>) {
    for item in items {
        let name: &str = &item.name;
        if in_scope(name) {
            assert!(
                names.contains(name),
                "{name} is not in the Traco TES 1, TRI 1SM or TRI 10 tables"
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
    let low: Vec<&str> = rows
        .iter()
        .filter(|row| row.family.prefix == "TES1-" && row.out.1 == "3.3")
        .map(|row| row.name.as_str())
        .collect();
    assert_eq!(
        low,
        ["TES1-0510"],
        "TES 1 3.3 V output is only on 5 V input"
    );
    let reinforced = rows.iter().filter(|row| row.family.reinforced).count();
    assert_eq!(reinforced, REINFORCED, "reinforced Traco rows");
    for (prefix, count) in [("TES1-", 22), ("TRI1-", 15), ("TRI10-", 21)] {
        let found = rows
            .iter()
            .filter(|row| row.family.prefix == prefix)
            .count();
        assert_eq!(found, count, "{prefix} Traco rows");
    }
}

#[test]
fn traco_tes1_tri1sm_tri10_matrix_is_complete() -> Result<(), String> {
    let rows = rows();
    let names: BTreeSet<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    check_matrix(&rows, &names);
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_DCDC_Isolated.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("traco_packages.tsm");
    for row in &rows {
        check_row(&items, row, &saved)?;
    }
    check_owned(&items, &names);
    Ok(())
}
