use super::super::{Asset, Path, files};
use super::Component;
use std::collections::BTreeSet;

// Footprint and footprint filter.
type Package = (&'static str, &'static str);

const SOT_23_6: Package = ("Package_TO_SOT_SMD:SOT-23-6", "SOT?23?6*");
const TSOT_23_6: Package = ("Package_TO_SOT_SMD:TSOT-23-6", "TSOT?23?6*");
const SUPER_SOT_6: Package = ("Package_TO_SOT_SMD:SuperSOT-6", "SuperSOT?6*");
const SOT_363: Package = ("Package_TO_SOT_SMD:SOT-363_SC-70-6", "SOT?363*SC?70?6*");
const TSOP_6: Package = (
    "Package_SO:TSOP-6_1.65x3.05mm_P0.95mm",
    "TSOP*1.65x3.05mm*P0.95mm*",
);
const INFINEON_TSOP_6: Package = (
    "TIARA:Infineon_TSOP-6_1.625x2.9mm_P0.95mm",
    "Infineon?TSOP*1.625x2.9mm*P0.95mm*",
);
const EPC_DIE: Package = (
    "TIARA:EPC_BGA-4_0.9x0.9mm_Layout2x2_P0.45mm",
    "EPC?BGA*0.9x0.9mm?Layout2x2?P0.45mm*",
);

const P_CHANNEL: [&str; 2] = ["IRFTS9342PBF", "PMN48XP"];
// FDC2512 is discontinued under PD24446X.
const DISCONTINUED: [&str; 2] = ["FDC2512", "IRFTS9342PBF"];

