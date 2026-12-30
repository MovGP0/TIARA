use super::super::{Asset, Path, files};
use super::Component;
use std::collections::BTreeSet;

// Footprint and footprint filter.
type Package = (&'static str, &'static str);

// Typical gate charge with the gate voltage, drain voltage and drain current of
// that test.
type Charge = (&'static str, &'static str, &'static str, &'static str);

const UDFN_2020: Package = (
    "Package_DFN_QFN:Diodes_UDFN2020-6_Type-F",
    "*UDFN2020*Type?F*",
);
const AOS_DFN_8: Package = (
    "Package_DFN_QFN:AO_DFN-8-1EP_5.55x5.2mm_P1.27mm_EP4.12x4.6mm",
    "AO*DFN*8*1EP*5.55x5.2mm*P1.27mm*EP4.12x4.6mm*",
);
const TDSON_8: Package = (
    "Package_SON:Infineon_PG-TDSON-8_6.15x5.15mm",
    "Infineon*PG?TDSON?8*6.15x5.15mm*",
);
const SO_8FL: Package = ("TIARA:ONSemi_SO-8FL_488AA", "ONSemi_SO*8FL_488AA*");
const POWERDI_3333: Package = ("Package_SON:Diodes_PowerDI3333-8", "Diodes*PowerDI3333*");
const LFPAK56: Package = ("Package_TO_SOT_SMD:LFPAK56", "LFPAK56*");
const TI_DQK: Package = ("Package_SON:Texas_DQK", "Texas*DQK*");
const TI_DNH: Package = (
    "TIARA:TI_DNH0008A_3.3x3.3mm_P0.65mm",
    "TI?DNH0008A*3.3x3.3mm*P0.65mm*",
);

const P_CHANNEL: [&str; 4] = ["AON6411", "DMP3013SFV", "CSD25302Q2", "CSD25402Q3A"];

