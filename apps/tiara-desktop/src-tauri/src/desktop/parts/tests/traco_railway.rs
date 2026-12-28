//! Traco Power TEN 20WIN industrial converters and TEN 30UIR, THN 10UIR,
//! THN 15UIR, TEP 150UIR and TEP 200UIR railway converters, checked against
//! the selection, isolation, trim and pin tables in Traco's datasheets.

use std::collections::BTreeSet;

use super::enabled_ldo::Pin;
use super::isolated_converter::{Frame, check_layout};
use super::*;

const LIBRARY: &str = "Converter_DCDC";
const SHEETS: &str = "https://www.tracopower.com/";
const COUNT: usize = 64;
const REINFORCED: usize = 10;
const TRIMMED: usize = 44;

/// The trim terminal on pin 4 is passive.
const TEN20_SINGLE_PINS: &[Pin] = &[
    ("1", "VIN+", "power_in", false),
    ("2", "VIN-", "power_in", false),
    ("3", "VOUT+", "power_out", false),
    ("4", "TRIM", "passive", false),
    ("5", "VOUT-", "power_out", false),
    ("6", "ON/~{OFF}", "input", false),
];

/// The common output takes pad 4 in place of the trim terminal.
const TEN20_DUAL_PINS: &[Pin] = &[
    ("1", "VIN+", "power_in", false),
    ("2", "VIN-", "power_in", false),
    ("3", "VOUT+", "power_out", false),
    ("4", "CM", "power_out", false),
    ("5", "VOUT-", "power_out", false),
    ("6", "ON/~{OFF}", "input", false),
];

/// The bus terminal is on pin 3 and the trim terminal on pin 7.
const TEN30_SINGLE_PINS: &[Pin] = &[
    ("1", "+Vin", "power_in", false),
    ("2", "-Vin", "power_in", false),
    ("3", "BUS", "passive", false),
    ("4", "Remote", "input", false),
    ("5", "+Vout", "power_out", false),
    ("6", "-Vout", "power_out", false),
    ("7", "Trim", "passive", false),
];

const TEN30_DUAL_PINS: &[Pin] = &[
    ("1", "+Vin", "power_in", false),
    ("2", "-Vin", "power_in", false),
    ("3", "BUS", "passive", false),
    ("4", "Remote", "input", false),
    ("5", "+Vout", "power_out", false),
    ("6", "Com", "power_out", false),
    ("7", "-Vout", "power_out", false),
];

/// The bus terminal is on pin 1 and the trim terminal on pin 6.
const THN_SINGLE_PINS: &[Pin] = &[
    ("1", "BUS", "passive", false),
    ("2", "+Vin", "power_in", false),
    ("3", "-Vin", "power_in", false),
    ("4", "Remote", "input", false),
    ("5", "+Vout", "power_out", false),
    ("6", "Trim", "passive", false),
    ("7", "-Vout", "power_out", false),
];

const THN_DUAL_PINS: &[Pin] = &[
    ("1", "BUS", "passive", false),
    ("2", "+Vin", "power_in", false),
    ("3", "-Vin", "power_in", false),
    ("4", "Remote", "input", false),
    ("5", "+Vout", "power_out", false),
    ("6", "Com", "power_out", false),
    ("7", "-Vout", "power_out", false),
];

/// Pin 12 is the one case terminal shared by all four mounting pads.
const TEP_PINS: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("2", "BUS", "passive", false),
    ("3", "Remote", "input", false),
    ("4", "+Vin", "power_in", false),
    ("5", "-Vout", "power_out", false),
    ("6", "-Sense", "input", false),
    ("7", "Trim", "passive", false),
    ("8", "+Sense", "input", false),
    ("9", "+Vout", "power_out", false),
    ("10", "UVLO", "passive", false),
    ("11", "Pulse_Out", "output", false),
    ("12", "Case", "passive", false),
];

