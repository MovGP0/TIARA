use super::three_pin_regulators::{Layout, check_pins};
use super::*;
use std::collections::BTreeSet;

const THT: &str = "Package_TO_SOT_THT";
const SMD: &str = "Package_TO_SOT_SMD";
const LM1084: &str = "https://www.ti.com/lit/ds/symlink/lm1084.pdf";
const LM1085: &str = "https://www.ti.com/lit/ds/symlink/lm1085.pdf";
const LM2937: &str = "https://www.ti.com/lit/ds/symlink/lm2937.pdf";
// LT1084 and LT1085 share the LT1083 family datasheet.
const LT1083: &str =
    "https://www.analog.com/media/en/technical-documentation/data-sheets/1083ffe.pdf";
const LT1086: &str =
    "https://www.analog.com/media/en/technical-documentation/data-sheets/lt1086.pdf";
const LT1129: &str =
    "https://www.analog.com/media/en/technical-documentation/data-sheets/112935ff.pdf";
const SPX: &str = "https://datasheet.octopart.com/SPX2920T-3.3-Sipex-datasheet-180796530.pdf";
const AP7361C: &str = "https://www.diodes.com/assets/Datasheets/AP7361C.pdf";
// These names are absent from the ordering tables in the cited datasheet.
const UNCONFIRMED: [&str; 3] = ["LT1083-3.3", "LT1083-3.6", "LT1084-3.6"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pkg {
    To220,
    To3p,
    To263,
    Sot223,
}

impl Pkg {
    const fn label(self) -> &'static str {
        match self {
            Self::To220 => "TO-220",
            Self::To3p => "TO-3P",
            Self::To263 => "TO-263",
            Self::Sot223 => "SOT-223",
        }
    }

    const fn filter(self) -> &'static str {
        match self {
            Self::To220 => "TO?220?3_*",
            Self::To3p => "TO?3P?3_*",
            Self::To263 => "TO?263?2",
            Self::Sot223 => "SOT?223?3_TabPin2",
        }
    }
}

// Accept the specified three-lead bodies and reject other lead counts, tab pads,
// the insulated TO-220F, the TO-3PB body or a SOT-223 with pad 4 on the tab.
const CANDIDATES: [(&str, &str, Option<Pkg>); 15] = [
    (THT, "TO-220-3_Vertical", Some(Pkg::To220)),
    (THT, "TO-220-3_Horizontal_TabDown", Some(Pkg::To220)),
    (THT, "TO-220-3_Horizontal_TabUp", Some(Pkg::To220)),
    (THT, "TO-220-2_Vertical", None),
    (THT, "TO-220-4_Vertical", None),
    (THT, "TO-220F-3_Vertical", None),
    (THT, "TO-3P-3_Vertical", Some(Pkg::To3p)),
    (THT, "TO-3P-3_Horizontal_TabDown", Some(Pkg::To3p)),
    (THT, "TO-3P-3_Horizontal_TabUp", Some(Pkg::To3p)),
    (THT, "TO-3PB-3_Vertical", None),
    (SMD, "TO-263-2", Some(Pkg::To263)),
    (SMD, "TO-263-2_TabPin1", None),
    (SMD, "TO-263-3_TabPin4", None),
    (SMD, "SOT-223-3_TabPin2", Some(Pkg::Sot223)),
    (SMD, "SOT-223-3_TabPin4", None),
];

// (name prefix, name suffix, output codes, current, datasheet)
type Family = (
    &'static str,
    &'static str,
    &'static [&'static str],
    &'static str,
    &'static str,
);

const FAMILIES: [Family; 10] = [
    ("LM1084-", "", &["3.3", "5.0"], "5A", LM1084),
    ("LM1085-", "", &["3.3", "5.0", "12"], "3A", LM1085),
    ("LT1083-", "", &["3.3", "3.6", "5.0", "12"], "7.5A", LT1083),
    ("LT1084-", "", &["3.3", "3.6", "5.0", "12"], "5A", LT1083),
    ("LT1085-", "", &["3.3", "3.6", "5.0", "12"], "3A", LT1083),
    (
        "LT1086-",
        "",
        &["2.85", "3.3", "3.6", "5.0", "12"],
        "1.5A",
        LT1086,
    ),
    ("LT1129-", "_SOT223", &["3.3", "5.0"], "700mA", LT1129),
    ("SPX2920M3-", "_SOT223", &["3.3", "5.0"], "400mA", SPX),
    ("LM2937xMP", "", &[""], "500mA", LM2937),
    (
        "AP7361C-",
        "E",
        &["10", "12", "15", "18", "25", "28", "33"],
        "1A",
        AP7361C,
    ),
];

fn volts(prefix: &str, code: &str) -> Result<String, String> {
    if prefix != "AP7361C-" {
        return Ok(code.trim_end_matches(".0").to_owned());
    }
    // AP7361C codes give the output in tenths of a volt.
    let tenths = code.parse::<u32>().map_err(|why| why.to_string())?;
    Ok(match tenths % 10 {
        0 => (tenths / 10).to_string(),
        tenth => format!("{}.{tenth}", tenths / 10),
    })
}