// Name, datasheet, package, VDS, ID with its condition, maximum RDS(on) with
// the gate voltage and drain current of that test, then the features and case
// ending the description, and the maker, case and feature keywords.
type Part = (
    &'static str,
    &'static str,
    Package,
    &'static str,
    (&'static str, &'static str),
    (&'static str, &'static str, &'static str),
    (&'static str, &'static str),
);

#[rustfmt::skip]
const PARTS: &[Part] = &[
    ("DMN3033LDM", "https://www.diodes.com/assets/Datasheets/ds31345.pdf",
        SOT_23_6, "30V", ("6.9A", "Ta=25°C, 1in² 2oz Cu, t≤10s"), ("33mOhm", "10V", "6.9A"),
        ("SOT-23-6 (SOT-26)", "Diodes SOT-26 AEC-Q101")),
    ("RQ6E080AJ", "https://fscdn.rohm.com/en/products/databook/datasheet/discrete/transistor/mosfet/rq6e080ajtcr-e.pdf",
        TSOT_23_6, "30V", ("8A", "Ta=25°C"), ("16.5mOhm", "4.5V", "8A"),
        ("TSOT-23-6 (TSMT6)", "ROHM Low-Threshold SOT-457T SC-95 TSMT6 2.5V-drive avalanche")),
    ("RSQ030N08HZG", "https://fscdn.rohm.com/en/products/databook/datasheet/discrete/transistor/mosfet/rsq030n08hzgtr-e.pdf",
        TSOT_23_6, "80V", ("3A", "Ta=25°C"), ("131mOhm", "10V", "3A"),
        ("gate ESD protection, TSOT-23-6 (TSMT6)", "ROHM SOT-457T SC-95 TSMT6 ESD AEC-Q101 4.5V-drive")),
    ("FDC2512", "https://www.onsemi.com/pdf/datasheet/fdc2512-d.pdf",
        SUPER_SOT_6, "150V", ("1.4A", "Ta=25°C, 1in² 2oz Cu"), ("425mOhm", "10V", "1.4A"),
        ("SuperSOT-6", "onsemi SuperSOT-6 avalanche")),
    ("FDC86244", "https://www.onsemi.com/pdf/datasheet/fdc86244-d.pdf",
        SUPER_SOT_6, "150V", ("2.3A", "Ta=25°C, 1in² 2oz Cu"), ("144mOhm", "10V", "2.3A"),
        ("SuperSOT-6", "onsemi SuperSOT-6 avalanche")),
    ("IRFTS9342PBF", "https://www.infineon.com/assets/row/public/documents/24/49/infineon-irfts9342-datasheet-en.pdf",
        INFINEON_TSOP_6, "-30V", ("-5.8A", "Ta=25°C, 1in² PCB"), ("40mOhm", "-10V", "-5.8A"),
        ("TSOP-6", "Infineon International Rectifier HEXFET TSOP-6")),
    ("PMN48XP", "https://assets.nexperia.com/documents/data-sheet/PMN48XP.pdf",
        TSOP_6, "-20V", ("-4.1A", "Ta=25°C, VGS=-4.5V, 6cm² drain pad"), ("55mOhm", "-4.5V", "-2.4A"),
        ("TSOP-6 (SOT457)", "Nexperia Trench SOT457 TSOP-6")),
    ("Si1442DH", "https://www.vishay.com/docs/63772/si1442dh.pdf",
        SOT_363, "12V", ("4A", "Ta=25°C, 1in² PCB, t=5s, package limit"), ("20mOhm", "4.5V", "6A"),
        ("SC-70-6 (SOT-363)", "Vishay TrenchFET SC-70-6 SOT-363")),
    ("Si3456DDV", "https://www.vishay.com/docs/69075/si3456ddv.pdf",
        TSOP_6, "30V", ("5A", "Ta=25°C, 1in² PCB, t=5s"), ("40mOhm", "10V", "5A"),
        ("TSOP-6", "Vishay TrenchFET TSOP-6")),
    ("EPC2035", "https://epc-co.com/epc/Portals/0/epc/documents/datasheets/EPC2035_datasheet.pdf",
        EPC_DIE, "60V", ("1.7A", "Ta=25°C, RthJA=546°C/W"), ("45mOhm", "5V", "1A"),
        ("4-bump die, 0.9x0.9mm, 0.45mm pitch", "EPC")),
    ("EPC2036", "https://epc-co.com/epc/Portals/0/epc/documents/datasheets/EPC2036_datasheet.pdf",
        EPC_DIE, "100V", ("1.7A", "Ta=25°C, RthJA=340°C/W"), ("73mOhm", "5V", "1A"),
        ("4-bump die, 0.9x0.9mm, 0.45mm pitch", "EPC")),
    ("EPC2037", "https://epc-co.com/epc/Portals/0/epc/documents/datasheets/EPC2037_datasheet.pdf",
        EPC_DIE, "100V", ("1.7A", "Ta=25°C, RthJA=44°C/W"), ("550mOhm", "5V", "0.1A"),
        ("top connected to source, 4-bump die, 0.9x0.9mm, 0.45mm pitch", "EPC")),
    ("EPC2038", "https://epc-co.com/epc/Portals/0/epc/documents/datasheets/EPC2038_datasheet.pdf",
        EPC_DIE, "100V", ("0.5A", "Ta=25°C, RthJA=100°C/W"), ("3300mOhm", "5V", "0.05A"),
        ("integrated reverse gate clamp diode, 4-bump die, 0.9x0.9mm, 0.45mm pitch", "EPC gate clamp")),
    ("EPC2203", "https://epc-co.com/epc/Portals/0/epc/documents/datasheets/EPC2203_datasheet.pdf",
        EPC_DIE, "80V", ("1.7A", "Ta=25°C, RthJA=314°C/W"), ("80mOhm", "5V", "1A"),
        ("4-bump die, 0.9x0.9mm, 0.45mm pitch", "EPC AEC-Q101 automotive")),
    ("EPC2219", "https://epc-co.com/epc/Portals/0/epc/documents/datasheets/EPC2219_datasheet.pdf",
        EPC_DIE, "65V", ("0.5A", "Ta=25°C"), ("3300mOhm", "5V", "0.05A"),
        ("integrated reverse gate clamp diode, 4-bump die, 0.9x0.9mm, 0.45mm pitch",
            "EPC gate clamp AEC-Q101 automotive")),
];

// The whole text must match, so a stray status or condition fails as well as a
// missing one.
fn check_description(component: &Component, part: &Part) {
    let &(name, _, package, voltage, (current, condition), (resistance, gate, load), (tail, _)) =
        part;
    let negative = P_CHANNEL.contains(&name);
    for value in [voltage, current, gate, load] {
        assert_eq!(value.starts_with('-'), negative, "{name} sign of {value}");
    }
    let channel = if negative { "P" } else { "N" };
    let device = if package == EPC_DIE {
        "GaN FET"
    } else {
        "MOSFET"
    };
    let status = if DISCONTINUED.contains(&name) {
        ", discontinued (EOL)"
    } else {
        ""
    };
    let expected = format!(
        "{channel}-Channel enhancement-mode {device}, {voltage} VDS, {current} ID ({condition}), \
         {resistance} max RDS(on) at VGS={gate} and ID={load}, {tail}{status}"
    );
    assert_eq!(
        component.field("Description"),
        expected,
        "{name} description"
    );
}

fn check_keywords(component: &Component, part: &Part) {
    let &(name, _, package, .., (_, specific)) = part;
    let technology = if package == EPC_DIE {
        "N-Channel eGaN GaN HEMT gallium nitride FET"
    } else if P_CHANNEL.contains(&name) {
        "P-Channel PMOS MOSFET"
    } else {
        "N-Channel NMOS MOSFET"
    };
    let status = if DISCONTINUED.contains(&name) {
        "discontinued obsolete EOL"
    } else {
        ""
    };
    let required = [specific, technology, "enhancement", status].join(" ");
    let required: BTreeSet<&str> = required.split_whitespace().collect();
    let actual: BTreeSet<&str> = component.field("ki_keywords").split_whitespace().collect();
    assert_eq!(actual, required, "{name} keywords");
}

#[test]
fn multi_pad_fets_keep_ratings_status_and_footprints() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_FET.kicad_sym");
    let items = files::load(&path, None)?;
    let mut names = BTreeSet::new();
    for part in PARTS {
        let &(name, sheet, (footprint, filter), ..) = part;
        assert!(names.insert(name), "{name} listed twice");
        let mut symbols = items.iter().filter_map(|item| match &item.asset {
            Asset::Symbol(symbol) if item.name == name => Some(symbol),
            _ => None,
        });
        let component = symbols.next().ok_or_else(|| format!("{name} is missing"))?;
        assert!(symbols.next().is_none(), "{name} appears twice");
        for (field, expected) in [
            ("Value", name),
            ("Footprint", footprint),
            ("ki_fp_filters", filter),
            ("Datasheet", sheet),
        ] {
            assert_eq!(component.field(field), expected, "{name} {field}");
        }
        assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
        let epc = part.2 == EPC_DIE;
        assert_eq!(super::egan::contains(name), epc, "{name} eGaN dispatch");
        assert_eq!(
            super::six_lead::contains(name),
            !epc,
            "{name} six-lead dispatch"
        );
        check_description(component, part);
        check_keywords(component, part);
    }
    assert_eq!(names.len(), 15);
    Ok(())
}