const TWO_BY_ONE: &str = "2x1 inch";
const ONE_BY_ONE: &str = "1x1 inch";
const HALF_BRICK: &str = "Half-Brick";

/// Description features printed between remote on/off and the insulation.
const PLAIN: &str = "";
const BUS: &str = "BUS, ";
const BRICK: &str = "sense, UVLO, BUS to -Vin requires 150µF/200V, ";

const TRIM_10: Option<&str> = Some("±10%");
const TRIM_20: Option<&str> = Some("-10% to +20%");

/// Output code, volts, maximum milliamps per rail, dual output and trim range.
type Out = (&'static str, &'static str, u16, bool, Option<&'static str>);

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
    /// Functional insulation with a 60 s test.
    Functional { test: &'static str },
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
            Self::Functional { test } => {
                format!("functional insulation, {test} isolation test (60s)")
            }
        }
    }
}

const WIN_INSULATION: Insulation = Insulation::Functional { test: "1600VDC" };
const UIR_INSULATION: Insulation = Insulation::Functional { test: "3000VDC" };
const TEP_INSULATION: Insulation = Insulation::Reinforced {
    working: "166VAC",
    test: "3000VAC",
};

/// A footprint, package, connection frame and the single and dual pinouts.
struct Layout {
    stem: &'static str,
    package: &'static str,
    frame: Frame,
    single: &'static [Pin],
    dual: &'static [Pin],
}

const TEN20_LAYOUT: Layout = Layout {
    stem: "Converter_DCDC_TRACO_TEN20-xxxx_THT",
    package: TWO_BY_ONE,
    frame: Frame {
        left: -5,
        right: 5,
        top: 2,
    },
    single: TEN20_SINGLE_PINS,
    dual: TEN20_DUAL_PINS,
};

const TEN30_LAYOUT: Layout = Layout {
    stem: "Converter_DCDC_TRACO_TEN30-xxxxUIR_THT",
    package: TWO_BY_ONE,
    frame: Frame {
        left: -4,
        right: 4,
        top: 2,
    },
    single: TEN30_SINGLE_PINS,
    dual: TEN30_DUAL_PINS,
};

const THN_LAYOUT: Layout = Layout {
    stem: "Converter_DCDC_TRACO_THN10-xxxxUIR_THT",
    package: ONE_BY_ONE,
    frame: Frame {
        left: -4,
        right: 4,
        top: 2,
    },
    single: THN_SINGLE_PINS,
    dual: THN_DUAL_PINS,
};

/// The half-brick has no dual output.
const TEP_LAYOUT: Layout = Layout {
    stem: "Converter_DCDC_TRACO_TEP150-721xUIR_THT",
    package: HALF_BRICK,
    frame: Frame {
        left: -5,
        right: 5,
        top: 4,
    },
    single: TEP_PINS,
    dual: &[],
};

struct Family {
    prefix: &'static str,
    suffix: &'static str,
    label: &'static str,
    sheet: &'static str,
    watts: u8,
    extras: &'static str,
    insulation: Insulation,
    inputs: &'static [Input],
    outputs: &'static [Out],
    layout: Layout,
}

const WIN_INPUTS: &[Input] = &[("24", 24, "9", "36"), ("48", 48, "18", "75")];
const UIR_INPUTS: &[Input] = &[("36", 36, "9", "75"), ("72", 72, "14", "160")];
const TEP_INPUTS: &[Input] = &[("72", 72, "14", "160")];

const TEN20_OUTPUTS: &[Out] = &[
    ("10", "3.3", 5500, false, TRIM_10),
    ("11", "5", 4000, false, TRIM_10),
    ("12", "12", 1670, false, TRIM_10),
    ("13", "15", 1330, false, TRIM_10),
    ("21", "5", 2000, true, None),
    ("22", "12", 833, true, None),
    ("23", "15", 667, true, None),
];

