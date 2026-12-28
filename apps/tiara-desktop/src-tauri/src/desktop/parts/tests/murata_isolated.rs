//! Murata CRE1, MGJ2, MGJ3, NCS1, NMA, NXE1 and NXE2 isolated converters,
//! checked against the selection, isolation and pin tables in Murata's
//! datasheets.

use std::collections::BTreeSet;

use super::enabled_ldo::Pin;
use super::isolated_converter::{Frame, check_layout};
use super::*;

const LIBRARY: &str = "Converter_DCDC";
const PIM: &str = "https://pim.murata.com/asset/pim4/";
const COUNT: usize = 70;

/// Series prefixes that define the scope, with their model counts.
const COUNTS: [(&str, usize); 7] = [
    ("CRE1", 9),
    ("MGJ2", 23),
    ("MGJ3", 3),
    ("NCS1", 6),
    ("NMA", 22),
    ("NXE1", 3),
    ("NXE2", 4),
];

const MIN_LOAD: &str = "10% minimum load";
const REMOTE: &str = "remote control";
const SHORT_TEST: &str = "1s";
const LONG_TEST: &str = "1s production, 60s qualification";
const REGULATED: &str = "regulated ";
const GATE: &str = "gate drive ";

const DIP: &str = "DIP";
const SIP: &str = "SIP";
const SIP4: &str = "SIP-4";
const SMD: &str = "SMD";

const CONFIGURABLE: &str =
    "IGBT +15V/-10V at 120mA, SiC +20V/-5V at 120mA, MOSFET +15V/-5V at 150mA";

const fn frame(top: i32) -> Frame {
    Frame {
        left: -5,
        right: 5,
        top,
    }
}

const CRE1_DIP_PINS: &[Pin] = &[
    ("1", "-VIN", "power_in", false),
    ("4", "+VIN", "power_in", false),
    ("5", "+VOUT", "power_out", false),
    ("7", "-VOUT", "power_out", false),
];

/// Shared by the SC and S3C variants.
const CRE1_SIP_PINS: &[Pin] = &[
    ("1", "-VIN", "power_in", false),
    ("2", "+VIN", "power_in", false),
    ("3", "-VOUT", "power_out", false),
    ("4", "+VOUT", "power_out", false),
];

const MGJ2_PINS: &[Pin] = &[
    ("1", "+VIN", "power_in", false),
    ("2", "-VIN", "power_in", false),
    ("5", "-VOUT", "power_out", false),
    ("6", "0V", "power_out", false),
    ("7", "+VOUT", "power_out", false),
];

/// Pins 7 to 10 are unnamed outputs whose roles follow the chosen
/// configuration.
const MGJ3_PINS: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("3", "~{Dis}/Sync", "input", false),
    ("7", "", "power_out", false),
    ("8", "", "power_out", false),
    ("9", "", "power_out", false),
    ("10", "", "power_out", false),
    ("16", "+Vin", "power_in", false),
];

/// Pin 3 is the remote control input.
const NCS1_PINS: &[Pin] = &[
    ("1", "-VIN", "power_in", false),
    ("2", "+VIN", "power_in", false),
    ("3", "Control", "input", false),
    ("6", "+VOUT", "power_out", false),
    ("7", "-VOUT", "power_out", false),
];

/// Pin 7 is a hidden no-connect.
const NMA_DIP_PINS: &[Pin] = &[
    ("1", "VIN-", "power_in", false),
    ("7", "NC", "no_connect", true),
    ("8", "0V", "power_out", false),
    ("9", "VOUT+", "power_out", false),
    ("11", "VOUT-", "power_out", false),
    ("14", "VIN+", "power_in", false),
];

const NMA_SIP_PINS: &[Pin] = &[
    ("1", "VIN+", "power_in", false),
    ("2", "VIN-", "power_in", false),
    ("4", "VOUT-", "power_out", false),
    ("5", "0V", "power_out", false),
    ("6", "VOUT+", "power_out", false),
];

/// Shared by NXE1 and NXE2. Pin 14 is a hidden no-connect.
const NXE_PINS: &[Pin] = &[
    ("1", "-VIN", "power_in", false),
    ("3", "+VIN", "power_in", false),
    ("7", "-VOUT", "power_out", false),
    ("8", "+VOUT", "power_out", false),
    ("14", "NC", "no_connect", true),
];

/// Model input code, nominal input volts and the low and high ends of its range.
type Input = (&'static str, &'static str, &'static str, &'static str);

