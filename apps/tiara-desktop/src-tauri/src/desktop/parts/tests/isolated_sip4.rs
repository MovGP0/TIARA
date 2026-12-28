//! Isolated SIP-4 converters from the Murata MEE3, Mean Well SMU02-N and Traco
//! TBA 1, TEA 1, TME and TMU 3 selection guides, isolation tests and pins.

use std::collections::BTreeSet;

use super::enabled_ldo::Pin;
use super::*;

type Code = fn(&str, &str) -> String;

type Row = (
    &'static str,
    &'static Series,
    &'static str,
    &'static str,
    u16,
);

enum Isolation {
    Test(u16, u8),
    Withstand(u16),
    Tests(u16, u8, u16),
}

impl Isolation {
    fn text(&self) -> String {
        match *self {
            Self::Test(volts, secs) => format!("{volts}VDC isolation test ({secs}s)"),
            Self::Withstand(volts) => format!("{volts}VDC withstand"),
            Self::Tests(volts, secs, brief) => {
                format!("isolation tests {volts}VDC ({secs}s) and {brief}VDC (1s)")
            }
        }
    }
}

struct Series {
    title: &'static str,
    keys: &'static str,
    sheet: &'static str,
    isolation: Isolation,
    stem: &'static str,
    stem24: Option<&'static str>,
    code: Code,
}

impl Series {
    fn footprint(&self, vin: &str) -> &'static str {
        match self.stem24 {
            Some(stem) if vin == "24" => stem,
            _ => self.stem,
        }
    }
}

const TRACO: &str = "Traco isolated DC/DC unregulated single";

const MEE3: Series = Series {
    title: "Murata MEE3 series isolated",
    keys: "Murata isolated DC/DC single",
    sheet: "https://pim.murata.com/asset/pim4/isolatedDCDCconverter/KDC_MEE3_PDF_ISOLATEDDCDCCONVERTER",
    isolation: Isolation::Test(1000, 1),
    stem: "Converter_DCDC_Murata_MEE3SxxxxSC_THT",
    stem24: None,
    code: mee3_name,
};

const SMU02: Series = Series {
    title: "Mean Well SMU02-N series unregulated",
    keys: "Mean Well isolated DC/DC unregulated single",
    sheet: "https://www.meanwell.com/upload/pdf/SMU02-N/SMU02-N-spec.pdf",
    isolation: Isolation::Withstand(1500),
    stem: "Converter_DCDC_MeanWell_SMU02x-xxN_THT",
    stem24: None,
    code: smu02_name,
};

const TBA1: Series = Series {
    title: "Traco TBA 1 series unregulated",
    keys: TRACO,
    sheet: "https://www.tracopower.com/products/tba1.pdf",
    isolation: Isolation::Test(1500, 60),
    stem: "Converter_DCDC_TRACO_TBA1-xxxx_THT",
    stem24: None,
    code: tba1_name,
};

const TEA1: Series = Series {
    title: "Traco TEA 1 series unregulated",
    keys: TRACO,
    sheet: "https://www.tracopower.com/products/tea1.pdf",
    isolation: Isolation::Test(1500, 60),
    stem: "Converter_DCDC_TRACO_TEA1-xxxx_THT",
    stem24: None,
    code: tea1_name,
};

const TME: Series = Series {
    title: "Traco TME series unregulated",
    keys: TRACO,
    sheet: "https://www.tracopower.com/products/tme.pdf",
    isolation: Isolation::Tests(1000, 60, 1200),
    stem: "Converter_DCDC_TRACO_TME_03xxS_05xxS_12xxS_Single_THT",
    stem24: Some("Converter_DCDC_TRACO_TME_24xxS_Single_THT"),
    code: tme_name,
};

const TMU3: Series = Series {
    title: "Traco TMU 3 series unregulated",
    keys: TRACO,
    sheet: "https://www.tracopower.com/products/tmu3.pdf",
    isolation: Isolation::Tests(1500, 60, 1800),
    stem: "Converter_DCDC_TRACO_TMU3-05xx_12xx_THT",
    stem24: Some("Converter_DCDC_TRACO_TMU3-24xx_THT"),
    code: tmu3_name,
};

