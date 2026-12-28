//! Artesyn ATA, RECOM RPA60, Analog Devices `ADuM6000`, Silvertel `Ag9905LP`
//! and MEAN WELL NSD10 isolated converters, checked against the selection,
//! isolation and pin tables in their datasheets.

use std::collections::BTreeSet;

use super::enabled_ldo::Pin;
use super::isolated_converter::{Frame, check_layout};
use super::*;

const LIBRARY: &str = "Converter_DCDC";
const RECORDS: usize = 1174;
const COUNT: usize = 24;
const DUALS: usize = 7;

const WIDE: Frame = Frame {
    left: -5,
    right: 5,
    top: 2,
};
const TALL: Frame = Frame {
    left: -5,
    right: 5,
    top: 3,
};
const NARROW: Frame = Frame {
    left: -4,
    right: 4,
    top: 1,
};
const FLAT: Frame = Frame {
    left: -5,
    right: 5,
    top: 1,
};

type Groups = &'static [&'static [&'static str]];

const UNGROUPED: Groups = &[];
const AG_GROUPS: Groups = &[&["1", "2"], &["5", "6"], &["7", "8"]];

const ATA_SINGLE_PINS: &[Pin] = &[
    ("1", "-VIN", "power_in", false),
    ("2", "ON/OFF", "input", false),
    ("7", "NC", "no_connect", true),
    ("8", "NC", "no_connect", true),
    ("9", "+VOUT", "power_out", false),
    ("10", "-VOUT", "power_out", false),
    ("16", "+VIN", "power_in", false),
];

const ATA_DUAL_PINS: &[Pin] = &[
    ("1", "-VIN", "power_in", false),
    ("2", "ON/OFF", "input", false),
    ("7", "NC", "no_connect", true),
    ("8", "COM", "power_out", false),
    ("9", "+VOUT", "power_out", false),
    ("10", "-VOUT", "power_out", false),
    ("16", "+VIN", "power_in", false),
];

const RPA_PINS: &[Pin] = &[
    ("1", "+VIN", "power_in", false),
    ("2", "-VIN", "power_in", false),
    ("3", "NC", "no_connect", true),
    ("4", "Trim", "input", false),
    ("5", "-VOUT", "power_out", false),
    ("6", "+VOUT", "power_out", false),
];

/// The no-connect pads stay visible on the SOIC-16 part.
const ADUM_PINS: &[Pin] = &[
    ("1", "VDD1", "power_in", false),
    ("2", "GND1", "power_in", false),
    ("3", "NC", "no_connect", false),
    ("4", "RC_IN", "input", false),
    ("5", "RC_OUT", "output", false),
    ("6", "RC_SEL", "input", false),
    ("7", "VDD1", "power_in", false),
    ("8", "GND1", "power_in", false),
    ("9", "GND_ISO", "power_out", false),
    ("10", "V_ISO", "passive", false),
    ("11", "NC", "no_connect", false),
    ("12", "NC", "no_connect", false),
    ("13", "V_SEL", "input", false),
    ("14", "NC", "no_connect", false),
    ("15", "GND_ISO", "passive", false),
    ("16", "V_ISO", "power_out", false),
];

/// Pads 1 and 2, 5 and 6, and 7 and 8 are native stacks with the even pad hidden.
const AG_PINS: &[Pin] = &[
    ("1", "+VDC", "power_out", false),
    ("2", "+VDC", "passive", true),
    ("3", "-VDC", "power_out", false),
    ("4", "ADJ", "passive", false),
    ("5", "VIN+", "power_in", false),
    ("6", "VIN+", "passive", true),
    ("7", "VIN-", "power_in", false),
    ("8", "VIN-", "passive", true),
];

const NSD_DUAL_PINS: &[Pin] = &[
    ("1", "+IN", "power_in", false),
    ("2", "-IN", "power_in", false),
    ("3", "+OUT", "power_out", false),
    ("4", "Common", "power_out", false),
    ("5", "-OUT", "power_out", false),
    ("6", "Control", "input", false),
];

const NSD_SINGLE_PINS: &[Pin] = &[
    ("1", "+IN", "power_in", false),
    ("2", "-IN", "power_in", false),
    ("3", "+OUT", "power_out", false),
    ("4", "NC", "no_connect", true),
    ("5", "-OUT", "power_out", false),
    ("6", "Control", "input", false),
];

const ATA_STEM: &str = "Converter_DCDC_Artesyn_ATA_SMD";
const RPA_STEM: &str = "Converter_DCDC_RECOM_RPA60-xxxxSFW";
const AG_STEM: &str = "Converter_DCDC_Silvertel_Ag99xxLP_THT";
const NSD_STEM: &str = "Converter_DCDC_MeanWell_NSD10_THT";
const ADUM_FILTERS: &str = "SOIC*7.5x12.8mm*P1.27mm* SOIC*7.5x10.3mm*P1.27mm*";

const ATA_SHEET: &str = "https://www.advancedenergy.com/getmedia/71c6c5cd-5033-4d43-8e3d-8b5b18c40fde/ENG-ATA3W-235-01-11-29-24.pdf";
const RPA_SHEET: &str = "https://recom-power.com/pdf/Powerline_DC-DC/RPA60-FW.pdf";
const ADUM_SHEET: &str =
    "https://www.analog.com/media/en/technical-documentation/data-sheets/adum6000.pdf";
const AG_SHEET: &str = "https://silvertel.com/images/datasheets/Ag9900M-datasheet-ultra-miniature-isolated-Power-over-Ethernet-POE-module.pdf";
const NSD_DUAL_SHEET: &str = "https://www.meanwell.com/Upload/PDF/NSD10-D/NSD10-D-SPEC.PDF";
const NSD_SINGLE_SHEET: &str = "https://www.meanwell.com/Upload/PDF/NSD10-S/NSD10-S-SPEC.PDF";

/// ATA input code and input range in volts.
type Input = (&'static str, &'static str);

/// ATA output code, volts, milliamps (per rail when dual), watts and whether dual.
type Out = (&'static str, &'static str, u16, u8, bool);

/// RECOM output code, volts and milliamps.
type Trimmed = (&'static str, &'static str, u16);

const ATA_INPUTS: &[Input] = &[("18", "9-36"), ("36", "18-75")];

const ATA_OUTPUTS: &[Out] = &[
    ("A", "5", 600, 3, false),
    ("B", "12", 250, 3, false),
    ("C", "15", 200, 3, false),
    ("F", "3.3", 600, 2, false),
    ("H", "24", 125, 3, false),
    ("AA", "5", 300, 3, true),
    ("BB", "12", 125, 3, true),
    ("CC", "15", 100, 3, true),
];

const RPA_OUTPUTS: &[Trimmed] = &[
    ("05", "5", 12_000),
    ("12", "12", 5000),
    ("15", "15", 4000),
    ("24", "24", 2500),
];

struct Spec {
    name: String,
    sheet: &'static str,
    stem: &'static str,
    filters: &'static str,
    frame: Frame,
    pins: &'static [Pin],
    groups: Groups,
    description: String,
    keywords: String,
}

fn ata(input: Input, out: Out) -> Spec {
    let (code, vin) = input;
    let (rail, volts, ma, watts, dual) = out;
    let (output, rails, pins) = if dual {
        (
            format!("±{volts}V output at {ma}mA per rail"),
            "dual",
            ATA_DUAL_PINS,
        )
    } else {
        (
            format!("{volts}V output at {ma}mA"),
            "single",
            ATA_SINGLE_PINS,
        )
    };
    Spec {
        name: format!("ATA00{rail}{code}S-L"),
        sheet: ATA_SHEET,
        stem: ATA_STEM,
        filters: ATA_STEM,
        frame: WIDE,
        pins,
        groups: UNGROUPED,
        description: format!(
            "Advanced Energy Artesyn ATA isolated {watts}W DC/DC converter, {vin}VDC input, {output}, remote on/off, 1500VDC isolation, SMD"
        ),
        keywords: format!("Artesyn ATA isolated DC/DC remote {rails}"),
    }
}

fn rpa(out: Trimmed) -> Spec {
    let (code, volts, ma) = out;
    Spec {
        name: format!("RPA60-24{code}SFW"),
        sheet: RPA_SHEET,
        stem: RPA_STEM,
        filters: RPA_STEM,
        frame: WIDE,
        pins: RPA_PINS,
        groups: UNGROUPED,
        description: format!(
            "RECOM RPA60-FW isolated 60W DC/DC converter, 9-36VDC input, {volts}V output at {ma}mA, trim ±10%, no CTRL pin, 1500VDC isolation test (60s), 2x1 inch"
        ),
        keywords: "RECOM isolated DC/DC single trim".to_owned(),
    }
}

fn individual_models() -> [Spec; 4] {
    [
        Spec {
            name: "ADuM6000".to_owned(),
            sheet: ADUM_SHEET,
            stem: "",
            filters: ADUM_FILTERS,
            frame: TALL,
            pins: ADUM_PINS,
            groups: UNGROUPED,
            description: "Analog Devices ADuM6000 isolated DC/DC converter, 3.0-5.5V input, selectable 3.3V or 5V output, up to 400mW at 5V in and out, 5000Vrms isolation test (60s), SOIC-16 RW or RI".to_owned(),
            keywords: "Analog Devices isoPower isolated DC/DC master slave".to_owned(),
        },
        Spec {
            name: "Ag9905LP".to_owned(),
            sheet: AG_SHEET,
            stem: AG_STEM,
            filters: AG_STEM,
            frame: NARROW,
            pins: AG_PINS,
            groups: AG_GROUPS,
            description: "Silvertel Ag9905-LP isolated IEEE 802.3af PoE module, 36-57VDC input, 5V output at 1.4A, 7W at 70°C and 4.5W at 85°C, 1500VDC impulse test, low-profile DIL-8".to_owned(),
            keywords: "Silvertel Ag9905-LP isolated PoE DC/DC IEEE 802.3af".to_owned(),
        },
        Spec {
            name: "NSD10-xxDyy".to_owned(),
            sheet: NSD_DUAL_SHEET,
            stem: NSD_STEM,
            filters: NSD_STEM,
            frame: FLAT,
            pins: NSD_DUAL_PINS,
            groups: UNGROUPED,
            description: "MEAN WELL NSD10-D series isolated regulated DC/DC converter, 9.8-36VDC (12) or 22-72VDC (48) input, dual ±5/±12/±15V outputs, pin 4 common, remote on/off, 1000VDC isolation".to_owned(),
            keywords: "MEAN WELL isolated DC/DC regulated dual remote".to_owned(),
        },
        Spec {
            name: "NSD10-xxSyy".to_owned(),
            sheet: NSD_SINGLE_SHEET,
            stem: NSD_STEM,
            filters: NSD_STEM,
            frame: NARROW,
            pins: NSD_SINGLE_PINS,
            groups: UNGROUPED,
            description: "MEAN WELL NSD10-S series isolated regulated DC/DC converter, 9.8-36VDC (12) or 22-72VDC (48) input, single 3.3/5/9/12/15V output (8.25W at 3.3V), pin 4 NC, remote on/off, 1000VDC isolation".to_owned(),
            keywords: "MEAN WELL isolated DC/DC regulated single remote".to_owned(),
        },
    ]
}

fn specs() -> Vec<Spec> {
    let atas = ATA_INPUTS
        .iter()
        .flat_map(|&input| ATA_OUTPUTS.iter().map(move |&out| ata(input, out)));
    atas.chain(RPA_OUTPUTS.iter().copied().map(rpa))
        .chain(individual_models())
        .collect()
}

fn in_scope(name: &str) -> bool {
    ["ATA00", "RPA60", "ADuM6000", "Ag9905LP", "NSD10-"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

fn find<'a>(items: &'a [Item], name: &str) -> Result<&'a Item, String> {
    let mut matches = items.iter().filter(|item| item.name == name);
    let item = matches.next().ok_or_else(|| format!("{name} is missing"))?;
    if matches.next().is_some() {
        return Err(format!("{name} appears twice"));
    }
    Ok(item)
}

fn check_spec(items: &[Item], spec: &Spec, saved: &Path) -> Result<(), String> {
    let name = spec.name.as_str();
    let item = find(items, name)?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    let footprint = if spec.stem.is_empty() {
        String::new()
    } else {
        format!("{LIBRARY}:{}", spec.stem)
    };
    let expected = [
        ("Reference", "U"),
        ("Value", name),
        ("Footprint", footprint.as_str()),
        ("Datasheet", spec.sheet),
        ("Description", spec.description.as_str()),
        ("ki_keywords", spec.keywords.as_str()),
        ("ki_fp_filters", spec.filters),
    ];
    for (field, value) in expected {
        assert_eq!(symbol.field(field), value, "{name} {field}");
    }
    check_layout(item, spec.pins, saved, spec.groups, spec.frame)
}

fn check_styles(items: &[Item]) -> Result<(), String> {
    assert_eq!(items.len(), RECORDS, "isolated library records");
    for item in items {
        let name = item.name.as_str();
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(format!("{name} is not a symbol"));
        };
        assert_eq!(
            symbol.body_styles,
            ["Standard", "IEC 60617"],
            "{name} body styles"
        );
    }
    Ok(())
}