const TEN30_OUTPUTS: &[Out] = &[
    ("11", "5.1", 6000, false, TRIM_10),
    ("12", "12", 2500, false, TRIM_10),
    ("13", "15", 2000, false, TRIM_20),
    ("15", "24", 1250, false, TRIM_20),
    ("22", "12", 1250, true, None),
    ("23", "15", 1000, true, None),
];

const THN10_OUTPUTS: &[Out] = &[
    ("10", "3.3", 3000, false, TRIM_10),
    ("11", "5.1", 2000, false, TRIM_20),
    ("12", "12", 830, false, TRIM_10),
    ("13", "15", 670, false, TRIM_20),
    ("15", "24", 420, false, TRIM_20),
    ("21", "5", 1000, true, None),
    ("22", "12", 416, true, None),
    ("23", "15", 333, true, None),
];

const THN15_OUTPUTS: &[Out] = &[
    ("11", "5.1", 3000, false, TRIM_20),
    ("12", "12", 1250, false, TRIM_10),
    ("13", "15", 1000, false, TRIM_20),
    ("15", "24", 625, false, TRIM_20),
    ("22", "12", 625, true, None),
    ("23", "15", 500, true, None),
];

const TEP150_OUTPUTS: &[Out] = &[
    ("11", "5", 30000, false, Some("4.0-5.5V")),
    ("12", "12", 12500, false, Some("9.6-13.2V")),
    ("13", "15", 10000, false, Some("12.0-16.5V")),
    ("15", "24", 6300, false, Some("19.2-26.4V")),
    ("18", "48", 3200, false, Some("38.4-52.8V")),
];

const TEP200_OUTPUTS: &[Out] = &[
    ("11", "5", 40000, false, Some("4.0-5.5V")),
    ("12", "12", 16800, false, Some("9.6-13.2V")),
    ("13", "15", 13400, false, Some("12.0-16.5V")),
    ("15", "24", 8400, false, Some("19.2-26.4V")),
    ("18", "48", 4200, false, Some("38.4-52.8V")),
];

const FAMILIES: [Family; 6] = [
    Family {
        prefix: "TEN20-",
        suffix: "WIN",
        label: "TEN",
        sheet: "ten20win",
        watts: 20,
        extras: PLAIN,
        insulation: WIN_INSULATION,
        inputs: WIN_INPUTS,
        outputs: TEN20_OUTPUTS,
        layout: TEN20_LAYOUT,
    },
    Family {
        prefix: "TEN30-",
        suffix: "UIR",
        label: "TEN",
        sheet: "ten30uir",
        watts: 30,
        extras: BUS,
        insulation: UIR_INSULATION,
        inputs: UIR_INPUTS,
        outputs: TEN30_OUTPUTS,
        layout: TEN30_LAYOUT,
    },
    Family {
        prefix: "THN10-",
        suffix: "UIR",
        label: "THN",
        sheet: "thn10uir",
        watts: 10,
        extras: BUS,
        insulation: UIR_INSULATION,
        inputs: UIR_INPUTS,
        outputs: THN10_OUTPUTS,
        layout: THN_LAYOUT,
    },
    Family {
        prefix: "THN15-",
        suffix: "UIR",
        label: "THN",
        sheet: "thn15uir",
        watts: 15,
        extras: BUS,
        insulation: UIR_INSULATION,
        inputs: UIR_INPUTS,
        outputs: THN15_OUTPUTS,
        layout: THN_LAYOUT,
    },
    Family {
        prefix: "TEP150-",
        suffix: "UIR",
        label: "TEP",
        sheet: "tep150uir",
        watts: 150,
        extras: BRICK,
        insulation: TEP_INSULATION,
        inputs: TEP_INPUTS,
        outputs: TEP150_OUTPUTS,
        layout: TEP_LAYOUT,
    },
    Family {
        prefix: "TEP200-",
        suffix: "UIR",
        label: "TEP",
        sheet: "tep200uir",
        watts: 200,
        extras: BRICK,
        insulation: TEP_INSULATION,
        inputs: TEP_INPUTS,
        outputs: TEP200_OUTPUTS,
        layout: TEP_LAYOUT,
    },
];

