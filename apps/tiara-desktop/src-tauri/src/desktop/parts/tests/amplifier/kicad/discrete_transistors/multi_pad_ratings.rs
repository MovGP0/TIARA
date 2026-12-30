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

const IR_SO_8: Package = (
    "TIARA:Infineon_SOIC-8_3.9x4.9mm_P1.27mm",
    "Infineon?SOIC?8*3.9x4.9mm*P1.27mm*",
);
const ONSEMI_SO_8: Package = (
    "TIARA:onsemi_SOIC-8_3.9x4.9mm_P1.27mm",
    "onsemi?SOIC?8*3.9x4.9mm*P1.27mm*",
);
const SO_8: Package = (
    "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm",
    "SOIC*3.9x4.9mm*P1.27mm*",
);
const MICRO_8: Package = ("Package_SO:MSOP-8_3x3mm_P0.65mm", "MSOP*3x3mm*P0.65mm*");

const P_CHANNEL: [&str; 5] = [
    "IRFTS9342PBF",
    "PMN48XP",
    "IRF7404",
    "FDS9435A",
    "IRF7606PBF",
];
// FDC2512 is discontinued under PD24446X.
// Status belongs to an order code, not to the whole device family.
fn lifecycle(name: &str) -> &'static str {
    match name {
        "FDS6630A" => ", obsolete",
        "IRF7403" => ", IRF7403TRPBF discontinued (EOL)",
        "IRF7404" => ", IRF7404TRPBF discontinued (EOL), IRF7404PBF obsolete",
        "IRF7606PBF" => ", IRF7606TRPBF discontinued (EOL)",
        "FDC2512" | "IRFTS9342PBF" => ", discontinued (EOL)",
        _ => "",
    }
}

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
    ("IRF8721PBF-1", "https://www.infineon.com/assets/row/public/documents/non-assigned/49/irf8721pbf-1.pdf",
        IR_SO_8, "30V", ("14A", "Ta=25°C, VGS=10V"), ("8.5mOhm", "10V", "14A"),
        ("SO-8", "Infineon International Rectifier HEXFET SO-8 avalanche")),
    ("FDS2734", "https://www.onsemi.com/pdf/datasheet/fds2734-d.pdf",
        ONSEMI_SO_8, "250V", ("3A", "Ta=25°C, 1in² 2oz Cu"), ("117mOhm", "10V", "3A"),
        ("SO-8", "onsemi Fairchild SO-8 avalanche")),
    ("FDS6630A", "https://www.onsemi.com/pdf/datasheet/fds6630a-d.pdf",
        ONSEMI_SO_8, "30V", ("6.5A", "Ta=25°C, 1in² 2oz Cu"), ("38mOhm", "10V", "6.5A"),
        ("SO-8", "onsemi Fairchild SO-8")),
    ("IRF7403", "https://www.infineon.com/assets/row/public/documents/24/49/infineon-irf7403-datasheet-en.pdf",
        IR_SO_8, "30V", ("8.5A", "Ta=25°C, VGS=10V"), ("22mOhm", "10V", "4A"),
        ("SO-8", "Infineon International Rectifier HEXFET SO-8")),
    ("Si4162DY", "https://www.vishay.com/docs/68967/si4162dy.pdf",
        SO_8, "30V", ("13.6A", "Ta=25°C, 1in² FR4, t=10s"), ("7.9mOhm", "10V", "20A"),
        ("SO-8", "Vishay Siliconix SO-8 avalanche")),
    ("IRF7404", "https://www.infineon.com/assets/row/public/documents/24/49/infineon-irf7404-datasheet-en.pdf",
        IR_SO_8, "-20V", ("-6.7A", "Ta=25°C, VGS=-4.5V"), ("40mOhm", "-4.5V", "-3.2A"),
        ("SO-8", "Infineon International Rectifier HEXFET SO-8")),
    ("FDS9435A", "https://www.onsemi.com/pdf/datasheet/fds9435a-d.pdf",
        ONSEMI_SO_8, "-30V", ("-5.3A", "Ta=25°C, 1in² 2oz Cu"), ("50mOhm", "-10V", "-5.3A"),
        ("SO-8", "onsemi Fairchild SO-8")),
    ("IRF7606PBF", "https://www.infineon.com/assets/row/public/documents/24/49/infineon-irf7606-datasheet-en.pdf",
        MICRO_8, "-30V", ("-3.6A", "Ta=25°C, VGS=-10V, date code 505 or later"), ("90mOhm", "-10V", "-2.4A"),
        ("Micro8 (MSOP-8)", "Infineon International Rectifier HEXFET Micro8 (MSOP-8)")),
    ("IRF7607PBF", "https://www.infineon.com/assets/row/public/documents/non-assigned/49/infineon-irf7607-datasheet-en.pdf",
        MICRO_8, "20V", ("6.5A", "Ta=25°C, VGS=4.5V"), ("30mOhm", "4.5V", "6.5A"),
        ("Micro8 (MSOP-8)", "Infineon International Rectifier HEXFET Micro8 (MSOP-8)")),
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
    let status = lifecycle(name);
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
    let status = match lifecycle(name) {
        "" => "",
        ", obsolete" => "obsolete",
        _ => "discontinued obsolete EOL",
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
        let eight = [SO_8, ONSEMI_SO_8, IR_SO_8, MICRO_8].contains(&part.2);
        assert_eq!(
            super::stacked_mosfets::eight_leads(name),
            eight,
            "{name} eight-lead dispatch"
        );
        assert_eq!(super::egan::contains(name), epc, "{name} eGaN dispatch");
        assert_eq!(
            super::stacked_mosfets::six_leads(name),
            !epc && !eight,
            "{name} six-lead dispatch"
        );
        check_description(component, part);
        check_keywords(component, part);
    }
    assert_eq!(names.len(), 24);
    Ok(())
}
