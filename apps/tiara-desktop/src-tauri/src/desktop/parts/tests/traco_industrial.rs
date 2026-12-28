//! Traco Power TEN 3, 6, 10, 20 and 40 WIRH railway converters and TEN 80WI,
//! THR 40WI, THL 30WI and THL 40WI industrial converters, checked against the
//! selection, isolation and pin tables in Traco's datasheets.

use std::collections::BTreeSet;

use super::enabled_ldo::Pin;
use super::*;

const LIBRARY: &str = "Converter_DCDC";
const SHEETS: &str = "https://www.tracopower.com/";
const COUNT: usize = 80;
const REINFORCED: usize = 44;
const TRIMMED: usize = 37;

/// The inputs are native stacks of pins 2 and 3 and of pins 22 and 23, with
/// 3 and 23 hidden. Pins 9 and 11 are independent hidden no-connects.
const TEN_DIP_SINGLE_PINS: &[Pin] = &[
    ("1", "Remote", "input", false),
    ("2", "-Vin", "power_in", false),
    ("3", "-Vin", "passive", true),
    ("9", "NC", "no_connect", true),
    ("11", "NC", "no_connect", true),
    ("14", "+Vout", "power_out", false),
    ("16", "-Vout", "power_out", false),
    ("22", "+Vin", "power_in", false),
    ("23", "+Vin", "passive", true),
];

/// The inputs are stacked as on the single output, and the common output is a
/// native stack of pins 9 and 16, with 16 hidden.
const TEN_DIP_DUAL_PINS: &[Pin] = &[
    ("1", "Remote", "input", false),
    ("2", "-Vin", "power_in", false),
    ("3", "-Vin", "passive", true),
    ("9", "Com", "power_out", false),
    ("11", "-Vout", "power_out", false),
    ("14", "+Vout", "power_out", false),
    ("16", "Com", "passive", true),
    ("22", "+Vin", "power_in", false),
    ("23", "+Vin", "passive", true),
];

/// The trim input is on pin 6.
const TEN_BRICK_SINGLE_PINS: &[Pin] = &[
    ("1", "+Vin", "power_in", false),
    ("2", "-Vin", "power_in", false),
    ("3", "Remote", "input", false),
    ("4", "+Vout", "power_out", false),
    ("5", "-Vout", "power_out", false),
    ("6", "Trim", "input", false),
];

const TEN_BRICK_DUAL_PINS: &[Pin] = &[
    ("1", "+Vin", "power_in", false),
    ("2", "-Vin", "power_in", false),
    ("3", "Remote", "input", false),
    ("4", "+Vout", "power_out", false),
    ("5", "Com", "power_out", false),
    ("6", "-Vout", "power_out", false),
];

/// The trim terminal on pin 4 is passive.
const THL_SINGLE_PINS: &[Pin] = &[
    ("1", "+Vin", "power_in", false),
    ("2", "-Vin", "power_in", false),
    ("3", "+Vout", "power_out", false),
    ("4", "Trim", "passive", false),
    ("5", "-Vout", "power_out", false),
    ("6", "Remote", "input", false),
];

const THL_DUAL_PINS: &[Pin] = &[
    ("1", "+Vin", "power_in", false),
    ("2", "-Vin", "power_in", false),
    ("3", "+Vout", "power_out", false),
    ("4", "Com", "power_out", false),
    ("5", "-Vout", "power_out", false),
    ("6", "Remote", "input", false),
];

