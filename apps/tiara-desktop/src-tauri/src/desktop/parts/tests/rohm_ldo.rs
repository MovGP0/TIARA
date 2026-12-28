//! ROHM GA3, GA5 and FC0 fixed regulators and the TO252-5 land pattern.

use super::enabled_ldo::{Layout, check_pins};
use super::*;

/// GA3/GA5 HTSOP-J8: sense pin and four hidden passive GND pads.
static GA: Layout = Layout {
    pins: &[
        ("1", "VO", "power_out", false),
        ("2", "Vo_s", "input", false),
        ("3", "GND", "power_in", false),
        ("4", "GND", "passive", true),
        ("5", "EN", "input", false),
        ("6", "GND", "passive", true),
        ("7", "GND", "passive", true),
        ("8", "VCC", "power_in", false),
        ("9", "GND", "passive", true),
    ],
    ground: &["3", "4", "6", "7", "9"],
    input: "8",
    enable: "5",
    gnd: "3",
    output: "1",
    auxiliary: Some("2"),
};

/// FC0WEFJ HTSOP-J8: four hidden NC pads and a hidden passive GND tab.
static EFJ: Layout = Layout {
    pins: &[
        ("1", "VO", "power_out", false),
        ("2", "NC", "no_connect", true),
        ("3", "GND", "power_in", false),
        ("4", "NC", "no_connect", true),
        ("5", "EN", "input", false),
        ("6", "NC", "no_connect", true),
        ("7", "NC", "no_connect", true),
        ("8", "VCC", "power_in", false),
        ("9", "GND", "passive", true),
    ],
    ground: &["3", "9"],
    input: "8",
    enable: "5",
    gnd: "3",
    output: "1",
    auxiliary: None,
};

/// FC0WFP TO252-5: one hidden NC pad.
static FP: Layout = Layout {
    pins: &[
        ("1", "EN", "input", false),
        ("2", "VCC", "power_in", false),
        ("3", "GND", "power_in", false),
        ("4", "VO", "power_out", false),
        ("5", "NC", "no_connect", true),
    ],
    ground: &["3"],
    input: "2",
    enable: "1",
    gnd: "3",
    output: "4",
    auxiliary: None,
};

fn pin_layout(name: &str) -> Result<&'static Layout, String> {
    if name.contains("FC0WFP") {
        Ok(&FP)
    } else if name.contains("FC0WEFJ") {
        Ok(&EFJ)
    } else if name.contains("GA3") || name.contains("GA5") {
        Ok(&GA)
    } else {
        Err(format!("{name}: no GA3/GA5, FC0WEFJ or FC0WFP layout"))
    }
}

const ROHM_KEYWORDS: &str =
    "linear regulator fixed positive LDO enable overcurrent protection thermal shutdown";
