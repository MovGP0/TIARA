//! XP Power IA and IH unregulated isolated converters with two symmetric rails.

use super::enabled_ldo::Pin;
use super::*;
use std::collections::HashSet;

const LIBRARY: &str = "Converter_DCDC";
const TOTAL: usize = 146;
const KEYWORDS: &str = "XP Power isolated dc-dc unregulated dual";
const IA_DIP_NOTE: &str = " (KiCad 1/2/3/4/5/6 = DIP 1/7/14/11/9/8)";
const IA_SHEET: &str = "https://www.xppower.com/storage/portals/0/pdfs/SF_IA.pdf";
const IH_SHEET: &str = "https://www.xppower.com/storage/portals/0/pdfs/SF_IH.pdf";
const IA48_SHEET: &str = "https://www.xppower.com/portals/0/brochures/XP_CAT13-14.pdf#page=35";
const IH48_SHEET: &str = "https://www.xppower.com/portals/0/brochures/XP_CAT13-14.pdf#page=39";
const IA_D_FP: &str = "Converter_DCDC_XP_POWER-IAxxxxD_THT";
const IA_S_FP: &str = "Converter_DCDC_XP_POWER-IAxxxxS_THT";
const IA48_D_FP: &str = "Converter_DCDC_XP_POWER-IA48xxD_THT";
const IA48_S_FP: &str = "Converter_DCDC_XP_POWER-IA48xxS_THT";
const IH_D_FP: &str = "Converter_DCDC_XP_POWER-IHxxxxD_THT";
const IH_DH_FP: &str = "Converter_DCDC_XP_POWER-IHxxxxDH_THT";
const IH_S_FP: &str = "Converter_DCDC_XP_POWER-IHxxxxS_THT";
const IH_SH_FP: &str = "Converter_DCDC_XP_POWER-IHxxxxSH_THT";
const STEMS: [&str; 8] = [
    IA_D_FP, IA_S_FP, IA48_D_FP, IA48_S_FP, IH_D_FP, IH_DH_FP, IH_S_FP, IH_SH_FP,
];

