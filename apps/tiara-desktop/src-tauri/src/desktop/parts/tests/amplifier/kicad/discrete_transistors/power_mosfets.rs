use super::super::{Asset, Path, files};
use super::Component;
use std::collections::BTreeSet;

// Package name in the metadata and its footprint.
type Package = (&'static str, &'static str);

const TO_220: Package = ("TO-220", "Package_TO_SOT_THT:TO-220-3_Vertical");
const FULL_PAK: Package = (
    "TO-220 Full-Pak",
    "TIARA:Infineon_TO-220_FullPak-3_P2.54mm_Vertical",
);
const TO_247: Package = ("TO-247", "TIARA:Infineon_TO-247-3_P5.46mm_Vertical");
const TO_252: Package = ("TO-252", "Package_TO_SOT_SMD:TO-252-2");
const TO_262: Package = ("TO-262", "Package_TO_SOT_THT:TO-262-3_Vertical");
const TO_263: Package = ("TO-263", "Package_TO_SOT_SMD:TO-263-2");

// Conditions of the continuous drain current.
const TC25: &str = "Tc=25°C";
const LIMITED: &str = "Tc=25°C, package limit";

// Name, datasheet document, package, VDS, ID with its condition, then maximum
// RDS(on) with the gate voltage and drain current of that test.
type Part = (
    &'static str,
    &'static str,
    Package,
    &'static str,
    (&'static str, &'static str),
    (&'static str, &'static str, &'static str),
);

// Supplier keywords, datasheet host and parts.
type Supplier = (&'static str, &'static str, &'static [Part]);

#[rustfmt::skip]
const SUPPLIERS: &[Supplier] = &[
    ("Fairchild", "media.digikey.com", &[
        ("BUZ11", "BUZ11.pdf", TO_220, "50V", ("30A", "Tc=30°C"), ("40mOhm", "10V", "15A")),
    ]),
    ("Siemens", "alhekmh.com", &[
        ("BUZ31", "BUZ31.pdf", TO_220, "200V", ("13.5A", "Tc=28°C"), ("200mOhm", "10V", "8.5A")),
    ]),
    ("Infineon", "radio-hobby.org", &[
        ("BUZ31L", "buz31%20l.pdf", TO_220, "200V", ("13.5A", "Tc=28°C"), ("200mOhm", "5V", "7A")),
    ]),
    ("Infineon", "www.infineon.com", &[
        ("BUZ31H3046", "buz31h3046", TO_262, "200V", ("14.5A", "Tc=30°C"), ("200mOhm", "5V", "9A")),
        ("IPD50R380CE", "ipd50r380ce", TO_252, "500V", ("14.1A", TC25), ("380mOhm", "13V", "3.2A")),
        ("IPD50R3K0CE", "ipd50r3k0ce", TO_252, "500V", ("2.6A", TC25), ("3Ohm", "13V", "0.4A")),
        ("IPP060N06N", "ipp060n06n", TO_220, "60V", ("45A", TC25), ("6mOhm", "10V", "45A")),
    ]),
    ("Infineon International Rectifier", "www.infineon.com", &[
        ("IRF3205", "irf3205", TO_220, "55V", ("75A", LIMITED), ("8mOhm", "10V", "62A")),
        ("IRF4905", "irf4905", TO_220, "-55V", ("-74A", TC25), ("20mOhm", "-10V", "-38A")),
        ("IRF540N", "irf540n", TO_220, "100V", ("33A", TC25), ("44mOhm", "10V", "16A")),
        ("IRF9540N", "irf9540n", TO_220, "-100V", ("-23A", TC25), ("117mOhm", "-10V", "-11A")),
        ("IRFP4468PbF", "irfp4468", TO_247, "100V", ("195A", TC25), ("2.6mOhm", "10V", "180A")),
        ("IRFP4668PbF", "irfp4668", TO_247, "200V", ("130A", TC25), ("9.7mOhm", "10V", "81A")),
        ("IRFS4115", "irfs4115", TO_263, "150V", ("99A", TC25), ("12.1mOhm", "10V", "62A")),
        ("IRFS4127", "irfs4127", TO_263, "200V", ("72A", TC25), ("22mOhm", "10V", "44A")),
        ("IRFS4227", "irfs4227", TO_263, "200V", ("62A", TC25), ("26mOhm", "10V", "46A")),
        ("IRFS4229", "irfs4229", TO_263, "250V", ("45A", TC25), ("48mOhm", "10V", "26A")),
        ("IRFS4310Z", "irfs4310z", TO_263, "100V", ("120A", LIMITED), ("6mOhm", "10V", "75A")),
        ("IRFS4321", "irfs4321", TO_263, "150V", ("75A", LIMITED), ("15mOhm", "10V", "33A")),
        ("IRLB8721PBF", "irlb8721", TO_220, "30V", ("62A", TC25), ("8.7mOhm", "10V", "31A")),
        ("IRLIZ44N", "irliz44n", FULL_PAK, "55V", ("30A", TC25), ("22mOhm", "10V", "17A")),
        ("IRLZ34N", "irlz34n", TO_220, "55V", ("30A", TC25), ("35mOhm", "10V", "16A")),
        ("IRLZ44N", "irlz44n", TO_220, "55V", ("47A", TC25), ("22mOhm", "10V", "25A")),
    ]),
    ("onsemi Fairchild", "www.onsemi.com", &[
        ("FQP27P06", "fqp27p06", TO_220, "-60V", ("-27A", TC25), ("70mOhm", "-10V", "-13.5A")),
    ]),
    ("Vishay Siliconix", "www.vishay.com", &[
        ("IRF740", "91054.pdf", TO_220, "400V", ("10A", TC25), ("550mOhm", "10V", "6A")),
        ("IRLZ24", "irlz24.pdf", TO_220, "60V", ("17A", TC25), ("100mOhm", "5V", "10A")),
        ("SUD08P06-155L", "sud08p06-155l", TO_252, "-60V", ("-8.2A", TC25), ("155mOhm", "-10V", "-5A")),
        ("SUD09P10-195", "SUD09P10.pdf", TO_252, "-100V", ("-8.8A", TC25), ("195mOhm", "-10V", "-3.6A")),
        ("SUD19P06-60", "sud19p06-60", TO_252, "-60V", ("-18.3A", TC25), ("60mOhm", "-10V", "-10A")),
        ("SUD45P03-09", "sud45p03.pdf", TO_252, "-30V", ("-45A", LIMITED), ("8.7mOhm", "-10V", "-20A")),
        ("SUD50P04-08", "sud50p04-08", TO_252, "-40V", ("-50A", LIMITED), ("8.1mOhm", "-10V", "-22A")),
        ("SUD50P06-15", "sud50p06-15", TO_252, "-60V", ("-50A", LIMITED), ("15mOhm", "-10V", "-17A")),
        ("SUD50P08-25L", "sud50p08.pdf", TO_252, "-80V", ("-50A", LIMITED), ("25.2mOhm", "-10V", "-12.5A")),
        ("SUD50P10-43L", "sud50p10-43l", TO_252, "-100V", ("-36.4A", TC25), ("43mOhm", "-10V", "-9.2A")),
    ]),
    ("uPI", "www.alldatasheet.net", &[
        ("QM6006D", "QM6006D.html", TO_252, "60V", ("35A", TC25), ("18mOhm", "10V", "20A")),
    ]),
    ("uPI", "www.alldatasheet.com", &[
        ("QM6015D", "QM6015D.html", TO_252, "-60V", ("-35A", TC25), ("25mOhm", "-10V", "-18A")),
    ]),
    ("Reasunos", "www.reasunos.com", &[
        ("RS9N50D", "176154681633871hqx9.pdf", TO_252, "500V", ("9A", TC25), ("800mOhm", "10V", "4.5A")),
    ]),
    ("STMicroelectronics", "www.st.com", &[
        ("STB15N80K5", "stb15n80k5", TO_263, "800V", ("14A", TC25), ("375mOhm", "10V", "7A")),
        ("STB33N65M2", "stb33n65m2", TO_263, "650V", ("24A", TC25), ("140mOhm", "10V", "12A")),
        ("STB40N60M2", "stp40n60m2", TO_263, "600V", ("34A", TC25), ("88mOhm", "10V", "17A")),
        ("STD7NK40Z", "std7nk40z", TO_252, "400V", ("5.4A", TC25), ("1Ohm", "10V", "2.7A")),
    ]),
];

// Keywords that must be absent unless the part calls for them.
const GUARDED: &[&str] = &[
    "n-channel",
    "p-channel",
    "nmos",
    "pmos",
    "avalanche",
    "zener",
    "esd",
    "normal-level",
    "logic-level",
    "nrnd",
    "eol",
    "discontinued",
    "obsolete",
];

fn find(name: &str) -> Option<&'static Part> {
    SUPPLIERS
        .iter()
        .flat_map(|(_, _, parts)| parts.iter())
        .find(|part| part.0 == name)
}

pub(super) fn contains(name: &str) -> bool {
    find(name).is_some()
}

fn is_p(name: &str) -> bool {
    find(name).is_some_and(|part| part.3.starts_with('-'))
}

pub(super) fn avalanche(name: &str) -> bool {
    name != "BUZ11" && contains(name)
}

pub(super) fn check(component: &Component, name: &str) {
    super::check_three_pin_mosfet(component, name, "GDS", if is_p(name) { -1 } else { 1 });
}

// Parts with Zener diodes between gate and source.
pub(super) fn clamped(name: &str) -> bool {
    matches!(
        name,
        "STB15N80K5" | "STB33N65M2" | "STB40N60M2" | "STD7NK40Z"
    )
}

// The end of the description and the matching search keywords. Where only
// some orderable parts are discontinued, the family gets no status keyword.
fn lifecycle(name: &str) -> (&'static str, &'static str) {
    match name {
        "IPP060N06N" | "IRLB8721PBF" | "IRLZ34N" => {
            (", discontinued (EOL)", "discontinued obsolete EOL")
        }
        "IRFS4115" | "IRFS4310Z" => (", not recommended for new designs (NRND)", "NRND"),
        "IRFP4468PbF" => (", IRFP4468PBF discontinued, IRFP4468PBFXKMA1 active", ""),
        "IRFP4668PbF" => (", IRFP4668PBF discontinued, IRFP4668PBFXKMA1 active", ""),
        "IRFS4321" => (", IRFS4321TRRPBF discontinued, IRFS4321TRLPBF active", ""),
        "BUZ31" | "BUZ31H3046" | "BUZ31L" => ("", "obsolete"),
        _ => ("", ""),
    }
}

// Technology, gate drive level and original order code.
fn features(name: &str) -> &'static str {
    match name {
        "BUZ31" => "SIPMOS normal-level C67078-S1304-A2",
        "BUZ31L" => "SIPMOS logic-level C67078-S1322-A2",
        "BUZ31H3046" => "SIPMOS halogen-free normal-level",
        "IRLZ24" => "Logic-Level",
        "IRLB8721PBF" | "IRLIZ44N" | "IRLZ34N" | "IRLZ44N" => "HEXFET Logic-Level",
        "IPD50R380CE" | "IPD50R3K0CE" => "CoolMOS",
        "FQP27P06" => "QFET",
        "IRF3205" | "IRF4905" | "IRF540N" | "IRF9540N" | "IRFS4115" | "IRFS4310Z" | "IRFS4321" => {
            "HEXFET"
        }
        _ if name.starts_with("SUD") => "TrenchFET",
        _ => "",
    }
}

