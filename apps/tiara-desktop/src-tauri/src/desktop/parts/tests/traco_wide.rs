//! Traco Power TEL 12, TEL 12WI, TMR 1 and TMR 1SM isolated converters, checked
//! against the selection, isolation and pin tables in Traco's datasheets.

use std::collections::BTreeSet;

use super::isolated_converter::{Frame, check_layout};

use super::enabled_ldo::Pin;
use super::*;

const LIBRARY: &str = "Converter_DCDC";
const SHEETS: &str = "https://www.tracopower.com/products/";
const COUNT: usize = 74;
const TEST: &str = "1500VDC";

/// Pin 8 is a hidden no-connect on single outputs.
const TEL12_SINGLE_PINS: &[Pin] = &[
    ("1", "VIN-", "power_in", false),
    ("8", "NC", "no_connect", true),
    ("9", "VOUT+", "power_out", false),
    ("10", "VOUT-", "power_out", false),
    ("16", "VIN+", "power_in", false),
];

/// Pin 8 carries the common output on dual outputs.
const TEL12_DUAL_PINS: &[Pin] = &[
    ("1", "VIN-", "power_in", false),
    ("8", "COMMON", "power_out", false),
    ("9", "VOUT+", "power_out", false),
    ("10", "VOUT-", "power_out", false),
    ("16", "VIN+", "power_in", false),
];

const TMR1_SINGLE_PINS: &[Pin] = &[
    ("1", "-VIN", "power_in", false),
    ("2", "+VIN", "power_in", false),
    ("4", "+VOUT", "power_out", false),
    ("6", "-VOUT", "power_out", false),
];

const TMR1_DUAL_PINS: &[Pin] = &[
    ("1", "-VIN", "power_in", false),
    ("2", "+VIN", "power_in", false),
    ("4", "+VOUT", "power_out", false),
    ("5", "Common", "power_out", false),
    ("6", "-VOUT", "power_out", false),
];

/// Pins 6 and 7 are hidden no-connect terminals.
const TMR1SM_SINGLE_PINS: &[Pin] = &[
    ("1", "-VIN", "power_in", false),
    ("2", "Remote_on/off", "input", false),
    ("6", "NC", "no_connect", true),
    ("7", "NC", "no_connect", true),
    ("8", "+VOUT", "power_out", false),
    ("9", "-VOUT", "power_out", false),
    ("14", "+VIN", "power_in", false),
];

/// The common output is a native stack of pins 6 and 9, with 6 hidden.
const TMR1SM_DUAL_PINS: &[Pin] = &[
    ("1", "-VIN", "power_in", false),
    ("2", "Remote_on/off", "input", false),
    ("6", "Common", "passive", true),
    ("7", "-VOUT", "power_out", false),
    ("8", "+VOUT", "power_out", false),
    ("9", "Common", "power_out", false),
    ("14", "+VIN", "power_in", false),
];

/// Output code, volts, maximum milliamps per rail and whether the output is dual.
type Out = (&'static str, &'static str, u16, bool);

/// Nominal input volts with the low and high ends of its range.
type Input = (u8, &'static str, &'static str);

/// A footprint, package and pinout, with the pin columns of the standard body.
struct Layout {
    stem: &'static str,
    package: &'static str,
    pins: &'static [Pin],
    /// The pad showing the numbers of a native stack.
    stack: Option<&'static str>,
    frame: Frame,
}

struct Family {
    prefix: &'static str,
    suffix: &'static str,
    label: &'static str,
    sheet: &'static str,
    watts: u8,
    remote: bool,
    /// The 1 s isolation test, where the datasheet states one.
    pulse: Option<&'static str>,
    inputs: &'static [Input],
    outputs: &'static [Out],
    single: Layout,
    dual: Layout,
}

const TEL12_SINGLE: Layout = Layout {
    stem: "Converter_DCDC_TRACO_TEL12-xxxx_THT",
    package: "DIP-16",
    pins: TEL12_SINGLE_PINS,
    stack: None,
    frame: Frame {
        left: -5,
        right: 5,
        top: 2,
    },
};

const TEL12_DUAL: Layout = Layout {
    stem: "Converter_DCDC_TRACO_TEL12-xxxx_THT",
    package: "DIP-16",
    pins: TEL12_DUAL_PINS,
    stack: None,
    frame: Frame {
        left: -5,
        right: 5,
        top: 2,
    },
};

const TEL12_INPUTS: &[Input] = &[(12, "9", "18"), (24, "18", "36"), (48, "36", "75")];

const WIDE_INPUTS: &[Input] = &[(24, "9", "36"), (48, "18", "75")];

const TMR1_INPUTS: &[Input] = &[
    (5, "4.5", "9"),
    (12, "9", "18"),
    (24, "18", "36"),
    (48, "36", "75"),
];

const TEL12_OUTPUTS: &[Out] = &[
    ("11", "5.1", 2400, false),
    ("12", "12", 1000, false),
    ("13", "15", 800, false),
    ("15", "24", 500, false),
    ("22", "12", 500, true),
    ("23", "15", 400, true),
];

const TMR1_OUTPUTS: &[Out] = &[
    ("11", "5", 200, false),
    ("12", "12", 83, false),
    ("13", "15", 67, false),
    ("15", "24", 42, false),
    ("22", "12", 42, true),
    ("23", "15", 33, true),
];

const TMR1SM_OUTPUTS: &[Out] = &[
    ("11", "5", 200, false),
    ("12", "12", 83, false),
    ("13", "15", 67, false),
    ("22", "12", 42, true),
    ("23", "15", 33, true),
];