struct Row {
    name: String,
    input: Input,
    out: Out,
    family: &'static Family,
}

impl Row {
    const fn pins(&self) -> &'static [Pin] {
        if self.out.3 {
            self.family.layout.dual
        } else {
            self.family.layout.single
        }
    }

    fn has(&self, name: &str) -> bool {
        self.pins().iter().any(|pin| pin.1 == name)
    }

    fn trim_pin(&self) -> bool {
        self.pins()
            .iter()
            .any(|pin| pin.1.eq_ignore_ascii_case("trim"))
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
    let railway = ["TEN30-", "THN10-", "THN15-", "TEP150-", "TEP200-"]
        .iter()
        .any(|prefix| name.starts_with(prefix));
    (name.starts_with("TEN20-") && name.ends_with("WIN")) || (railway && name.ends_with("UIR"))
}

fn description(row: &Row) -> String {
    let (_, nominal, low, high) = row.input;
    let (_, volts, ma, dual, trim) = row.out;
    let output = if dual {
        format!("±{volts}V output at {ma}mA max per rail")
    } else {
        format!("{volts}V output at {ma}mA max")
    };
    let Family {
        label,
        watts,
        suffix,
        extras,
        insulation,
        layout,
        ..
    } = row.family;
    let trim = trim.map_or_else(String::new, |range| format!("trim {range}, "));
    let insulation = insulation.text();
    let package = layout.package;
    format!(
        "Traco {label} {watts}{suffix} series regulated DC/DC converter, {low}-{high}VDC input ({nominal}V nominal), {output}, {trim}remote on/off, {extras}{insulation}, {package}"
    )
}

fn keywords(row: &Row) -> String {
    let rails = if row.out.3 { "dual" } else { "single" };
    let usage = if row.family.suffix == "UIR" {
        "railway"
    } else {
        "industrial"
    };
    let bus = if row.has("BUS") { " BUS" } else { "" };
    let trim = if row.out.4.is_some() { " trim" } else { "" };
    let sense = if row.has("+Sense") && row.has("UVLO") {
        " sense UVLO"
    } else {
        ""
    };
    format!("Traco isolated DC/DC regulated {rails} remote {usage}{bus}{trim}{sense}")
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
    let layout = &row.family.layout;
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
    check_layout(item, row.pins(), saved, &[], layout.frame)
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
    for row in rows {
        assert!(!row.pins().is_empty(), "{} has no pinout", row.name);
        assert_eq!(row.trim_pin(), row.out.4.is_some(), "{} trim", row.name);
    }
    let reinforced = rows
        .iter()
        .filter(|row| row.family.insulation.reinforced())
        .count();
    assert_eq!(reinforced, REINFORCED, "reinforced Traco rows");
    let trimmed: Vec<&Row> = rows.iter().filter(|row| row.out.4.is_some()).collect();
    assert_eq!(trimmed.len(), TRIMMED, "trimmed Traco rows");
    assert!(
        trimmed.iter().all(|row| !row.out.3),
        "trim on a dual Traco row"
    );
    let counts = [
        ("TEN20-", 14),
        ("TEN30-", 12),
        ("THN10-", 16),
        ("THN15-", 12),
        ("TEP150-", 5),
        ("TEP200-", 5),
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
fn traco_railway_matrix_is_complete() -> Result<(), String> {
    check_families();
    let rows = rows();
    let names: BTreeSet<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    check_matrix(&rows, &names);
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_DCDC_Isolated.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("traco_railway.tsm");
    for row in &rows {
        check_row(&items, row, &saved)?;
    }
    check_owned(&items, &names);
    Ok(())
}
