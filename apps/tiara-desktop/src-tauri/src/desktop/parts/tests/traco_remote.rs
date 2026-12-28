//! Traco Power TDU 1, TMR 10WIR and TMR 2WI converters, checked against the
//! selection and pin tables in Traco's datasheets (tracopower.com).

use std::collections::BTreeSet;

use super::enabled_ldo::Pin;
use super::*;

const LIBRARY: &str = "Converter_DCDC";
const SHEETS: &str = "https://www.tracopower.com/products/";
const COUNT: usize = 47;
/// TMR 10WIR code 72 is the 110 V nominal group with a 3000 VDC test for 60 s.
const HIGH_LINE: usize = 8;

const TDU1_PINS: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("4", "+Vin", "power_in", false),
    ("5", "+Vout", "power_out", false),
    ("7", "-Vout", "power_out", false),
];

const TMR10_SINGLE: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("2", "+Vin", "power_in", false),
    ("3", "Remote", "input", false),
    ("6", "+Vout", "power_out", false),
    ("7", "-Vout", "power_out", false),
    ("8", "NC", "no_connect", true),
    ("9", "Case", "no_connect", true),
    ("10", "Case", "no_connect", true),
];

const TMR10_DUAL: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("2", "+Vin", "power_in", false),
    ("3", "Remote", "input", false),
    ("6", "+Vout", "power_out", false),
    ("7", "Com", "power_out", false),
    ("8", "-Vout", "power_out", false),
    ("9", "Case", "no_connect", true),
    ("10", "Case", "no_connect", true),
];

const TMR2_SINGLE: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("2", "+Vin", "power_in", false),
    ("6", "+Vout", "power_out", false),
    ("8", "NC", "no_connect", true),
    ("3", "Remote", "input", false),
    ("7", "NC", "no_connect", true),
    ("9", "-Vout", "power_out", false),
];

const TMR2_DUAL: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("2", "+Vin", "power_in", false),
    ("6", "+Vout", "power_out", false),
    ("3", "Remote", "input", false),
    ("7", "Com", "power_out", false),
    ("8", "NC", "no_connect", true),
    ("9", "-Vout", "power_out", false),
];

/// Input code, nominal volts, range limits and the 60 s isolation test voltage.
type Input = (u8, u8, &'static str, &'static str, u16);

/// Output code, volts, maximum milliamps per rail and whether the output is dual.
type Out = (&'static str, &'static str, u16, bool);

/// Isolation tests with the units and durations the datasheets state.
#[derive(Clone, Copy)]
enum Isolation {
    /// A 60 s VDC test and a 1 s VDC test.
    Dc { flash: u16 },
    /// A 60 s input-to-output VDC test.
    Io,
    /// A 60 s VAC test.
    Ac,
}

impl Isolation {
    fn text(self, test: u16) -> String {
        match self {
            Self::Dc { flash } => format!("isolation tests {test}VDC (60s) and {flash}VDC (1s)"),
            Self::Io => format!("{test}VDC I/O isolation test (60s)"),
            Self::Ac => format!("{test}VAC isolation test (60s)"),
        }
    }
}

struct Family {
    prefix: &'static str,
    suffix: &'static str,
    label: &'static str,
    sheet: &'static str,
    watts: u8,
    regulation: &'static str,
    railway: bool,
    remote: bool,
    nrnd: bool,
    isolation: Isolation,
    inputs: &'static [Input],
    outputs: &'static [Out],
    single: &'static [Pin],
    dual: &'static [Pin],
    stem: &'static str,
    package: &'static str,
}

const TMR10_OUTPUTS: &[Out] = &[
    ("10", "3.3", 2500, false),
    ("11", "5", 2000, false),
    ("12", "12", 840, false),
    ("13", "15", 670, false),
    ("15", "24", 420, false),
    ("21", "5", 1000, true),
    ("22", "12", 420, true),
    ("23", "15", 336, true),
];

const TMR2_OUTPUTS: &[Out] = &[
    ("10", "3.3", 500, false),
    ("11", "5", 400, false),
    ("12", "12", 167, false),
    ("13", "15", 134, false),
    ("21", "5", 200, true),
    ("22", "12", 83, true),
    ("23", "15", 67, true),
];