fn check_owned(items: &[Item], names: &BTreeSet<&str>) {
    for item in items {
        let name: &str = &item.name;
        if in_scope(name) {
            assert!(names.contains(name), "{name} is not in the special tables");
        }
    }
}

fn check_matrix(specs: &[Spec], names: &BTreeSet<&str>) {
    assert_eq!(names.len(), specs.len(), "duplicate special isolated rows");
    assert_eq!(names.len(), COUNT);
    assert!(
        names.iter().all(|name| in_scope(name)),
        "special isolated row outside scope"
    );
    let counts = [
        ("ATA00", 16),
        ("RPA60", 4),
        ("ADuM6000", 1),
        ("Ag9905LP", 1),
        ("NSD10-", 2),
    ];
    for (prefix, count) in counts {
        let found = names.iter().filter(|name| name.starts_with(prefix)).count();
        assert_eq!(found, count, "{prefix} rows");
    }
    let duals = specs
        .iter()
        .filter(|spec| spec.keywords.contains(" dual"))
        .count();
    assert_eq!(duals, DUALS, "dual special isolated rows");
    for spec in specs {
        for group in spec.groups {
            assert!(group.is_sorted(), "{} pad group order", spec.name);
        }
    }
}

#[test]
fn isolated_special_matrix_is_complete() -> Result<(), String> {
    let specs = specs();
    let names: BTreeSet<&str> = specs.iter().map(|spec| spec.name.as_str()).collect();
    check_matrix(&specs, &names);
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_DCDC_Isolated.kicad_sym");
    let items = files::load(&path, None)?;
    check_styles(&items)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("isolated_special.tsm");
    for spec in &specs {
        check_spec(&items, spec, &saved)?;
    }
    check_owned(&items, &names);
    Ok(())
}