static FAMILIES: [Family; 4] = [
    Family {
        prefix: "TEL12-",
        suffix: "",
        label: "TEL 12",
        sheet: "tel12",
        watts: 12,
        remote: false,
        pulse: Some("1800VDC"),
        inputs: TEL12_INPUTS,
        outputs: TEL12_OUTPUTS,
        single: TEL12_SINGLE,
        dual: TEL12_DUAL,
    },
    Family {
        prefix: "TEL12-",
        suffix: "WI",
        label: "TEL 12WI",
        sheet: "tel12wi",
        watts: 12,
        remote: false,
        pulse: Some("1800VDC"),
        inputs: WIDE_INPUTS,
        outputs: TEL12_OUTPUTS,
        single: TEL12_SINGLE,
        dual: TEL12_DUAL,
    },
    Family {
        prefix: "TMR_1-",
        suffix: "",
        label: "TMR 1",
        sheet: "tmr1",
        watts: 1,
        remote: false,
        pulse: None,
        inputs: TMR1_INPUTS,
        outputs: TMR1_OUTPUTS,
        single: Layout {
            stem: "Converter_DCDC_TRACO_TMR-1-xxxx_Single_THT",
            package: "SIP-6",
            pins: TMR1_SINGLE_PINS,
            stack: None,
            frame: Frame {
                left: -5,
                right: 5,
                top: 2,
            },
        },
        dual: Layout {
            stem: "Converter_DCDC_TRACO_TMR-1-xxxx_Dual_THT",
            package: "SIP-6",
            pins: TMR1_DUAL_PINS,
            stack: None,
            frame: Frame {
                left: -5,
                right: 5,
                top: 2,
            },
        },
    },
    Family {
        prefix: "TMR_1-",
        suffix: "SM",
        label: "TMR 1SM",
        sheet: "tmr1sm",
        watts: 1,
        remote: true,
        pulse: None,
        inputs: TMR1_INPUTS,
        outputs: TMR1SM_OUTPUTS,
        single: Layout {
            stem: "Converter_DCDC_TRACO_TMR-1SM_SMD",
            package: "SMD-14",
            pins: TMR1SM_SINGLE_PINS,
            stack: None,
            frame: Frame {
                left: -8,
                right: 5,
                top: 2,
            },
        },
        dual: Layout {
            stem: "Converter_DCDC_TRACO_TMR-1SM_SMD",
            package: "SMD-14",
            pins: TMR1SM_DUAL_PINS,
            stack: Some("9"),
            frame: Frame {
                left: -7,
                right: 7,
                top: 2,
            },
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
    name.starts_with("TEL12-") || name.starts_with("TMR_1-")
}

fn isolation(family: &Family) -> String {
    family.pulse.map_or_else(
        || format!("{TEST} isolation test (60s)"),
        |pulse| format!("isolation tests {TEST} (60s) and {pulse} (1s)"),
    )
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
    let control = if row.family.remote {
        "remote on/off, "
    } else {
        ""
    };
    let isolation = isolation(row.family);
    let package = row.layout().package;
    format!(
        "Traco {label} {watts}W series regulated DC/DC converter, {low}-{high}V input, {output}, {control}{isolation}, {package}"
    )
}

fn keywords(row: &Row) -> String {
    let rails = if row.out.3 { "dual" } else { "single" };
    let tail = if row.family.remote { " remote" } else { "" };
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
        Some("9") => &[&["6", "9"]],
        Some(other) => return Err(format!("{name} unexpected stack on {other}")),
        None => &[],
    };
    check_layout(item, layout.pins, saved, groups, layout.frame)
}

fn check_matrix(rows: &[Row], names: &BTreeSet<&str>) {
    assert_eq!(names.len(), rows.len(), "duplicate Traco rows");
    assert_eq!(names.len(), COUNT);
    assert!(
        names.iter().all(|name| in_scope(name)),
        "Traco row outside scope"
    );
    let counts = [
        ("TEL12-", "", 18),
        ("TEL12-", "WI", 12),
        ("TMR_1-", "", 24),
        ("TMR_1-", "SM", 20),
    ];
    for (prefix, suffix, count) in counts {
        let found = rows
            .iter()
            .filter(|row| row.family.prefix == prefix && row.family.suffix == suffix)
            .count();
        assert_eq!(found, count, "{prefix}xxxx{suffix} Traco rows");
    }
    let stacked = rows
        .iter()
        .filter(|row| row.layout().stack.is_some())
        .count();
    assert_eq!(stacked, 8, "TMR 1SM dual rows with a stacked common");
}

fn check_set(items: &[Item], names: &BTreeSet<&str>) {
    let library: Vec<&str> = items
        .iter()
        .map(|item| item.name.as_str())
        .filter(|name| in_scope(name))
        .collect();
    let unique: BTreeSet<&str> = library.iter().copied().collect();
    assert_eq!(
        unique.len(),
        library.len(),
        "duplicate Traco TEL 12 or TMR 1 symbols"
    );
    assert_eq!(&unique, names, "Traco TEL 12 and TMR 1 symbols");
}

#[test]
fn traco_tel12_tmr1_matrix_is_complete() -> Result<(), String> {
    let rows = rows();
    let names: BTreeSet<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    check_matrix(&rows, &names);
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_DCDC_Isolated.kicad_sym");
    let items = files::load(&path, None)?;
    check_set(&items, &names);
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("traco_wide.tsm");
    for row in &rows {
        check_row(&items, row, &saved)?;
    }
    Ok(())
}