struct Part {
    name: &'static str,
    datasheet: &'static str,
    package: Package,
    voltage: &'static str,
    // Continuous drain current and its condition.
    current: (&'static str, &'static str),
    // Maximum RDS(on) with the gate voltage and drain current of that test.
    resistance: (&'static str, &'static str, &'static str),
    charge: Option<Charge>,
    // Lifecycle wording of the description, empty for a part without a notice.
    status: &'static str,
    // Features and case ending the description.
    tail: &'static str,
    // Maker, technology, case and feature keywords.
    keywords: &'static str,
}

#[rustfmt::skip]
const PARTS: &[Part] = &[
    Part {
        name: "12N03M",
        datasheet: "https://www.lcsc.com/datasheet/lcsc_datasheet_2504101957_HL-12N03M_C42461023.pdf",
        package: UDFN_2020, voltage: "30V", current: ("12A", "Ta=25°C, table rating"),
        resistance: ("13mOhm", "10V", "10A"), charge: None, status: "",
        tail: "DFN2x2-6L", keywords: "HL Trench DFN2x2-6L",
    },
    Part {
        name: "AON6411",
        datasheet: "https://www.aosmd.com/res/datasheets/AON6411.pdf",
        package: AOS_DFN_8, voltage: "-20V", current: ("-47A", "Ta=25°C, 1in² FR4, 2oz Cu"),
        resistance: ("2.1mOhm", "-10V", "-20A"), charge: None, status: "",
        tail: "DFN5x6-8L", keywords: "Alpha Omega AOS Trench DFN5x6-8L avalanche",
    },
    Part {
        name: "BSC13DN30NSFD",
        datasheet: "https://www.infineon.com/assets/row/public/documents/24/49/infineon-bsc13dn30nsfd-datasheet-en.pdf",
        package: TDSON_8, voltage: "300V", current: ("16A", "Tc=25°C"),
        resistance: ("130mOhm", "10V", "16A"), charge: Some(("23nC", "10V", "150V", "16A")),
        // The notice belongs to this order code.
        status: "BSC13DN30NSFDATMA1 discontinued (EOL)",
        tail: "PG-TDSON-8-U08", keywords: "Infineon OptiMOS 3 PG-TDSON-8-U08 avalanche",
    },
    Part {
        name: "NTMFS016N06CT1G",
        datasheet: "https://www.onsemi.com/pdf/datasheet/ntmfs016n06c-d.pdf",
        package: SO_8FL, voltage: "60V", current: ("10A", "Ta=25°C, 650mm² 2oz Cu"),
        resistance: ("15.6mOhm", "10V", "5A"), charge: None, status: "",
        tail: "SO-8FL (488AA)", keywords: "onsemi SO-8FL (488AA) avalanche",
    },
    Part {
        name: "DMN3008SFG",
        datasheet: "https://www.diodes.com/assets/Datasheets/DMN3008SFG.pdf",
        package: POWERDI_3333, voltage: "30V", current: ("17.6A", "Ta=25°C, VGS=10V, 1in² 2oz Cu"),
        resistance: ("4.4mOhm", "10V", "13.5A"), charge: Some(("86nC", "10V", "24V", "27A")), status: "",
        tail: "PowerDI3333-8", keywords: "Diodes AEC-Q101 PowerDI3333-8 avalanche",
    },
    Part {
        name: "DMP3013SFV",
        datasheet: "https://www.diodes.com/assets/Datasheets/DMP3013SFV.pdf",
        package: POWERDI_3333, voltage: "-30V", current: ("-12A", "Ta=25°C, VGS=-10V, 1in² 2oz Cu"),
        resistance: ("9.5mOhm", "-10V", "-11.5A"), charge: Some(("33.7nC", "-10V", "-15V", "-11.5A")), status: "",
        tail: "gate ESD protection, PowerDI3333-8 (Type UX)",
        keywords: "Diodes PowerDI3333-8 (Type UX) avalanche ESD",
    },
    Part {
        name: "DMT6008LFG",
        datasheet: "https://www.diodes.com/assets/Datasheets/DMT6008LFG.pdf",
        package: POWERDI_3333, voltage: "60V", current: ("13A", "Ta=25°C, VGS=10V, 1in² 2oz Cu"),
        resistance: ("7.5mOhm", "10V", "20A"), charge: Some(("50.4nC", "10V", "30V", "20A")), status: "",
        tail: "gate ESD protection, PowerDI3333-8",
        keywords: "Diodes AEC-Q101 PowerDI3333-8 avalanche ESD",
    },
    Part {
        name: "PSMN5R2-60YL",
        datasheet: "https://assets.nexperia.com/documents/data-sheet/PSMN5R2-60YL.pdf",
        package: LFPAK56, voltage: "60V", current: ("100A", "Tmb=25°C, VGS=5V, package limit"),
        resistance: ("6mOhm", "5V", "25A"), charge: None, status: "",
        tail: "LFPAK56 (SOT669)", keywords: "Nexperia TrenchMOS Logic-Level LFPAK56 (SOT669) avalanche",
    },
    Part {
        name: "CSD16301Q2",
        datasheet: "https://www.ti.com/lit/ds/symlink/csd16301q2.pdf",
        package: TI_DQK, voltage: "25V", current: ("5A", "Ta=25°C, package limit"),
        resistance: ("24mOhm", "8V", "4A"), charge: None, status: "",
        tail: "WSON-6 (DQK)", keywords: "Texas Instruments TI NexFET WSON-6 (DQK) avalanche",
    },
    Part {
        name: "CSD17313Q2",
        datasheet: "https://www.ti.com/lit/ds/symlink/csd17313q2.pdf",
        package: TI_DQK, voltage: "30V", current: ("5A", "Ta=25°C, package limit"),
        resistance: ("30mOhm", "8V", "4A"), charge: None, status: "",
        tail: "WSON-6 (DQK)", keywords: "Texas Instruments TI NexFET WSON-6 (DQK) avalanche",
    },
    Part {
        name: "CSD19538Q2",
        datasheet: "https://www.ti.com/lit/ds/symlink/csd19538q2.pdf",
        package: TI_DQK, voltage: "100V", current: ("4.6A", "Ta=25°C, 1in² 2oz Cu"),
        resistance: ("59mOhm", "10V", "5A"), charge: None, status: "",
        tail: "WSON-6 (DQK)", keywords: "Texas Instruments TI NexFET WSON-6 (DQK) avalanche",
    },
    Part {
        name: "CSD25302Q2",
        datasheet: "https://www.ti.com/lit/ds/slps234b/slps234b.pdf",
        package: TI_DQK, voltage: "-20V", current: ("-5A", "Ta=25°C, package limit"),
        resistance: ("49mOhm", "-4.5V", "-3A"), charge: None, status: "obsolete",
        tail: "WSON-6 (DQK)", keywords: "Texas Instruments TI NexFET WSON-6 (DQK) avalanche",
    },
    Part {
        name: "CSD25402Q3A",
        datasheet: "https://www.ti.com/lit/ds/symlink/csd25402q3a.pdf",
        package: TI_DNH, voltage: "-20V", current: ("-15A", "Ta=25°C, 1in² 2oz Cu"),
        resistance: ("8.9mOhm", "-4.5V", "-10A"), charge: Some(("7.5nC", "-4.5V", "-10V", "-10A")), status: "",
        tail: "-35A package limit, VSONP-8 (DNH)",
        keywords: "Texas Instruments TI NexFET VSONP-8 (DNH)",
    },
];

fn channel(name: &str) -> &'static str {
    if P_CHANNEL.contains(&name) { "P" } else { "N" }
}