/// Output code, rail voltage and rated current per rail in mA.
type Output = (&'static str, &'static str, u32);
/// Input code, nominal voltage and the outputs offered at that input.
type Input = (&'static str, &'static str, &'static [Output]);
/// Suffix, DIP package, isolation, current footprint and 48 V footprint.
type Variant = (&'static str, bool, u32, &'static str, &'static str);

const IA_OUT: &[Output] = &[
    ("03", "3.3", 151),
    ("05", "5", 100),
    ("09", "9", 55),
    ("12", "12", 42),
    ("15", "15", 33),
    ("24", "24", 21),
];
const IA_FROM_3V3: &[Output] = &[("05", "5", 100)];
const IH_OUT: &[Output] = &[
    ("03", "3.3", 200),
    ("05", "5", 200),
    ("09", "9", 111),
    ("12", "12", 84),
    ("15", "15", 66),
    ("24", "24", 42),
];
const IA_IN: &[Input] = &[
    ("03", "3.3", IA_FROM_3V3),
    ("05", "5", IA_OUT),
    ("12", "12", IA_OUT),
    ("24", "24", IA_OUT),
    ("48", "48", IA_OUT),
];
const IH_IN: &[Input] = &[
    ("05", "5", IH_OUT),
    ("12", "12", IH_OUT),
    ("24", "24", IH_OUT),
    ("48", "48", IH_OUT),
];
const IA_VARIANTS: &[Variant] = &[
    ("D", true, 1000, IA_D_FP, IA48_D_FP),
    ("S", false, 1000, IA_S_FP, IA48_S_FP),
];
// Plain H means exactly 3000 VDC; H4/H5/H6 options are not in the library.
const IH_VARIANTS: &[Variant] = &[
    ("D", true, 1000, IH_D_FP, IH_D_FP),
    ("DH", true, 3000, IH_DH_FP, IH_DH_FP),
    ("S", false, 1000, IH_S_FP, IH_S_FP),
    ("SH", false, 3000, IH_SH_FP, IH_SH_FP),
];

struct Series {
    prefix: &'static str,
    watts: u32,
    dip_note: bool,
    sheet: &'static str,
    legacy_sheet: &'static str,
    inputs: &'static [Input],
    variants: &'static [Variant],
}

static SERIES: [Series; 2] = [
    Series {
        prefix: "IA",
        watts: 1,
        dip_note: true,
        sheet: IA_SHEET,
        legacy_sheet: IA48_SHEET,
        inputs: IA_IN,
        variants: IA_VARIANTS,
    },
    Series {
        prefix: "IH",
        watts: 2,
        dip_note: false,
        sheet: IH_SHEET,
        legacy_sheet: IH48_SHEET,
        inputs: IH_IN,
        variants: IH_VARIANTS,
    },
];

struct Row {
    name: String,
    dip: bool,
    stem: &'static str,
    sheet: &'static str,
    desc: String,
    keys: String,
}

fn row(
    series: &Series,
    (code, nominal, _): Input,
    (rail, volts, ma): Output,
    (suffix, dip, iso, stem, legacy_stem): Variant,
) -> Row {
    let legacy = nominal == "48";
    let watts = series.watts;
    let family = series.prefix;
    // At nominal voltage the two 3.3 V rails of the IH family deliver
    // substantially less than its 2 W series rating.
    let power = if family == "IH" && rail == "03" {
        let total_mw = 2 * 3300 * ma / 1000;
        format!(" ({}W total nominal)", f64::from(total_mw) / 1000.0)
    } else {
        String::new()
    };
    let pkg = if dip { "DIP-14" } else { "SIP-7" };
    let mut desc = format!(
        "XP Power {family} ({watts}W series), unregulated isolated DC/DC, {nominal}V nominal input, ±{volts}V {ma}mA per output{power}, {iso}VDC isolation, {pkg}"
    );
    if dip && series.dip_note {
        desc.push_str(IA_DIP_NOTE);
    }
    let mut keys = KEYWORDS.to_owned();
    if legacy {
        desc.push_str(", legacy");
        keys.push_str(" legacy");
    }
    Row {
        name: format!("{}{code}{rail}{suffix}", series.prefix),
        dip,
        stem: if legacy { legacy_stem } else { stem },
        sheet: if legacy {
            series.legacy_sheet
        } else {
            series.sheet
        },
        desc,
        keys,
    }
}

fn rows() -> Vec<Row> {
    let mut rows = Vec::with_capacity(TOTAL);
    for series in &SERIES {
        for &input in series.inputs {
            for &output in input.2 {
                for &variant in series.variants {
                    rows.push(row(series, input, output, variant));
                }
            }
        }
    }
    rows
}

fn unique_names(rows: &[Row]) -> HashSet<&str> {
    let mut names = HashSet::with_capacity(rows.len());
    for row in rows {
        assert!(
            names.insert(row.name.as_str()),
            "{} is expected twice",
            row.name
        );
    }
    assert_eq!(names.len(), TOTAL);
    names
}

/// Any IA or IH name with a four digit code and a D or S package suffix.
fn owned(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("IA").or_else(|| name.strip_prefix("IH")) else {
        return false;
    };
    let Some((code, suffix)) = rest.split_at_checked(4) else {
        return false;
    };
    code.bytes().all(|byte| byte.is_ascii_digit())
        && suffix.starts_with(['D', 'S'])
        && suffix.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

fn check_filters(name: &str, field: &str, stem: &str) -> Result<(), String> {
    let filters = FootprintFilters::parse(field).map_err(|why| format!("{name}: {why}"))?;
    assert!(filters.matches(LIBRARY, stem), "{name}: default footprint");
    let extra = format!("{stem}_extra");
    for candidate in STEMS.iter().copied().chain([extra.as_str()]) {
        if candidate != stem {
            assert!(!filters.matches(LIBRARY, candidate), "{name}: {candidate}");
        }
    }
    Ok(())
}

fn check_row(items: &[Item], row: &Row, saved: &Path) -> Result<(), String> {
    let name = row.name.as_str();
    let mut matches = items.iter().filter(|item| item.name == name);
    let item = matches.next().ok_or_else(|| format!("{name} is missing"))?;
    if matches.next().is_some() {
        return Err(format!("{name} appears twice"));
    }
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    let footprint = format!("{LIBRARY}:{}", row.stem);
    let expected = [
        ("Reference", "U"),
        ("Value", name),
        ("Footprint", footprint.as_str()),
        ("Datasheet", row.sheet),
        ("Description", row.desc.as_str()),
        ("ki_keywords", row.keys.as_str()),
        ("ki_fp_filters", row.stem),
    ];
    for (field, value) in expected {
        assert_eq!(symbol.field(field), value, "{name} {field}");
    }
    check_wiring(item, row.dip, saved)?;
    check_filters(name, symbol.field("ki_fp_filters"), row.stem)
}

#[test]
fn xp_power_dual_selection_matrix_is_complete() -> Result<(), String> {
    let rows = rows();
    assert_eq!(rows.len(), TOTAL);
    let count = |stem: &str| rows.iter().filter(|row| row.stem == stem).count();
    for (stem, expected) in [
        (IA_D_FP, 19),
        (IA_S_FP, 19),
        (IA48_D_FP, 6),
        (IA48_S_FP, 6),
        (IH_D_FP, 24),
        (IH_DH_FP, 24),
        (IH_S_FP, 24),
        (IH_SH_FP, 24),
    ] {
        assert_eq!(count(stem), expected, "{stem}");
    }
    assert_eq!(rows.iter().filter(|row| row.dip).count(), 73);
    assert_eq!(
        rows.iter()
            .filter(|row| row.keys.ends_with(" legacy"))
            .count(),
        36
    );
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_DCDC_Isolated.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("xp_dual.tsm");
    let names = unique_names(&rows);
    for row in &rows {
        check_row(&items, row, &saved)?;
    }
    for item in &items {
        let name: &str = &item.name;
        if owned(name) {
            assert!(
                names.contains(&name),
                "{name} is not in the XP Power tables"
            );
        }
    }
    Ok(())
}

const XP_DUAL_DIP: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("2", "NC", "no_connect", true),
    ("3", "+Vin", "power_in", false),
    ("4", "-Vout", "power_out", false),
    ("5", "+Vout", "power_out", false),
    ("6", "0V", "power_out", false),
];

const XP_DUAL_SIP: &[Pin] = &[
    ("1", "+Vin", "power_in", false),
    ("2", "-Vin", "power_in", false),
    ("4", "-Vout", "power_out", false),
    ("5", "0V", "power_out", false),
    ("6", "+Vout", "power_out", false),
];

fn check_wiring(item: &Item, dip: bool, saved: &Path) -> Result<(), String> {
    let pins = if dip { XP_DUAL_DIP } else { XP_DUAL_SIP };
    super::isolated_converter::check_isolated(item, pins, saved)
}