const ROHM_TO252: &str = "ROHM_TO252-5_TabPin3_P1.27mm";
const ROHM_HTSOP: &str = "Package_SO:HTSOP-8-1EP_3.9x4.9mm_P1.27mm_EP2.4x3.2mm";
const ROHM_HTSOP_FILTER: &str = "HTSOP?8?1EP_3.9x4.9mm_P1.27mm_EP2.4x3.2mm*";
const ALL_FOUR: &[&str] = &["FC0WEFJ", "FC0WFP", "GA3WEFJ", "GA5WEFJ"];
const GA_ONLY: &[&str] = &["GA3WEFJ", "GA5WEFJ"];
// Order code to output volts: 15..90 are tenths, J0=10, J2=12, J5=15.
const ROHM_CODES: [(&str, &str, &[&str]); 13] = [
    ("15", "1.5", GA_ONLY),
    ("18", "1.8", GA_ONLY),
    ("25", "2.5", GA_ONLY),
    ("30", "3", ALL_FOUR),
    ("33", "3.3", ALL_FOUR),
    ("50", "5", ALL_FOUR),
    ("60", "6", ALL_FOUR),
    ("70", "7", ALL_FOUR),
    ("80", "8", ALL_FOUR),
    ("90", "9", ALL_FOUR),
    ("J0", "10", ALL_FOUR),
    ("J2", "12", ALL_FOUR),
    ("J5", "15", &["FC0WEFJ", "FC0WFP"]),
];
const HTSOP_CANDIDATES: &[(&str, &str, bool)] = &[
    (
        "Package_SO",
        "HTSOP-8-1EP_3.9x4.9mm_P1.27mm_EP2.4x3.2mm",
        true,
    ),
    (
        "Package_SO",
        "HTSOP-8-1EP_3.9x4.9mm_P1.27mm_EP2.4x3.2mm_ThermalVias",
        true,
    ),
    (
        "Package_SO",
        "HTSOP-8-1EP_3.9x4.9mm_P0.65mm_EP2.4x3.2mm",
        false,
    ),
    (
        "Package_SO",
        "HTSOP-10-1EP_3.9x4.9mm_P1.27mm_EP2.4x3.2mm",
        false,
    ),
    (
        "Package_SO",
        "HTSOP-8-1EP_3.9x4.9mm_P1.27mm_EP2.95x4.9mm",
        false,
    ),
    ("TIARA", ROHM_TO252, false),
];
const TO252_CANDIDATES: &[(&str, &str, bool)] = &[
    ("TIARA", ROHM_TO252, true),
    ("TIARA", "ROHM_TO252-5_TabPin3_P1.14mm", false),
    ("TIARA", "ROHM_TO252-3_TabPin2_P1.27mm", false),
    ("Package_TO_SOT_SMD", "TO-252-4", false),
    ("Package_TO_SOT_SMD", "TO-252-5_TabPin3", false),
    (
        "Package_SO",
        "HTSOP-8-1EP_3.9x4.9mm_P1.27mm_EP2.4x3.2mm",
        false,
    ),
];

struct RohmVariant {
    suffix: &'static str,
    current: &'static str,
    supply: &'static str,
    package: &'static str,
    sheet: &'static str,
    footprint: &'static str,
    filter: &'static str,
    candidates: &'static [(&'static str, &'static str, bool)],
}

const ROHM_VARIANTS: [RohmVariant; 4] = [
    RohmVariant {
        suffix: "GA3WEFJ",
        current: "300mA",
        supply: "4.5V to 14V",
        package: "HTSOP-J8 with output sense",
        sheet: "https://fscdn.rohm.com/en/products/databook/datasheet/ic/power/linear_regulator/bdxxga3wefj-e.pdf",
        footprint: ROHM_HTSOP,
        filter: ROHM_HTSOP_FILTER,
        candidates: HTSOP_CANDIDATES,
    },
    RohmVariant {
        suffix: "GA5WEFJ",
        current: "500mA",
        supply: "4.5V to 14V",
        package: "HTSOP-J8 with output sense",
        sheet: "https://fscdn.rohm.com/en/products/databook/datasheet/ic/power/linear_regulator/bdxxga5wefj-e.pdf",
        footprint: ROHM_HTSOP,
        filter: ROHM_HTSOP_FILTER,
        candidates: HTSOP_CANDIDATES,
    },
    RohmVariant {
        suffix: "FC0WEFJ",
        current: "1A",
        supply: "VOUT + 1V to 26.5V",
        package: "HTSOP-J8",
        sheet: "https://fscdn.rohm.com/en/products/databook/datasheet/ic/power/linear_regulator/bdxxfc0wefj-e.pdf",
        footprint: ROHM_HTSOP,
        filter: ROHM_HTSOP_FILTER,
        candidates: HTSOP_CANDIDATES,
    },
    RohmVariant {
        suffix: "FC0WFP",
        current: "1A",
        supply: "VOUT + 1V to 26.5V",
        package: "TO252-5, 1.27mm pitch, grounded fin",
        sheet: "https://fscdn.rohm.com/en/products/databook/datasheet/ic/power/linear_regulator/bdxxfc0wefj-e.pdf",
        footprint: "TIARA:ROHM_TO252-5_TabPin3_P1.27mm",
        filter: ROHM_TO252,
        candidates: TO252_CANDIDATES,
    },
];

