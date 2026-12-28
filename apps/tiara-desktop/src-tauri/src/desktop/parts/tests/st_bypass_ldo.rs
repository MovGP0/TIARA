//! ST LD3985 and LDK130 regulators with reference bypass.

use super::enabled_ldo::{Layout, check_pins};
use super::*;

/// LD3985 SOT-23-5 and TSOT-23-5: BYP is a passive capacitor pin.
static LD_PINS: Layout = Layout {
    pins: &[
        ("1", "VIN", "power_in", false),
        ("2", "GND", "power_in", false),
        ("3", "INH", "input", false),
        ("4", "BYP", "passive", false),
        ("5", "VOUT", "power_out", false),
    ],
    ground: &["2"],
    input: "1",
    enable: "3",
    gnd: "2",
    output: "5",
    auxiliary: Some("4"),
};

/// LDK130 SOT-23-5 / SOT-353.
static SOT_PINS: Layout = Layout {
    pins: &[
        ("1", "IN", "power_in", false),
        ("2", "GND", "power_in", false),
        ("3", "EN", "input", false),
        ("4", "BP", "passive", false),
        ("5", "OUT", "power_out", false),
    ],
    ground: &["2"],
    input: "1",
    enable: "3",
    gnd: "2",
    output: "5",
    auxiliary: Some("4"),
};

/// LDK130PU DFN-6: hidden passive GND pad 5 stacked on GND pad 2.
static DFN_PINS: Layout = Layout {
    pins: &[
        ("1", "OUT", "power_out", false),
        ("2", "GND", "power_in", false),
        ("3", "BP", "passive", false),
        ("4", "EN", "input", false),
        ("5", "GND", "passive", true),
        ("6", "IN", "power_in", false),
    ],
    ground: &["2", "5"],
    input: "6",
    enable: "4",
    gnd: "2",
    output: "1",
    auxiliary: Some("3"),
};

fn pin_layout(name: &str) -> Result<&'static Layout, String> {
    if name.starts_with("LD3985") {
        Ok(&LD_PINS)
    } else if name.starts_with("LDK130PU") {
        Ok(&DFN_PINS)
    } else if name.starts_with("LDK130") {
        Ok(&SOT_PINS)
    } else {
        Err(format!("{name}: no LD3985, LDK130 or LDK130PU layout"))
    }
}

const ST_LD3985: &str = "https://www.st.com/resource/en/datasheet/ld3985.pdf";
const ARCHIVE: &str = "https://docs.rs-online.com/00f1/0900766b80dbdaf5.pdf";
const ST_LDK130: &str = "https://www.st.com/resource/en/datasheet/ldk130.pdf";
const LD_KEYS: &str = "150mA LDO regulator fixed positive low noise bypass";
const LDK_KEYS: &str =
    "300mA LDO regulator fixed positive low noise low quiescent current enable bypass";
const SOT: &str = "Package_TO_SOT_SMD";
const DFN: &str = "Package_DFN_QFN";
const SOT23_FILTER: &str = "SOT?23?5*";

type Candidates = &'static [(&'static str, &'static str, bool)];

const SOT23: Candidates = &[
    (SOT, "SOT-23-5", true),
    (SOT, "SOT-23-5_HandSoldering", true),
    (SOT, "TSOT-23-5", false),
    (SOT, "SOT-23-6", false),
    (SOT, "SOT-23-3", false),
    (SOT, "SOT-353_SC-70-5", false),
    (SOT, "SOT-553", false),
];
const TSOT23: Candidates = &[
    (SOT, "TSOT-23-5", true),
    (SOT, "TSOT-23-5_HandSoldering", true),
    (SOT, "SOT-23-5", false),
    (SOT, "TSOT-23-6", false),
    (SOT, "TSOT-23-8", false),
];
const COMBINED: Candidates = &[
    (SOT, "SOT-23-5", true),
    (SOT, "SOT-353_SC-70-5", true),
    (SOT, "SOT-23-6", false),
    (SOT, "SOT-363_SC-70-6", false),
    (SOT, "SOT-553", false),
];
const DFN6: Candidates = &[
    (DFN, "DFN-6_1.3x1.2mm_P0.4mm", true),
    (DFN, "DFN-6_1.3x1.2mm_P0.5mm", false),
    (DFN, "DFN-8_1.3x1.2mm_P0.4mm", false),
    (DFN, "DFN-6-1EP_1.3x1.2mm_P0.4mm", false),
    (DFN, "DFN-6_1.3x1.2mm_P0.4mm_HandSoldering", false),
];

// (order code, volts, also offered as LD3985G)
const LD3985: [(&str, &str, bool); 10] = [
    ("122", "1.22", true),
    ("18", "1.8", true),
    ("25", "2.5", true),
    ("26", "2.6", true),
    ("27", "2.7", true),
    ("28", "2.8", true),
    ("29", "2.9", false),
    ("30", "3", true),
    ("33", "3.3", true),
    ("47", "4.7", true),
];
const LDK130: [(&str, &str); 10] = [
    ("08", "0.8"),
    ("10", "1"),
    ("12", "1.2"),
    ("15", "1.5"),
    ("18", "1.8"),
    ("25", "2.5"),
    ("29", "2.9"),
    ("30", "3"),
    ("32", "3.2"),
    ("33", "3.3"),
];