// The whole text must match, so a stray status or condition fails as well as a
// missing one.
fn check_description(component: &Component, part: &Part) {
    let name = part.name;
    let channel = channel(name);
    let voltage = part.voltage;
    let (current, condition) = part.current;
    let (resistance, gate, load) = part.resistance;
    let mut signed = vec![voltage, current, gate, load];
    let mut clauses = vec![format!(
        "{channel}-Channel enhancement-mode MOSFET, {voltage} VDS, {current} ID ({condition}), \
         {resistance} max RDS(on) at VGS={gate} and ID={load}"
    )];
    if let Some((charge, drive, drain, load)) = part.charge {
        signed.extend([drive, drain, load]);
        clauses.push(format!(
            "{charge} typ Qg at VGS={drive}, VDS={drain} and ID={load}"
        ));
    }
    for value in signed {
        assert_eq!(
            value.starts_with('-'),
            channel == "P",
            "{name} sign of {value}"
        );
    }
    if !part.status.is_empty() {
        clauses.push(part.status.to_owned());
    }
    clauses.push(part.tail.to_owned());
    assert_eq!(
        component.field("Description"),
        clauses.join(", "),
        "{name} description"
    );
}

fn check_keywords(component: &Component, part: &Part) {
    let name = part.name;
    let channel = channel(name);
    let status = match part.status {
        "" => "",
        "obsolete" => "obsolete",
        _ => "discontinued obsolete EOL",
    };
    let required = format!(
        "{} {channel}-Channel enhancement {channel}MOS MOSFET {status}",
        part.keywords
    );
    let required: BTreeSet<&str> = required.split_whitespace().collect();
    let actual: BTreeSet<&str> = component.field("ki_keywords").split_whitespace().collect();
    assert_eq!(actual, required, "{name} keywords");
}

#[test]
fn leadless_fets_keep_ratings_status_and_packages() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_FET.kicad_sym");
    let items = files::load(&path, None)?;
    let mut names = BTreeSet::new();
    for part in PARTS {
        let name = part.name;
        let (footprint, filter) = part.package;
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
            ("Datasheet", part.datasheet),
        ] {
            assert_eq!(component.field(field), expected, "{name} {field}");
        }
        assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
        check_description(component, part);
        check_keywords(component, part);
    }
    assert_eq!(names.len(), 13);
    Ok(())
}