fn rohm_variant(suffix: &str) -> Result<&'static RohmVariant, String> {
    ROHM_VARIANTS
        .iter()
        .find(|variant| variant.suffix == suffix)
        .ok_or_else(|| format!("unknown ROHM variant {suffix}"))
}

fn check_rohm_metadata(item: &Item, volts: &str, want: &RohmVariant) -> Result<(), String> {
    let name = item.name.as_str();
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    let description = format!(
        "{} LDO, {volts}V fixed output, {} input, enable, overcurrent protection and thermal shutdown, {}",
        want.current, want.supply, want.package
    );
    let fields = [
        ("Reference", "U"),
        ("Value", name),
        ("Footprint", want.footprint),
        ("Datasheet", want.sheet),
        ("Description", description.as_str()),
        ("ki_keywords", ROHM_KEYWORDS),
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
fn rohm_ga_and_fc0_ldos_keep_ratings_sheets_and_package_filters() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    let mut seen = std::collections::HashSet::new();
    for (code, volts, suffixes) in ROHM_CODES {
        for suffix in suffixes {
            let name = format!("BD{code}{suffix}");
            if !seen.insert(name.clone()) {
                return Err(format!("{name} is expected twice"));
            }
            let mut matches = items.iter().filter(|item| item.name == name);
            let item = matches.next().ok_or_else(|| format!("{name} is missing"))?;
            if matches.next().is_some() {
                return Err(format!("{name} appears twice"));
            }
            check_rohm_metadata(item, volts, rohm_variant(suffix)?)?;
            // HTSOP-J8 NC pins 4, 6 and 7 stay stacked on GND, which ROHM permits.
            check_pins(item, pin_layout(&item.name)?)?;
        }
    }
    if seen.len() != 44 {
        return Err(format!("expected 44 ROHM LDOs, listed {}", seen.len()));
    }
    Ok(())
}

#[test]
fn rohm_to252_5_top_view_follows_rohm_land_pattern() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/TIARA.pretty")
        .join(format!("{ROHM_TO252}.kicad_mod"));
    let items = files::load(&path, None)?;
    let Asset::Footprint(model) = &items.first().ok_or("missing ROHM TO252-5")?.asset else {
        return Err("expected ROHM TO252-5 footprint".into());
    };
    let pads: Vec<_> = model
        .pads
        .iter()
        .filter(|pad| !pad.number.trim().is_empty())
        .collect();
    if pads.len() != 5 {
        return Err(format!("expected 5 numbered pads, found {}", pads.len()));
    }
    // KiCad y grows downwards: leads at the bottom, pin 1 lower left. Copper
    // spans 11mm: 7mm fin, 1.5mm gap, 2.5mm leads, centred on its extents.
    // Lead 3 is trimmed and NC, so pad 3 is the grounded fin alone.
    let expected = [
        ("1", [-2.54, 4.25], [0.76, 2.5]),
        ("2", [-1.27, 4.25], [0.76, 2.5]),
        ("3", [0.0, -2.0], [7.0, 7.0]),
        ("4", [1.27, 4.25], [0.76, 2.5]),
        ("5", [2.54, 4.25], [0.76, 2.5]),
    ];
    for (number, at, size) in expected {
        let mut found = pads.iter().filter(|pad| pad.number == number);
        let pad = found
            .next()
            .ok_or_else(|| format!("missing pad {number}"))?;
        if found.next().is_some() {
            return Err(format!("pad {number} appears twice"));
        }
        if pad.shape != "rect"
            || !pad.layers.iter().any(|layer| layer == "F.Cu")
            || !pad.layers.iter().any(|layer| layer == "F.Mask")
            || pad.layers.iter().any(|layer| layer == "F.Paste") != (number != "3")
        {
            return Err(format!("pad {number} has unexpected shape or layers"));
        }
        let actual = [
            pad.position_mm[0],
            pad.position_mm[1],
            pad.size_mm[0],
            pad.size_mm[1],
        ];
        let wanted = [at[0], at[1], size[0], size[1]];
        if actual
            .iter()
            .zip(wanted)
            .any(|(got, want)| (got - want).abs() > 1e-6)
        {
            return Err(format!("pad {number}: {actual:?} != {wanted:?}"));
        }
    }
    Ok(())
}