fn packages(prefix: &str, volts: &str) -> &'static [Pkg] {
    match (prefix, volts) {
        ("LM1084-" | "LM1085-", _) | ("LT1085-" | "LT1086-", "3.3" | "3.6") => {
            &[Pkg::To220, Pkg::To263]
        }
        ("LT1083-", _) => &[Pkg::To3p],
        ("LT1084-", "5" | "12") => &[Pkg::To220, Pkg::To3p],
        ("LT1084-" | "LT1085-" | "LT1086-", _) => &[Pkg::To220],
        _ => &[Pkg::Sot223],
    }
}

fn rating(prefix: &str, volts: &str) -> Option<&'static str> {
    let lt = matches!(prefix, "LT1083-" | "LT1084-" | "LT1085-" | "LT1086-");
    Some(match (prefix, volts) {
        ("LM1084-" | "LM1085-", "3.3") => "absolute maximum VIN - VOUT 27V",
        ("LM1084-" | "LM1085-", "5") => "absolute maximum VIN - VOUT 25V",
        ("LM1085-", "12") => "absolute maximum VIN - VOUT 18V",
        (_, "2.85") if lt => "maximum operating input 18V",
        (_, "12") if lt => "maximum operating input 25V",
        _ if lt => "maximum operating input 20V",
        ("SPX2920M3-", _) => "absolute maximum input 20V",
        ("LM2937xMP", _) => "maximum operating input 26V",
        ("AP7361C-", _) => "2.2V to 6V operating input",
        _ => return None,
    })
}

fn check_item(item: &Item, family: &Family, code: &str) -> Result<(), String> {
    let &(prefix, _, _, current, sheet) = family;
    let name = item.name.as_str();
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    let output_tab = prefix.starts_with("LM108") || prefix.starts_with("LT108");
    check_pins(
        item,
        if output_tab {
            Layout::OutputTab
        } else {
            Layout::InputFirst
        },
    )?;
    assert_eq!(symbol.field("Reference"), "U", "{name}");
    assert_eq!(symbol.field("Value"), name, "{name}");
    let footprint = if output_tab {
        String::new()
    } else {
        format!("{SMD}:SOT-223-3_TabPin2")
    };
    assert_eq!(symbol.field("Footprint"), footprint, "{name}");
    assert_eq!(symbol.field("Datasheet"), sheet, "{name}");

    let volts = volts(prefix, code)?;
    let unconfirmed = UNCONFIRMED.contains(&name);
    let packages = packages(prefix, &volts);
    let mut labels = Vec::new();
    let mut patterns = Vec::new();
    for &pkg in packages {
        labels.push(pkg.label());
        patterns.push(pkg.filter());
    }
    let package_list = labels.join("/");

    let description = if unconfirmed {
        format!("Unconfirmed {volts}V variant, verify order code and package before use")
    } else {
        let output = if prefix == "LM2937xMP" {
            "by suffix".to_owned()
        } else {
            format!("{volts}V")
        };
        let limit = rating(prefix, &volts).map_or_else(String::new, |text| format!("{text}, "));
        let tab = if output_tab { "output" } else { "ground" };
        format!(
            "{current} low dropout regulator, fixed output {output}, {limit}{package_list}, {tab} tab"
        )
    };
    assert_eq!(symbol.field("Description"), description, "{name}");

    let keywords = if unconfirmed {
        "Voltage Regulator Fixed Positive LDO".to_owned()
    } else if output_tab {
        format!("Voltage Regulator Fixed {current} Positive LDO")
    } else {
        match (prefix, volts.as_str()) {
            ("LM2937xMP", _) => "Voltage Regulator Low Dropout Positive LDO".to_owned(),
            ("AP7361C-", _) => "linear regulator ldo fixed positive".to_owned(),
            ("LT1129-", "3.3") => "REGULATOR LDO fixed positive".to_owned(),
            ("LT1129-", _) => "REGULATOR LDO Fixed Positive".to_owned(),
            _ => format!("REGULATOR LDO {volts}V"),
        }
    };
    assert_eq!(symbol.field("ki_keywords"), keywords, "{name}");

    assert_eq!(symbol.field("ki_fp_filters"), patterns.join(" "), "{name}");
    let filters = FootprintFilters::parse(symbol.field("ki_fp_filters"))
        .map_err(|why| format!("{name}: {why}"))?;
    for (library, candidate, fit) in CANDIDATES {
        let accepted = fit.is_some_and(|pkg| packages.contains(&pkg));
        assert_eq!(
            filters.matches(library, candidate),
            accepted,
            "{name}: {library}:{candidate}"
        );
    }
    Ok(())
}

#[test]
fn fixed_ldo_regulators_follow_family_datasheets() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    let mut names = BTreeSet::new();
    for family in &FAMILIES {
        let &(prefix, suffix, codes, ..) = family;
        for &code in codes {
            let name = format!("{prefix}{code}{suffix}");
            let mut matches = items.iter().filter(|item| item.name == name);
            let item = matches.next().ok_or_else(|| format!("{name} is missing"))?;
            assert!(matches.next().is_none(), "{name} appears twice");
            assert!(names.insert(item.name.as_str()), "{name} listed twice");
            check_item(item, family, code)?;
        }
    }
    assert_eq!(names.len(), 34);
    assert!(UNCONFIRMED.iter().all(|name| names.contains(*name)));
    Ok(())
}