static ROWS: [Row; 49] = [
    ("MEE3S0505SC", &MEE3, "5", "5", 600),
    ("MEE3S0509SC", &MEE3, "5", "9", 333),
    ("MEE3S0512SC", &MEE3, "5", "12", 250),
    ("MEE3S0515SC", &MEE3, "5", "15", 200),
    ("MEE3S1205SC", &MEE3, "12", "5", 600),
    ("MEE3S1209SC", &MEE3, "12", "9", 333),
    ("MEE3S1212SC", &MEE3, "12", "12", 250),
    ("MEE3S1215SC", &MEE3, "12", "15", 200),
    ("SMU02L-24N", &SMU02, "5", "24", 84),
    ("TBA1-0310", &TBA1, "3.3", "3.3", 260),
    ("TBA1-0311", &TBA1, "3.3", "5", 200),
    ("TBA1-0510", &TBA1, "5", "3.3", 260),
    ("TBA1-0511", &TBA1, "5", "5", 200),
    ("TBA1-0519", &TBA1, "5", "9", 110),
    ("TBA1-0512", &TBA1, "5", "12", 80),
    ("TBA1-0513", &TBA1, "5", "15", 65),
    ("TBA1-1211", &TBA1, "12", "5", 200),
    ("TBA1-1219", &TBA1, "12", "9", 110),
    ("TBA1-1212", &TBA1, "12", "12", 80),
    ("TBA1-1213", &TBA1, "12", "15", 65),
    ("TBA1-2411", &TBA1, "24", "5", 200),
    ("TBA1-2419", &TBA1, "24", "9", 110),
    ("TBA1-2412", &TBA1, "24", "12", 80),
    ("TBA1-2413", &TBA1, "24", "15", 65),
    ("TEA1-0505", &TEA1, "5", "5", 200),
    ("TME-0303S", &TME, "3.3", "3.3", 260),
    ("TME-0305S", &TME, "3.3", "5", 200),
    ("TME-0503S", &TME, "5", "3.3", 260),
    ("TME-0505S", &TME, "5", "5", 200),
    ("TME-0509S", &TME, "5", "9", 110),
    ("TME-0512S", &TME, "5", "12", 84),
    ("TME-0515S", &TME, "5", "15", 67),
    ("TME-1205S", &TME, "12", "5", 200),
    ("TME-1209S", &TME, "12", "9", 110),
    ("TME-1212S", &TME, "12", "12", 84),
    ("TME-1215S", &TME, "12", "15", 67),
    ("TME-2405S", &TME, "24", "5", 200),
    ("TME-2409S", &TME, "24", "9", 110),
    ("TME-2412S", &TME, "24", "12", 84),
    ("TME-2415S", &TME, "24", "15", 67),
    ("TMU3-0511", &TMU3, "5", "5", 600),
    ("TMU3-0512", &TMU3, "5", "12", 250),
    ("TMU3-0513", &TMU3, "5", "15", 200),
    ("TMU3-1211", &TMU3, "12", "5", 600),
    ("TMU3-1212", &TMU3, "12", "12", 250),
    ("TMU3-1213", &TMU3, "12", "15", 200),
    ("TMU3-2411", &TMU3, "24", "5", 600),
    ("TMU3-2412", &TMU3, "24", "12", 250),
    ("TMU3-2413", &TMU3, "24", "15", 200),
];

const RANGES: [(&str, &str, &str); 4] = [
    ("3.3", "2.97", "3.63"),
    ("5", "4.5", "5.5"),
    ("12", "10.8", "13.2"),
    ("24", "21.6", "26.4"),
];

const PINS: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("2", "+Vin", "power_in", false),
    ("3", "-Vout", "power_out", false),
    ("4", "+Vout", "power_out", false),
];

fn voltage_code(volts: &str) -> String {
    let whole = volts.split_once('.').map_or(volts, |(whole, _)| whole);
    format!("{whole:0>2}")
}

