//! XP Power ISU02, JTD15, JTD20 and JTE06 regulated isolated converters,
//! checked against the selection, isolation and pin tables in XP Power's
//! datasheets.

use std::collections::BTreeSet;

use super::enabled_ldo::Pin;
use super::isolated_converter::{Frame, check_layout};
use super::*;

const LIBRARY: &str = "Converter_DCDC";
const SHEETS: &str = "https://www.xppower.com/storage/portals/0/pdfs/SF_";
const COUNT: usize = 51;
const DUALS: usize = 23;
const TRIMMED: usize = 16;

const FRAME: Frame = Frame {
    left: -5,
    right: 5,
    top: 2,
};

/// Current into pin 2 turns the converter off. Pins 6 and 7 are hidden
/// no-connects.
const ISU_SINGLE_PINS: &[Pin] = &[
    ("1", "-VIN", "power_in", false),
    ("2", "~{ON}/OFF", "input", false),
    ("6", "NC", "no_connect", true),
    ("7", "NC", "no_connect", true),
    ("8", "+VOUT", "power_out", false),
    ("9", "-VOUT", "power_out", false),
    ("14", "+VIN", "power_in", false),
];

/// The common output is a native stack of pins 6 and 9, with 6 hidden.
const ISU_DUAL_PINS: &[Pin] = &[
    ("1", "-VIN", "power_in", false),
    ("2", "~{ON}/OFF", "input", false),
    ("6", "COM", "passive", true),
    ("7", "-VOUT", "power_out", false),
    ("8", "+VOUT", "power_out", false),
    ("9", "COM", "power_out", false),
    ("14", "+VIN", "power_in", false),
];

/// The trim input is on pin 4.
const JTD_SINGLE_PINS: &[Pin] = &[
    ("1", "+VIN", "power_in", false),
    ("2", "-VIN", "power_in", false),
    ("3", "+VOUT", "power_out", false),
    ("4", "Trim", "input", false),
    ("5", "-VOUT", "power_out", false),
    ("6", "On/~{Off}", "input", false),
];

const JTD_DUAL_PINS: &[Pin] = &[
    ("1", "+VIN", "power_in", false),
    ("2", "-VIN", "power_in", false),
    ("3", "+VOUT", "power_out", false),
    ("4", "Common", "power_out", false),
    ("5", "-VOUT", "power_out", false),
    ("6", "On/~{Off}", "input", false),
];

/// The inputs are native stacks of pins 2 and 3 and of pins 22 and 23, with
/// 2 and 23 hidden. The common output stacks pins 9 and 16, with 9 hidden.
const JTE_DUAL_PINS: &[Pin] = &[
    ("2", "VIN-", "passive", true),
    ("3", "VIN-", "power_in", false),
    ("9", "COM", "passive", true),
    ("11", "VOUT-", "power_out", false),
    ("14", "VOUT+", "power_out", false),
    ("16", "COM", "power_out", false),
    ("22", "VIN+", "power_in", false),
    ("23", "VIN+", "passive", true),
];

type Groups = &'static [&'static [&'static str]];

const UNGROUPED: Groups = &[];
const ISU_DUAL_GROUPS: Groups = &[&["6", "9"]];
const JTE_DUAL_GROUPS: Groups = &[&["2", "3"], &["16", "9"], &["22", "23"]];

const ISU_STEM: &str = "Converter_DCDC_XP_POWER-ISU02_SMD";
const JTD_STEM: &str = "Converter_DCDC_XP_POWER_JTDxxxxxxx_THT";
const JTE_STEM: &str = "Converter_DCDC_XP_POWER_JTExxxxDxx_THT";

const SMD: &str = "SMD-14";
const BRICK: &str = "1.6x1 inch";
const DIP: &str = "DIP-24";

/// Output code, volts, maximum milliamps per rail and whether the output is dual.
type Out = (&'static str, &'static str, u16, bool);

/// Model input code, nominal input volts and the low and high ends of its range.
type Input = (&'static str, u8, &'static str, &'static str);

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

/// A series with its remote and isolation wording for the expected symbol descriptions.
struct Family {
    series: &'static str,
    remote: &'static str,
    insulation: &'static str,
    inputs: &'static [Input],
    outputs: &'static [Out],
    single: Layout,
    dual: Layout,
}

const ISU_INPUTS: &[Input] = &[
    ("05", 5, "4.5", "12"),
    ("24", 24, "9", "36"),
    ("48", 48, "18", "75"),
];
const WIDE_INPUTS: &[Input] = &[("24", 24, "9", "36"), ("48", 48, "18", "75")];
const JTE_INPUTS: &[Input] = &[("24", 24, "9", "36")];

const ISU_OUTPUTS: &[Out] = &[
    ("S05", "5", 400, false),
    ("S12", "12", 167, false),
    ("S15", "15", 134, false),
    ("S24", "24", 83, false),
    ("D12", "12", 83, true),
    ("D15", "15", 67, true),
];

const JTD15_OUTPUTS: &[Out] = &[
    ("S3V3", "3.3", 3000, false),
    ("S05", "5", 3000, false),
    ("S12", "12", 1250, false),
    ("S15", "15", 1000, false),
    ("D05", "5", 1500, true),
    ("D12", "12", 625, true),
    ("D15", "15", 500, true),
];

const JTD20_OUTPUTS: &[Out] = &[
    ("S3V3", "3.3", 5500, false),
    ("S05", "5", 4000, false),
    ("S12", "12", 1670, false),
    ("S15", "15", 1330, false),
    ("D05", "5", 2000, true),
    ("D12", "12", 835, true),
    ("D15", "15", 665, true),
];

const JTE_OUTPUTS: &[Out] = &[
    ("D03", "3.3", 909, true),
    ("D05", "5", 600, true),
    ("D12", "12", 250, true),
    ("D15", "15", 200, true),
    ("D24", "24", 125, true),
];

const ISU_REMOTE: &str = "remote off by current into pin 2, ";
const JTD_REMOTE: &str = "remote on/off, ";
const ISU_INSULATION: &str =
    "functional insulation, isolation tests 1500VDC (60s) and 1800VDC (1s)";
const JTD_INSULATION: &str = "functional insulation, 3000VDC isolation test (60s)";

const JTD_SINGLE: Layout = layout(JTD_STEM, BRICK, JTD_SINGLE_PINS, UNGROUPED);
const JTD_DUAL: Layout = layout(JTD_STEM, BRICK, JTD_DUAL_PINS, UNGROUPED);
/// The imported JTE0624D models all have dual outputs.
const JTE_DUAL: Layout = layout(JTE_STEM, DIP, JTE_DUAL_PINS, JTE_DUAL_GROUPS);

const FAMILIES: [Family; 4] = [
    Family {
        series: "ISU02",
        remote: ISU_REMOTE,
        insulation: ISU_INSULATION,
        inputs: ISU_INPUTS,
        outputs: ISU_OUTPUTS,
        single: layout(ISU_STEM, SMD, ISU_SINGLE_PINS, UNGROUPED),
        dual: layout(ISU_STEM, SMD, ISU_DUAL_PINS, ISU_DUAL_GROUPS),
    },
    Family {
        series: "JTD15",
        remote: JTD_REMOTE,
        insulation: JTD_INSULATION,
        inputs: WIDE_INPUTS,
        outputs: JTD15_OUTPUTS,
        single: JTD_SINGLE,
        dual: JTD_DUAL,
    },
    Family {
        series: "JTD20",
        remote: JTD_REMOTE,
        insulation: JTD_INSULATION,
        inputs: WIDE_INPUTS,
        outputs: JTD20_OUTPUTS,
        single: JTD_SINGLE,
        dual: JTD_DUAL,
    },
    Family {
        series: "JTE06",
        remote: "",
        insulation: "1500VDC isolation",
        inputs: JTE_INPUTS,
        outputs: JTE_OUTPUTS,
        single: JTE_DUAL,
        dual: JTE_DUAL,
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
                    name: format!("{}{}{}", family.series, input.0, out.0),
                    input,
                    out,
                    family,
                })
            })
        })
        .collect()
}