struct Case {
    name: String,
    footprint: &'static str,
    sheet: &'static str,
    description: String,
    keywords: &'static str,
    filter: &'static str,
    candidates: Candidates,
}

fn ld3985(tsot: bool, code: &str, volts: &str) -> Case {
    let legacy = tsot || code == "26";
    let tail = if legacy {
        ", legacy order code, verify availability"
    } else {
        ""
    };
    let (series, suffix, package, filter, candidates) = if tsot {
        ('G', "TSOT23", "TSOT-23-5", "TSOT?23?5*", TSOT23)
    } else {
        ('M', "SOT23", "SOT-23-5", SOT23_FILTER, SOT23)
    };
    Case {
        name: format!("LD3985{series}{code}R_{suffix}"),
        footprint: if tsot {
            "Package_TO_SOT_SMD:TSOT-23-5"
        } else {
            "Package_TO_SOT_SMD:SOT-23-5"
        },
        sheet: if legacy { ARCHIVE } else { ST_LD3985 },
        description: format!(
            "150mA low-noise LDO, {volts}V fixed output, 2.5V to 6V input, drive INH high to enable, {package}{tail}"
        ),
        keywords: LD_KEYS,
        filter,
        candidates,
    }
}

fn ldk130(
    name: String,
    footprint: &'static str,
    volts: &str,
    package: &str,
    filter: &'static str,
    candidates: Candidates,
) -> Case {
    Case {
        name,
        footprint,
        sheet: ST_LDK130,
        description: format!(
            "300mA low-noise LDO, {volts}V fixed output, 1.9V to 5.5V input, active-high enable, {package}"
        ),
        keywords: LDK_KEYS,
        filter,
        candidates,
    }
}

fn cases() -> Vec<Case> {
    let mut out = Vec::new();
    for (code, volts, has_g) in LD3985 {
        if has_g {
            out.push(ld3985(true, code, volts));
        }
        out.push(ld3985(false, code, volts));
    }
    for (code, volts) in LDK130 {
        let (package, filter, candidates) = match code {
            "25" => ("SOT-23-5", SOT23_FILTER, SOT23),
            "30" => ("SOT-23-5 (M30RY only)", SOT23_FILTER, SOT23),
            _ => ("SOT-23-5 or SOT-353", "SOT?23?5* SOT-353_SC-70-5", COMBINED),
        };
        out.push(ldk130(
            format!("LDK130-{code}_SOT23_SOT353"),
            "",
            volts,
            package,
            filter,
            candidates,
        ));
        out.push(ldk130(
            format!("LDK130PU{code}R_DFN6"),
            "Package_DFN_QFN:DFN-6_1.3x1.2mm_P0.4mm",
            volts,
            "DFN-6, ground pad 5",
            "DFN-6_1.3x1.2mm_P0.4mm",
            DFN6,
        ));
    }
    out
}

fn check_metadata(item: &Item, want: &Case) -> Result<(), String> {
    let name = want.name.as_str();
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    let fields = [
        ("Reference", "U"),
        ("Value", name),
        ("Footprint", want.footprint),
        ("Datasheet", want.sheet),
        ("Description", want.description.as_str()),
        ("ki_keywords", want.keywords),
        ("ki_fp_filters", want.filter),
    ];
    for (field, value) in fields {
        let actual = symbol.field(field);
        if actual != value {
            return Err(format!("{name} {field}: {actual:?} != {value:?}"));
        }
    }
    let filters = FootprintFilters::parse(symbol.field("ki_fp_filters"))
        .map_err(|why| format!("{name}: {why}"))?;
    for &(library, candidate, accepted) in want.candidates {
        if filters.matches(library, candidate) != accepted {
            return Err(format!(
                "{name}: {library}:{candidate} should be accepted={accepted}"
            ));
        }
    }
    Ok(())
}

#[test]
fn st_bypass_ldos_keep_ratings_volts_inputs_and_package_filters() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    let expected = cases();
    if expected.len() != 39 {
        return Err(format!("expected 39 cases, built {}", expected.len()));
    }
    let mut seen = std::collections::HashSet::new();
    for want in &expected {
        if !seen.insert(want.name.as_str()) {
            return Err(format!("{} is expected twice", want.name));
        }
        let mut matches = items.iter().filter(|item| item.name == want.name);
        let item = matches
            .next()
            .ok_or_else(|| format!("{} is missing", want.name))?;
        if matches.next().is_some() {
            return Err(format!("{} appears twice", want.name));
        }
        check_metadata(item, want)?;
        check_pins(item, pin_layout(&item.name)?)?;
    }
    Ok(())
}