fn traco_code(volts: &str) -> &'static str {
    match volts {
        "3.3" => "10",
        "5" => "11",
        "9" => "19",
        "12" => "12",
        "15" => "13",
        _ => "??",
    }
}

fn mee3_name(vin: &str, out: &str) -> String {
    format!("MEE3S{}{}SC", voltage_code(vin), voltage_code(out))
}

fn smu02_name(vin: &str, out: &str) -> String {
    assert_eq!(vin, "5", "L input code");
    format!("SMU02L-{}N", voltage_code(out))
}

fn tba1_name(vin: &str, out: &str) -> String {
    format!("TBA1-{}{}", voltage_code(vin), traco_code(out))
}

fn tea1_name(vin: &str, out: &str) -> String {
    format!("TEA1-{}{}", voltage_code(vin), voltage_code(out))
}

fn tme_name(vin: &str, out: &str) -> String {
    format!("TME-{}{}S", voltage_code(vin), voltage_code(out))
}

fn tmu3_name(vin: &str, out: &str) -> String {
    format!("TMU3-{}{}", voltage_code(vin), traco_code(out))
}

fn find<'a>(items: &'a [Item], name: &str) -> Result<&'a Item, String> {
    let mut matches = items.iter().filter(|item| item.name == name);
    let item = matches.next().ok_or_else(|| format!("{name} is missing"))?;
    if matches.next().is_some() {
        return Err(format!("{name} appears twice"));
    }
    Ok(item)
}

fn check_row(
    items: &[Item],
    (name, series, vin, out, ma): Row,
    saved: &Path,
) -> Result<(), String> {
    assert_eq!(name, (series.code)(vin, out), "{name} code");
    let &(_, low, high) = RANGES
        .iter()
        .find(|row| row.0 == vin)
        .ok_or_else(|| format!("no input range for {vin}V"))?;
    let item = find(items, name)?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    let stem = series.footprint(vin);
    let footprint = format!("Converter_DCDC:{stem}");
    let desc = format!(
        "{} DC/DC converter, {low}-{high}V input, {out}V output at {ma}mA, {}, SIP-4",
        series.title,
        series.isolation.text()
    );
    let expected = [
        ("Reference", "U"),
        ("Value", name),
        ("Footprint", footprint.as_str()),
        ("Datasheet", series.sheet),
        ("Description", desc.as_str()),
        ("ki_keywords", series.keys),
        ("ki_fp_filters", stem),
    ];
    for (field, value) in expected {
        assert_eq!(symbol.field(field), value, "{name} {field}");
    }
    super::isolated_converter::check_isolated(item, PINS, saved)
}

fn in_scope(name: &str) -> bool {
    name.starts_with("MEE3S")
        || name.starts_with("TME-")
        || name.starts_with("TMU3-")
        || name == "SMU02L-24N"
        || name == "TEA1-0505"
        || (name.starts_with("TBA1-") && !name.ends_with('E'))
}

fn check_owned(items: &[Item], names: &BTreeSet<&str>) {
    for item in items {
        let name: &str = &item.name;
        if in_scope(name) {
            assert!(names.contains(name), "{name} is not in the SIP-4 table");
        }
    }
}

#[test]
fn isolated_sip4_selection_matrix_is_complete() -> Result<(), String> {
    let names: BTreeSet<&str> = ROWS.iter().map(|row| row.0).collect();
    assert_eq!(names.len(), ROWS.len(), "duplicate SIP-4 rows");
    assert_eq!(names.len(), 49);
    let titles: BTreeSet<&str> = ROWS.iter().map(|row| row.1.title).collect();
    assert_eq!(titles.len(), 6, "series");
    let stems: BTreeSet<&str> = ROWS.iter().map(|row| row.1.footprint(row.2)).collect();
    assert_eq!(stems.len(), 8, "footprint stems");
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_DCDC_Isolated.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("isolated_sip4.tsm");
    for row in ROWS {
        check_row(&items, row, &saved)?;
    }
    check_owned(&items, &names);
    Ok(())
}