const FAMILIES: [Family; 3] = [
    Family {
        prefix: "TDU1-",
        suffix: "",
        label: "TDU 1",
        sheet: "tdu1",
        watts: 1,
        regulation: "unregulated",
        railway: false,
        remote: false,
        nrnd: false,
        isolation: Isolation::Dc { flash: 1800 },
        inputs: &[
            (5, 5, "4.5", "5.5", 1500),
            (12, 12, "10.8", "13.2", 1500),
            (24, 24, "21.6", "26.4", 1500),
        ],
        outputs: &[
            ("11", "5", 200, false),
            ("12", "12", 84, false),
            ("13", "15", 67, false),
        ],
        single: TDU1_PINS,
        dual: &[],
        stem: "Converter_DCDC_TRACO_TDU1-xxxx_THT",
        package: "DIP-8",
    },
    Family {
        prefix: "TMR10-",
        suffix: "WIR",
        label: "TMR 10WIR",
        sheet: "tmr10wir",
        watts: 10,
        regulation: "regulated",
        railway: true,
        remote: true,
        nrnd: false,
        isolation: Isolation::Io,
        inputs: &[
            (24, 24, "9", "36", 2250),
            (48, 48, "18", "75", 2250),
            (72, 110, "40", "160", 3000),
        ],
        outputs: TMR10_OUTPUTS,
        single: TMR10_SINGLE,
        dual: TMR10_DUAL,
        stem: "Converter_DCDC_TRACO_TMR10-24xxWIR_48xxWIR_72xxWIR_THT",
        package: "SIP-8",
    },
    Family {
        prefix: "TMR2-",
        suffix: "WI",
        label: "TMR 2WI",
        sheet: "tmr2wi",
        watts: 2,
        regulation: "regulated",
        railway: false,
        remote: true,
        nrnd: true,
        isolation: Isolation::Ac,
        inputs: &[(24, 24, "9", "36", 1500), (48, 48, "18", "75", 1500)],
        outputs: TMR2_OUTPUTS,
        single: TMR2_SINGLE,
        dual: TMR2_DUAL,
        stem: "Converter_DCDC_TRACO_TMR2-xxxxWI_THT",
        package: "SIP-9",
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
    name.starts_with("TDU1-")
        || (name.starts_with("TMR10-") && name.ends_with("WIR"))
        || (name.starts_with("TMR2-") && name.ends_with("WI"))
}

fn description(row: &Row) -> String {
    let family = row.family;
    let (_, _, low, high, test) = row.input;
    let (_, volts, ma, dual) = row.out;
    let output = if dual {
        format!("±{volts}V output at {ma}mA max per rail")
    } else {
        format!("{volts}V output at {ma}mA max")
    };
    let railway = if family.railway { " railway" } else { "" };
    let remote = if family.remote { "remote on/off, " } else { "" };
    let lifecycle = if family.nrnd {
        ", not recommended for new designs"
    } else {
        ""
    };
    format!(
        "Traco {} {}W series {}{railway} DC/DC converter, {low}-{high}V input, {output}, {remote}{}{lifecycle}, {}",
        family.label,
        family.watts,
        family.regulation,
        family.isolation.text(test),
        family.package
    )
}

fn keywords(row: &Row) -> String {
    let family = row.family;
    let rails = if row.out.3 { "dual" } else { "single" };
    let remote = if family.remote { " remote" } else { "" };
    let railway = if family.railway {
        " railway 50155 50121-3-2 62368-1"
    } else {
        ""
    };
    let lifecycle = if family.nrnd { " NRND" } else { "" };
    format!(
        "Traco isolated DC/DC {} {rails}{remote}{railway}{lifecycle}",
        family.regulation
    )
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
    let footprint = format!("{LIBRARY}:{}", family.stem);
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
        ("ki_fp_filters", family.stem),
    ];
    for (field, value) in expected {
        assert_eq!(symbol.field(field), value, "{name} {field}");
    }
    let pins = if row.out.3 {
        family.dual
    } else {
        family.single
    };
    if pins.is_empty() {
        return Err(format!("{name} has no pin table"));
    }
    super::isolated_converter::check_isolated(item, pins, saved)
}

fn check_owned(items: &[Item], names: &BTreeSet<&str>) {
    for item in items {
        let name: &str = &item.name;
        if in_scope(name) {
            assert!(
                names.contains(name),
                "{name} is not in the Traco TDU 1, TMR 10WIR or TMR 2WI tables"
            );
        }
    }
}

fn check_pins() {
    for family in &FAMILIES {
        for &(number, name, role, hidden) in family.single.iter().chain(family.dual) {
            assert_eq!(
                hidden,
                role == "no_connect",
                "{} pin {number} {name}",
                family.label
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
    for row in rows
        .iter()
        .filter(|row| row.input.0 == 72 || row.input.4 == 3000)
    {
        assert_eq!(row.family.prefix, "TMR10-", "{} 3000VDC test", row.name);
        assert_eq!(
            (row.input.1, row.input.4),
            (110, 3000),
            "{} input code 72",
            row.name
        );
    }
    let high = rows.iter().filter(|row| row.input.4 == 3000).count();
    assert_eq!(high, HIGH_LINE, "3000VDC Traco rows");
    assert!(
        rows.iter()
            .all(|row| !row.out.3 || !row.family.dual.is_empty()),
        "dual Traco rows need a dual pin table"
    );
    let nrnd = rows.iter().filter(|row| row.family.nrnd).count();
    assert_eq!(nrnd, 14, "TMR 2WI rows are not recommended for new designs");
}

#[test]
fn traco_tdu1_tmr_remote_matrix_is_complete() -> Result<(), String> {
    let rows = rows();
    let names: BTreeSet<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    check_matrix(&rows, &names);
    check_pins();
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_DCDC_Isolated.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("traco_remote.tsm");
    for row in &rows {
        check_row(&items, row, &saved)?;
    }
    check_owned(&items, &names);
    Ok(())
}