fn check_description(component: &Component, part: &Part) {
    let &(name, _, (case, _), voltage, (current, condition), (resistance, gate, load)) = part;
    let description = component.field("Description");
    let channel = if is_p(name) { "P" } else { "N" };
    assert!(
        description.starts_with(&format!("{channel}-Channel MOSFET, {voltage} VDS, ")),
        "{name} polarity and voltage: {description}"
    );
    for rating in [
        format!(", {current} ID ({condition}), "),
        format!(", {resistance} max RDS(on) at VGS={gate} and ID={load}, "),
    ] {
        assert!(
            description.contains(&rating),
            "{name} needs {rating:?}: {description}"
        );
    }
    for (fact, expected) in [
        (", gate Zener protection, ", clamped(name)),
        (", isolated tab, ", name == "IRLIZ44N"),
    ] {
        assert_eq!(description.contains(fact), expected, "{name} {fact:?}");
    }
    let (ending, _) = lifecycle(name);
    assert!(
        description.ends_with(&format!(", {case}{ending}")),
        "{name} package and lifecycle: {description}"
    );
}

fn check_keywords(component: &Component, name: &str, maker: &str, case: &str) {
    let channel = if is_p(name) {
        "P-Channel PMOS"
    } else {
        "N-Channel NMOS"
    };
    let rated = if name == "BUZ11" { "" } else { "avalanche" };
    let gate = if clamped(name) { "Zener ESD" } else { "" };
    let (_, status) = lifecycle(name);
    let required = [
        maker,
        channel,
        "MOSFET",
        case,
        rated,
        gate,
        features(name),
        status,
    ]
    .join(" ")
    .to_lowercase();
    let required: BTreeSet<&str> = required.split_whitespace().collect();
    let keywords = component.field("ki_keywords").to_lowercase();
    let actual: BTreeSet<&str> = keywords.split_whitespace().collect();

    let missing: Vec<_> = required.difference(&actual).collect();
    assert!(missing.is_empty(), "{name} lacks keywords {missing:?}");
    for word in GUARDED {
        assert_eq!(
            actual.contains(word),
            required.contains(word),
            "{name} keyword {word}"
        );
    }
}