type Groups = &'static [&'static [&'static str]];

const UNGROUPED: Groups = &[];
const DIP_SINGLE_GROUPS: Groups = &[&["2", "3"], &["22", "23"]];
const DIP_DUAL_GROUPS: Groups = &[&["2", "3"], &["22", "23"], &["16", "9"]];

const DIP_STEM: &str = "Converter_DCDC_TRACO_TEN10-110xxWIRH_THT";
const TEN20_STEM: &str = "Converter_DCDC_TRACO_TEN20-110xxWIRH_THT";
const TEN40_STEM: &str = "Converter_DCDC_TRACO_TEN40-110xxWIRH_THT";
const THR40_STEM: &str = "Converter_DCDC_TRACO_THR40-72xxWI_THT";
const THL30_STEM: &str = "Converter_DCDC_TRACO_THL30-xxxxWI_THT";
const THL40_STEM: &str = "Converter_DCDC_TRACO_THL40-xxxxWI_THT";

const DIP: &str = "DIP-24";
const ONE_BY_ONE: &str = "1x1 inch";
const ONE_BY_HALF: &str = "1x1.6 inch";
const TWO_BY_ONE: &str = "2x1 inch";

/// Output code, volts, maximum milliamps per rail and whether the output is dual.
type Out = (&'static str, &'static str, u16, bool);

/// Model input code, nominal input volts and the low and high ends of its range.
type Input = (&'static str, u8, &'static str, &'static str);

/// Isolation ratings as the datasheets print them.
#[derive(Clone, Copy)]
enum Insulation {
    /// Reinforced insulation with a working voltage and a 60 s test.
    Reinforced {
        working: &'static str,
        test: &'static str,
    },
    /// Functional insulation with a 60 s and a 1 s test.
    Functional {
        test: &'static str,
        pulse: &'static str,
    },
}

impl Insulation {
    const fn reinforced(self) -> bool {
        matches!(self, Self::Reinforced { .. })
    }

    fn text(self) -> String {
        match self {
            Self::Reinforced { working, test } => {
                format!("reinforced insulation, {working} working, {test} isolation test (60s)")
            }
            Self::Functional { test, pulse } => {
                format!("functional insulation, isolation tests {test} (60s) and {pulse} (1s)")
            }
        }
    }
}

const fn reinforced_at(working: &'static str) -> Insulation {
    Insulation::Reinforced {
        working,
        test: "3000VAC",
    }
}

const INDUSTRIAL: Insulation = Insulation::Functional {
    test: "1500VDC",
    pulse: "1800VDC",
};

/// A footprint, package and pinout, with the pads joined in native stacks.
struct Layout {
    stem: &'static str,
    package: &'static str,
    pins: &'static [Pin],
    groups: Groups,
}

const fn layout(
    stem: &'static str,
    package: &'static str,
    pins: &'static [Pin],
    groups: Groups,
) -> Layout {
    Layout {
        stem,
        package,
        pins,
        groups,
    }
}

struct Family {
    prefix: &'static str,
    suffix: &'static str,
    label: &'static str,
    sheet: &'static str,
    watts: u8,
    insulation: Insulation,
    inputs: &'static [Input],
    outputs: &'static [Out],
    single: Layout,
    dual: Layout,
}

const WIRH_INPUTS: &[Input] = &[("110", 110, "36", "160")];
const WIDE_INPUTS: &[Input] = &[("24", 24, "9", "36"), ("48", 48, "18", "75")];
const THR40_INPUTS: &[Input] = &[("72", 110, "36", "160")];

const TEN3_OUTPUTS: &[Out] = &[
    ("10", "3.3", 1000, false),
    ("11", "5", 600, false),
    ("12", "12", 250, false),
    ("13", "15", 200, false),
    ("15", "24", 125, false),
    ("21", "5", 300, true),
    ("22", "12", 125, true),
    ("23", "15", 100, true),
];

const TEN6_OUTPUTS: &[Out] = &[
    ("10", "3.3", 1800, false),
    ("11", "5", 1200, false),
    ("12", "12", 500, false),
    ("13", "15", 400, false),
    ("15", "24", 250, false),
    ("21", "5", 600, true),
    ("22", "12", 250, true),
    ("23", "15", 200, true),
];

const TEN10_OUTPUTS: &[Out] = &[
    ("10", "3.3", 2500, false),
    ("11", "5.1", 2000, false),
    ("12", "12", 830, false),
    ("13", "15", 670, false),
    ("15", "24", 416, false),
    ("21", "5", 1000, true),
    ("22", "12", 416, true),
    ("23", "15", 333, true),
];

const TEN20_OUTPUTS: &[Out] = &[
    ("11", "5.1", 4000, false),
    ("12", "12", 1670, false),
    ("13", "15", 1330, false),
    ("15", "24", 833, false),
    ("21", "5", 2000, true),
    ("22", "12", 833, true),
    ("23", "15", 667, true),
];

const TEN40_OUTPUTS: &[Out] = &[
    ("11", "5.1", 8000, false),
    ("12", "12", 3330, false),
    ("13", "15", 2666, false),
    ("15", "24", 1666, false),
    ("22", "12", 1666, true),
    ("23", "15", 1333, true),
];

const TEN80_OUTPUTS: &[Out] = &[
    ("12", "12", 6600, false),
    ("13", "15", 5300, false),
    ("15", "24", 3300, false),
    ("22", "12", 3300, true),
    ("23", "15", 2660, true),
];

const THL30_OUTPUTS: &[Out] = &[
    ("10", "3.3", 7000, false),
    ("11", "5", 6000, false),
    ("12", "12", 2500, false),
    ("13", "15", 2000, false),
    ("15", "24", 1250, false),
    ("22", "12", 1250, true),
    ("23", "15", 1000, true),
];

const THL40_OUTPUTS: &[Out] = &[
    ("11", "5", 8000, false),
    ("12", "12", 3350, false),
    ("13", "15", 2700, false),
    ("15", "24", 1700, false),
    ("22", "12", 1700, true),
    ("23", "15", 1350, true),
];

const THR40_OUTPUTS: &[Out] = &[
    ("11", "5", 8000, false),
    ("12", "12", 3330, false),
    ("13", "15", 2670, false),
    ("15", "24", 1670, false),
    ("154", "54", 741, false),
    ("22", "12", 1670, true),
    ("23", "15", 1330, true),
];

const DIP_SINGLE: Layout = layout(DIP_STEM, DIP, TEN_DIP_SINGLE_PINS, DIP_SINGLE_GROUPS);
const DIP_DUAL: Layout = layout(DIP_STEM, DIP, TEN_DIP_DUAL_PINS, DIP_DUAL_GROUPS);

const FAMILIES: [Family; 9] = [
    Family {
        prefix: "TEN3-",
        suffix: "WIRH",
        label: "TEN",
        sheet: "ten3wirh",
        watts: 3,
        insulation: reinforced_at("189VAC"),
        inputs: WIRH_INPUTS,
        outputs: TEN3_OUTPUTS,
        single: DIP_SINGLE,
        dual: DIP_DUAL,
    },
    Family {
        prefix: "TEN6-",
        suffix: "WIRH",
        label: "TEN",
        sheet: "ten6wirh",
        watts: 6,
        insulation: reinforced_at("189VAC"),
        inputs: WIRH_INPUTS,
        outputs: TEN6_OUTPUTS,
        single: DIP_SINGLE,
        dual: DIP_DUAL,
    },
    Family {
        prefix: "TEN10-",
        suffix: "WIRH",
        label: "TEN",
        sheet: "ten10wirh",
        watts: 10,
        insulation: reinforced_at("189VAC"),
        inputs: WIRH_INPUTS,
        outputs: TEN10_OUTPUTS,
        single: DIP_SINGLE,
        dual: DIP_DUAL,
    },
    Family {
        prefix: "TEN20-",
        suffix: "WIRH",
        label: "TEN",
        sheet: "ten20wirh",
        watts: 20,
        insulation: reinforced_at("182VAC"),
        inputs: WIRH_INPUTS,
        outputs: TEN20_OUTPUTS,
        single: layout(TEN20_STEM, ONE_BY_HALF, TEN_BRICK_SINGLE_PINS, UNGROUPED),
        dual: layout(TEN20_STEM, ONE_BY_HALF, TEN_BRICK_DUAL_PINS, UNGROUPED),
    },
    Family {
        prefix: "TEN40-",
        suffix: "WIRH",
        label: "TEN",
        sheet: "ten40wirh",
        watts: 40,
        insulation: reinforced_at("161VAC"),
        inputs: WIRH_INPUTS,
        outputs: TEN40_OUTPUTS,
        single: layout(TEN40_STEM, TWO_BY_ONE, TEN_BRICK_SINGLE_PINS, UNGROUPED),
        dual: layout(TEN40_STEM, TWO_BY_ONE, TEN_BRICK_DUAL_PINS, UNGROUPED),
    },
    Family {
        prefix: "TEN80-",
        suffix: "WI",
        label: "TEN",
        sheet: "ten80wi",
        watts: 80,
        insulation: INDUSTRIAL,
        inputs: WIDE_INPUTS,
        outputs: TEN80_OUTPUTS,
        single: layout(THR40_STEM, TWO_BY_ONE, TEN_BRICK_SINGLE_PINS, UNGROUPED),
        dual: layout(THR40_STEM, TWO_BY_ONE, TEN_BRICK_DUAL_PINS, UNGROUPED),
    },
    Family {
        prefix: "THL30-",
        suffix: "WI",
        label: "THL",
        sheet: "thl30wi",
        watts: 30,
        insulation: INDUSTRIAL,
        inputs: WIDE_INPUTS,
        outputs: THL30_OUTPUTS,
        single: layout(THL30_STEM, ONE_BY_ONE, THL_SINGLE_PINS, UNGROUPED),
        dual: layout(THL30_STEM, ONE_BY_ONE, THL_DUAL_PINS, UNGROUPED),
    },
    Family {
        prefix: "THL40-",
        suffix: "WI",
        label: "THL",
        sheet: "thl40wi",
        watts: 40,
        insulation: INDUSTRIAL,
        inputs: WIDE_INPUTS,
        outputs: THL40_OUTPUTS,
        single: layout(THL40_STEM, ONE_BY_ONE, THL_SINGLE_PINS, UNGROUPED),
        dual: layout(THL40_STEM, ONE_BY_ONE, THL_DUAL_PINS, UNGROUPED),
    },
    Family {
        prefix: "THR40-",
        suffix: "WI",
        label: "THR",
        sheet: "thr40wi",
        watts: 40,
        insulation: reinforced_at("250VAC"),
        inputs: THR40_INPUTS,
        outputs: THR40_OUTPUTS,
        single: layout(THR40_STEM, TWO_BY_ONE, TEN_BRICK_SINGLE_PINS, UNGROUPED),
        dual: layout(THR40_STEM, TWO_BY_ONE, TEN_BRICK_DUAL_PINS, UNGROUPED),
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

    fn trimmed(&self) -> bool {
        self.layout().pins.iter().any(|pin| pin.1 == "Trim")
    }
}

fn rows() -> Vec<Row> {
    FAMILIES
        .iter()
        .flat_map(|family| {
            family.inputs.iter().flat_map(move |&input| {
                family.outputs.iter().map(move |&out| Row {
                    name: format!("{}{}{}{}", family.prefix, input.0, out.0, family.suffix),
                    input,
                    out,
                    family,
                })
            })
        })
        .collect()
}

fn in_scope(name: &str) -> bool {
    let industrial = ["TEN80-", "THR40-", "THL30-", "THL40-"]
        .iter()
        .any(|prefix| name.starts_with(prefix));
    (name.starts_with("TEN") && name.ends_with("WIRH")) || (industrial && name.ends_with("WI"))
}

fn description(row: &Row) -> String {
    let (_, nominal, low, high) = row.input;
    let (_, volts, ma, dual) = row.out;
    let output = if dual {
        format!("±{volts}V output at {ma}mA max per rail")
    } else {
        format!("{volts}V output at {ma}mA max")
    };
    let Family {
        label,
        watts,
        suffix,
        ..
    } = row.family;
    let trim = if row.trimmed() { "trim, " } else { "" };
    let insulation = row.family.insulation.text();
    let package = row.layout().package;
    format!(
        "Traco {label} {watts}{suffix} series regulated DC/DC converter, {low}-{high}VDC input ({nominal}V nominal), {output}, {trim}remote on/off, {insulation}, {package}"
    )
}

fn keywords(row: &Row) -> String {
    let rails = if row.out.3 { "dual" } else { "single" };
    let usage = if row.family.suffix == "WIRH" {
        "railway"
    } else {
        "industrial"
    };
    let trim = if row.trimmed() { " trim" } else { "" };
    format!("Traco isolated DC/DC regulated {rails} remote {usage}{trim}")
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
    let sheet = format!("{SHEETS}{}-datasheet", row.family.sheet);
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
    super::isolated_converter::check_grouped(item, layout.pins, saved, layout.groups)
}

fn check_owned(items: &[Item], names: &BTreeSet<&str>) {
    for item in items {
        let name: &str = &item.name;
        if in_scope(name) {
            assert!(
                names.contains(name),
                "{name} is not in the Traco railway or industrial tables"
            );
        }
    }
}

fn check_families() {
    for family in &FAMILIES {
        let key = format!("{}{}", family.prefix.trim_end_matches('-'), family.suffix);
        assert_eq!(family.sheet, key.to_lowercase(), "{key} datasheet key");
    }
}

fn check_matrix(rows: &[Row], names: &BTreeSet<&str>) {
    assert_eq!(names.len(), rows.len(), "duplicate Traco rows");
    assert_eq!(names.len(), COUNT);
    assert!(
        names.iter().all(|name| in_scope(name)),
        "Traco row outside scope"
    );
    let reinforced = rows
        .iter()
        .filter(|row| row.family.insulation.reinforced())
        .count();
    assert_eq!(reinforced, REINFORCED, "reinforced Traco rows");
    let trimmed: Vec<&Row> = rows.iter().filter(|row| row.trimmed()).collect();
    assert_eq!(trimmed.len(), TRIMMED, "trimmed Traco rows");
    assert!(
        trimmed.iter().all(|row| !row.out.3),
        "trim on a dual Traco row"
    );
    let counts = [
        ("TEN3-", 8),
        ("TEN6-", 8),
        ("TEN10-", 8),
        ("TEN20-", 7),
        ("TEN40-", 6),
        ("TEN80-", 10),
        ("THL30-", 14),
        ("THL40-", 12),
        ("THR40-", 7),
    ];
    for (prefix, count) in counts {
        let found = rows
            .iter()
            .filter(|row| row.family.prefix == prefix)
            .count();
        assert_eq!(found, count, "{prefix} Traco rows");
    }
}

#[test]
fn traco_railway_and_industrial_matrix_is_complete() -> Result<(), String> {
    check_families();
    let rows = rows();
    let names: BTreeSet<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    check_matrix(&rows, &names);
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_DCDC_Isolated.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("traco_industrial.tsm");
    for row in &rows {
        check_row(&items, row, &saved)?;
    }
    check_owned(&items, &names);
    Ok(())
}