fn in_scope(name: &str) -> bool {
    ["ISU02", "JTD15", "JTD20", "JTE0624D"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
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
        series,
        remote,
        insulation,
        ..
    } = row.family;
    let trim = if row.trimmed() { "trim ±10%, " } else { "" };
    let package = row.layout().package;
    format!(
        "XP Power {series} series regulated DC/DC converter, {low}-{high}VDC input ({nominal}V nominal), {output}, {trim}{remote}{insulation}, {package}"
    )
}

fn keywords(row: &Row) -> String {
    let rails = if row.out.3 { "dual" } else { "single" };
    let remote = if row.family.remote.is_empty() {
        ""
    } else {
        " remote"
    };
    let trim = if row.trimmed() { " trim" } else { "" };
    format!("XP Power isolated DC/DC regulated {rails}{remote}{trim}")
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
    let sheet = format!("{SHEETS}{}.pdf", row.family.series);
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
    check_layout(item, layout.pins, saved, layout.groups, FRAME)
}

fn check_owned(items: &[Item], names: &BTreeSet<&str>) {
    for item in items {
        let name: &str = &item.name;
        if in_scope(name) {
            assert!(
                names.contains(name),
                "{name} is not in the XP Power regulated tables"
            );
        }
    }
}

fn check_families() {
    for family in &FAMILIES {
        let series = family.series;
        assert_eq!(series, series.to_uppercase(), "{series} datasheet key");
        for layout in [&family.single, &family.dual] {
            for group in layout.groups {
                assert!(group.is_sorted(), "{series} pad group order");
            }
        }
    }
}

fn check_matrix(rows: &[Row], names: &BTreeSet<&str>) {
    assert_eq!(names.len(), rows.len(), "duplicate XP Power rows");
    assert_eq!(names.len(), COUNT);
    assert!(
        names.iter().all(|name| in_scope(name)),
        "XP Power row outside scope"
    );
    assert!(
        rows.iter()
            .all(|row| row.out.0.starts_with('D') == row.out.3),
        "XP Power rail code"
    );
    let duals = rows.iter().filter(|row| row.out.3).count();
    assert_eq!(duals, DUALS, "dual XP Power rows");
    let trimmed: Vec<&Row> = rows.iter().filter(|row| row.trimmed()).collect();
    assert_eq!(trimmed.len(), TRIMMED, "trimmed XP Power rows");
    assert!(
        trimmed.iter().all(|row| !row.out.3),
        "trim on a dual XP Power row"
    );
    let counts = [("ISU02", 18), ("JTD15", 14), ("JTD20", 14), ("JTE06", 5)];
    for (series, count) in counts {
        let found = rows
            .iter()
            .filter(|row| row.family.series == series)
            .count();
        assert_eq!(found, count, "{series} XP Power rows");
    }
}

#[test]
fn xp_power_regulated_matrix_is_complete() -> Result<(), String> {
    check_families();
    let rows = rows();
    let names: BTreeSet<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    check_matrix(&rows, &names);
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_DCDC_Isolated.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("xp_regulated.tsm");
    for row in &rows {
        check_row(&items, row, &saved)?;
    }
    check_owned(&items, &names);
    Ok(())
}