#[test]
fn power_mosfets_keep_package_ratings_and_lifecycle() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_FET.kicad_sym");
    let items = files::load(&path, None)?;
    let mut names = BTreeSet::new();
    for &(maker, host, parts) in SUPPLIERS {
        for part in parts {
            let &(name, document, (case, footprint), ..) = part;
            assert!(names.insert(name), "{name} listed twice");
            let component = items
                .iter()
                .find_map(|item| match &item.asset {
                    Asset::Symbol(symbol) if item.name == name => Some(symbol),
                    _ => None,
                })
                .ok_or_else(|| format!("{name} is missing"))?;

            // Custom footprints are matched by their full name.
            let filter = footprint.strip_prefix("TIARA:").map_or_else(
                || format!("{}*", case.replace('-', "?")),
                |custom| custom.replace('_', "?"),
            );
            for (field, expected) in [
                ("Value", name),
                ("Footprint", footprint),
                ("ki_fp_filters", filter.as_str()),
            ] {
                assert_eq!(component.field(field), expected, "{name} {field}");
            }

            let sheet = component.field("Datasheet");
            let (authority, route) = sheet
                .strip_prefix("https://")
                .and_then(|address| address.split_once('/'))
                .ok_or_else(|| format!("{name} datasheet address: {sheet}"))?;
            assert_eq!(authority, host, "{name} datasheet authority");
            assert!(
                route.contains(document),
                "{name} datasheet must be {document}: {sheet}"
            );

            assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
            check_description(component, part);
            check_keywords(component, name, maker, case);
        }
    }
    assert_eq!(names.len(), 41);
    Ok(())
}