/// Inputs with a ±10% range.
const TEN_PERCENT: &[Input] = &[
    ("03", "3.3", "2.97", "3.63"),
    ("05", "5", "4.5", "5.5"),
    ("12", "12", "10.8", "13.2"),
    ("15", "15", "13.5", "16.5"),
    ("24", "24", "21.6", "26.4"),
];
const NCS1_INPUTS: &[Input] = &[("12", "12", "4.5", "18"), ("24", "24", "9", "36")];
const MGJ3_INPUTS: &[Input] = &[
    ("05", "5", "4.5", "9"),
    ("12", "12", "9", "18"),
    ("24", "24", "18", "36"),
];

/// Output volts and maximum milliamps.
enum Rails {
    Single(&'static str, u16),
    /// Equal positive and negative outputs around a common.
    Symmetric(&'static str, u16),
    /// Positive and negative gate drive outputs.
    Split(&'static str, u16, &'static str, u16),
    /// Gate drive outputs selected by pin connections.
    Configurable,
}

impl Rails {
    fn text(&self) -> String {
        match self {
            Self::Single(volts, ma) => format!("{volts}V output at {ma}mA"),
            Self::Symmetric(volts, ma) => format!("±{volts}V output at {ma}mA per rail"),
            Self::Split(high, high_ma, low, low_ma) => {
                format!("+{high}V at {high_ma}mA and -{low}V at {low_ma}mA")
            }
            Self::Configurable => CONFIGURABLE.to_owned(),
        }
    }

    const fn word(&self) -> &'static str {
        match self {
            Self::Single(..) => "single",
            Self::Symmetric(..) | Self::Split(..) => "dual",
            Self::Configurable => "configurable",
        }
    }
}

/// Model output code and its rails.
type Out = (&'static str, Rails);

const ONE_WATT: &[Out] = &[
    ("03", Rails::Single("3.3", 303)),
    ("05", Rails::Single("5", 200)),
    ("12", Rails::Single("12", 83)),
    ("15", Rails::Single("15", 67)),
];
const NXE2_OUTPUTS: &[Out] = &[
    ("05", Rails::Single("5", 400)),
    ("12", Rails::Single("12", 167)),
    ("15", Rails::Single("15", 133)),
];
const NMA_OUTPUTS: &[Out] = &[
    ("05", Rails::Symmetric("5", 100)),
    ("09", Rails::Symmetric("9", 55)),
    ("12", Rails::Symmetric("12", 42)),
    ("15", Rails::Symmetric("15", 33)),
];
const MGJ2_OUTPUTS: &[Out] = &[
    ("1505", Rails::Split("15", 80, "5", 40)),
    ("1509", Rails::Split("15", 80, "8.7", 40)),
    ("1515", Rails::Split("15", 67, "15", 67)),
    ("1709", Rails::Split("17", 80, "9", 80)),
    ("1802", Rails::Split("18", 80, "2.5", 80)),
    ("2003", Rails::Split("20", 80, "3.5", 80)),
    ("2005", Rails::Split("20", 80, "5", 40)),
];
const MGJ3_OUTPUTS: &[Out] = &[("150505", Rails::Configurable)];

/// A model suffix with its package, footprint, pinout and isolation test volts.
struct Variant {
    suffix: &'static str,
    package: &'static str,
    stem: &'static str,
    pins: &'static [Pin],
    isolation: u16,
}

const fn variant(
    suffix: &'static str,
    package: &'static str,
    stem: &'static str,
    pins: &'static [Pin],
    isolation: u16,
) -> Variant {
    Variant {
        suffix,
        package,
        stem,
        pins,
        isolation,
    }
}

const CRE1_VARIANTS: &[Variant] = &[
    variant(
        "DC",
        DIP,
        "Converter_DCDC_Murata_CRE1xxxxxxDC_THT",
        CRE1_DIP_PINS,
        1000,
    ),
    variant(
        "S3C",
        SIP4,
        "Converter_DCDC_Murata_CRE1xxxxxx3C_THT",
        CRE1_SIP_PINS,
        3000,
    ),
    variant(
        "SC",
        SIP4,
        "Converter_DCDC_Murata_CRE1xxxxxxSC_THT",
        CRE1_SIP_PINS,
        1000,
    ),
];
const MGJ2_VARIANTS: &[Variant] = &[variant(
    "SC",
    SIP,
    "Converter_DCDC_Murata_MGJ2DxxxxxxSC_THT",
    MGJ2_PINS,
    5200,
)];
const MGJ3_VARIANTS: &[Variant] = &[variant(
    "MC",
    SMD,
    "Converter_DCDC_Murata_MGJ3",
    MGJ3_PINS,
    5200,
)];
const NCS1_VARIANTS: &[Variant] = &[variant(
    "SC",
    SIP,
    "Converter_DCDC_Murata_NCS1SxxxxSC_THT",
    NCS1_PINS,
    1000,
)];
const NMA_VARIANTS: &[Variant] = &[
    variant(
        "DC",
        DIP,
        "Converter_DCDC_Murata_NMAxxxxDC_THT",
        NMA_DIP_PINS,
        1000,
    ),
    variant(
        "SC",
        SIP,
        "Converter_DCDC_Murata_NMAxxxxSC_THT",
        NMA_SIP_PINS,
        1000,
    ),
];
const NXE_VARIANTS: &[Variant] = &[variant(
    "MC",
    SMD,
    "Converter_DCDC_Murata_NXExSxxxxMC_SMD",
    NXE_PINS,
    3000,
)];

/// A series with its description wording and its models as short codes:
/// input code, output code and variant suffix after the prefix.
struct Family {
    series: &'static str,
    prefix: &'static str,
    power: u8,
    kind: &'static str,
    feature: &'static str,
    test: &'static str,
    top: i32,
    inputs: &'static [Input],
    outputs: &'static [Out],
    variants: &'static [Variant],
    models: &'static [&'static str],
}

static FAMILIES: [Family; 7] = [
    Family {
        series: "CRE1",
        prefix: "CRE1S",
        power: 1,
        kind: "",
        feature: MIN_LOAD,
        test: SHORT_TEST,
        top: 2,
        inputs: TEN_PERCENT,
        outputs: ONE_WATT,
        variants: CRE1_VARIANTS,
        models: &[
            "0305S3C", "0505DC", "0505S3C", "0505SC", "0515SC", "1205SC", "1212SC", "2405SC",
            "2412SC",
        ],
    },
    Family {
        series: "MGJ2",
        prefix: "MGJ2D",
        power: 2,
        kind: GATE,
        feature: MIN_LOAD,
        test: LONG_TEST,
        top: 2,
        inputs: TEN_PERCENT,
        outputs: MGJ2_OUTPUTS,
        variants: MGJ2_VARIANTS,
        models: &[
            "051505SC", "051509SC", "051515SC", "051802SC", "052003SC", "052005SC", "121505SC",
            "121509SC", "121802SC", "122003SC", "122005SC", "151505SC", "151509SC", "151515SC",
            "151802SC", "152003SC", "152005SC", "241505SC", "241509SC", "241709SC", "241802SC",
            "242003SC", "242005SC",
        ],
    },
    Family {
        series: "MGJ3",
        prefix: "MGJ3T",
        power: 3,
        kind: GATE,
        feature: MIN_LOAD,
        test: LONG_TEST,
        top: 3,
        inputs: MGJ3_INPUTS,
        outputs: MGJ3_OUTPUTS,
        variants: MGJ3_VARIANTS,
        models: &["05150505MC", "12150505MC", "24150505MC"],
    },
    Family {
        series: "NCS1",
        prefix: "NCS1S",
        power: 1,
        kind: REGULATED,
        feature: REMOTE,
        test: SHORT_TEST,
        top: 2,
        inputs: NCS1_INPUTS,
        outputs: ONE_WATT,
        variants: NCS1_VARIANTS,
        models: &["1203SC", "1205SC", "1212SC", "2403SC", "2405SC", "2412SC"],
    },
    Family {
        series: "NMA",
        prefix: "NMA",
        power: 1,
        kind: "",
        feature: MIN_LOAD,
        test: SHORT_TEST,
        top: 2,
        inputs: TEN_PERCENT,
        outputs: NMA_OUTPUTS,
        variants: NMA_VARIANTS,
        models: &[
            "0505DC", "0505SC", "0509DC", "0509SC", "0512DC", "0512SC", "0515DC", "0515SC",
            "1205DC", "1205SC", "1209DC", "1209SC", "1212DC", "1212SC", "1215DC", "1215SC",
            "1505DC", "1505SC", "1512DC", "1512SC", "1515DC", "1515SC",
        ],
    },
    Family {
        series: "NXE1",
        prefix: "NXE1S",
        power: 1,
        kind: "",
        feature: MIN_LOAD,
        test: LONG_TEST,
        top: 2,
        inputs: TEN_PERCENT,
        outputs: ONE_WATT,
        variants: NXE_VARIANTS,
        models: &["0303MC", "0305MC", "0505MC"],
    },
    Family {
        series: "NXE2",
        prefix: "NXE2S",
        power: 2,
        kind: "",
        feature: MIN_LOAD,
        test: LONG_TEST,
        top: 2,
        inputs: TEN_PERCENT,
        outputs: NXE2_OUTPUTS,
        variants: NXE_VARIANTS,
        models: &["0505MC", "1205MC", "1212MC", "1215MC"],
    },
];

struct Row {
    name: String,
    family: &'static Family,
    input: &'static Input,
    out: &'static Out,
    variant: &'static Variant,
}

/// Splits a short code into its input, output and variant rows.
fn parse(family: &'static Family, code: &'static str) -> Result<Row, String> {
    let fail = || format!("{}{code} cannot be read", family.prefix);
    let (input_code, rest) = code.split_at_checked(2).ok_or_else(fail)?;
    let input = family
        .inputs
        .iter()
        .find(|input| input.0 == input_code)
        .ok_or_else(fail)?;
    let (out, suffix) = family
        .outputs
        .iter()
        .find_map(|out| rest.strip_prefix(out.0).map(|suffix| (out, suffix)))
        .ok_or_else(fail)?;
    let variant = family
        .variants
        .iter()
        .find(|variant| variant.suffix == suffix)
        .ok_or_else(fail)?;
    Ok(Row {
        name: format!("{}{code}", family.prefix),
        family,
        input,
        out,
        variant,
    })
}

fn rows() -> Result<Vec<Row>, String> {
    FAMILIES
        .iter()
        .flat_map(|family| family.models.iter().map(move |&code| parse(family, code)))
        .collect()
}

fn in_scope(name: &str) -> bool {
    COUNTS.iter().any(|(series, _)| name.starts_with(series))
}

fn datasheet(family: &Family) -> String {
    let folder = if family.kind == GATE {
        "isolatedGateDrivePower"
    } else {
        "isolatedDCDCconverter"
    };
    format!(
        "{PIM}{folder}/KDC_{}_PDF_{}",
        family.series,
        folder.to_uppercase()
    )
}

fn description(row: &Row) -> String {
    let Family {
        series,
        power,
        kind,
        feature,
        test,
        ..
    } = row.family;
    let (_, nominal, low, high) = row.input;
    let output = row.out.1.text();
    let Variant {
        package, isolation, ..
    } = row.variant;
    format!(
        "Murata {series} series isolated {power}W {kind}DC/DC converter, {low}-{high}VDC input ({nominal}V nominal), {output}, {feature}, {isolation}VDC isolation test ({test}), {package}"
    )
}

fn keywords(row: &Row) -> String {
    let kind = row.family.kind;
    let rails = row.out.1.word();
    let remote = if row.family.feature == REMOTE {
        " remote"
    } else {
        ""
    };
    format!("Murata isolated DC/DC {kind}{rails}{remote}")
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
    let variant = row.variant;
    let footprint = format!("{LIBRARY}:{}", variant.stem);
    let sheet = datasheet(row.family);
    let desc = description(row);
    let keys = keywords(row);
    let expected = [
        ("Reference", "U"),
        ("Value", name),
        ("Footprint", footprint.as_str()),
        ("Datasheet", sheet.as_str()),
        ("Description", desc.as_str()),
        ("ki_keywords", keys.as_str()),
        ("ki_fp_filters", variant.stem),
    ];
    for (field, value) in expected {
        assert_eq!(symbol.field(field), value, "{name} {field}");
    }
    check_layout(item, variant.pins, saved, &[], frame(row.family.top))
}

fn check_owned(items: &[Item], names: &BTreeSet<&str>) {
    for item in items {
        let name: &str = &item.name;
        if in_scope(name) {
            assert!(
                names.contains(name),
                "{name} is not in the Murata isolated tables"
            );
        }
    }
}

fn check_families() {
    for family in &FAMILIES {
        let series = family.series;
        assert!(
            COUNTS.iter().any(|&(scoped, _)| scoped == series),
            "{series} outside scope"
        );
        assert!(family.prefix.starts_with(series), "{series} prefix");
        let suffixes: BTreeSet<&str> = family.variants.iter().map(|v| v.suffix).collect();
        assert_eq!(suffixes.len(), family.variants.len(), "{series} variants");
    }
}

fn check_matrix(rows: &[Row], names: &BTreeSet<&str>) {
    assert_eq!(names.len(), rows.len(), "duplicate Murata rows");
    assert_eq!(names.len(), COUNT, "Murata rows");
    assert!(
        names.iter().all(|name| in_scope(name)),
        "Murata row outside scope"
    );
    for (series, count) in COUNTS {
        let found = rows
            .iter()
            .filter(|row| row.family.series == series)
            .count();
        assert_eq!(found, count, "{series} Murata rows");
        let prefix_count = names.iter().filter(|name| name.starts_with(series)).count();
        assert_eq!(prefix_count, count, "{series} Murata names");
    }
}

#[test]
fn murata_isolated_matrix_is_complete() -> Result<(), String> {
    check_families();
    let rows = rows()?;
    let names: BTreeSet<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    check_matrix(&rows, &names);
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_DCDC_Isolated.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("murata_isolated.tsm");
    for row in &rows {
        check_row(&items, row, &saved)?;
    }
    check_owned(&items, &names);
    Ok(())
}
