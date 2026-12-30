use super::super::{Asset, Path, files};
use super::Component;
use std::collections::BTreeSet;

// Footprint and footprint filter.
type Package = (&'static str, &'static str);

// Typical and maximum gate charge with the gate voltage, supply voltage and
// drain current of that test.
type Charge = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

const TDFNW_8: Package = ("TIARA:ONSemi_TDFNW-8_507AR_8.3x8.4mm_P2mm", "ONSemi*507AR*");
const PQFN_8: Package = ("TIARA:ONSemi_PQFN-8_483AQ_8x8mm_P2mm", "ONSemi*483AQ*");
const HSOF_8: Package = (
    "Package_TO_SOT_SMD:Infineon_PG-HSOF-8-1",
    "Infineon*PG*HSOF*",
);
const TO_263_6: Package = ("Package_TO_SOT_SMD:TO-263-6", "TO?263?6*");
const SOT_227: Package = ("Package_TO_SOT_THT:SOT-227", "*SOT*227*");

const DUAL_COOL: &str = "onsemi Fairchild Dual Cool 88 PowerTrench";
const COPPER: &str = "Ta=25°C, 1in² 2oz Cu on FR4";

// Every part is N-channel, so all voltages and currents are positive.
struct Part {
    name: &'static str,
    datasheet: &'static str,
    package: Package,
    voltage: &'static str,
    // Continuous drain currents, each with its condition.
    currents: &'static [(&'static str, &'static str)],
    // Maximum RDS(on) with the gate voltage and drain current of that test.
    resistance: (&'static str, &'static str, &'static str),
    charge: Charge,
    lifetime_buy: bool,
    // Case name used by both the description and the keywords.
    case: &'static str,
    // Maker, technology and feature keywords ahead of the case.
    family: &'static str,
}

#[rustfmt::skip]
const PARTS: &[Part] = &[
    Part {
        name: "FDMT80060DC",
        datasheet: "https://www.onsemi.com/pdf/datasheet/fdmt80060dc-d.pdf",
        package: TDFNW_8, voltage: "60V", currents: &[("43A", COPPER)],
        resistance: ("1.1mOhm", "10V", "43A"),
        charge: ("170nC", "238nC", "10V", "30V", "43A"),
        lifetime_buy: false, case: "TDFNW-8 (507AR)", family: DUAL_COOL,
    },
    Part {
        name: "FDMT800100DC",
        datasheet: "https://www.onsemi.com/pdf/datasheet/fdmt800100dc-d.pdf",
        package: TDFNW_8, voltage: "100V", currents: &[("24A", COPPER)],
        resistance: ("2.95mOhm", "10V", "24A"),
        charge: ("79nC", "111nC", "10V", "50V", "24A"),
        lifetime_buy: false, case: "TDFNW-8 (507AR)", family: DUAL_COOL,
    },
    Part {
        name: "FDMT800120DC",
        datasheet: "https://www.onsemi.com/pdf/datasheet/fdmt800120dc-d.pdf",
        package: TDFNW_8, voltage: "120V", currents: &[("20A", COPPER)],
        resistance: ("4.2mOhm", "10V", "20A"),
        charge: ("76nC", "107nC", "10V", "60V", "20A"),
        lifetime_buy: false, case: "TDFNW-8 (507AR)", family: DUAL_COOL,
    },
    Part {
        name: "FDMT800150DC",
        datasheet: "https://www.onsemi.com/download/data-sheet/pdf/fdmt800150dc-d.pdf",
        package: PQFN_8, voltage: "150V", currents: &[("15A", COPPER)],
        resistance: ("6.5mOhm", "10V", "15A"),
        charge: ("77nC", "108nC", "10V", "75V", "15A"),
        lifetime_buy: true, case: "PQFN-8 (483AQ)", family: DUAL_COOL,
    },
    Part {
        name: "FDMT800152DC",
        datasheet: "https://www.onsemi.com/download/data-sheet/pdf/fdmt800152dc-d.pdf",
        package: PQFN_8, voltage: "150V", currents: &[("13A", COPPER)],
        resistance: ("9mOhm", "10V", "13A"),
        charge: ("59nC", "83nC", "10V", "75V", "13A"),
        lifetime_buy: true, case: "PQFN-8 (483AQ)", family: DUAL_COOL,
    },
    Part {
        name: "FDMT80080DC",
        datasheet: "https://www.onsemi.com/pdf/datasheet/fdmt80080dc-d.pdf",
        package: PQFN_8, voltage: "80V", currents: &[("36A", COPPER)],
        resistance: ("1.35mOhm", "10V", "36A"),
        charge: ("195nC", "273nC", "10V", "40V", "36A"),
        lifetime_buy: false, case: "PQFN-8 (483AQ)", family: DUAL_COOL,
    },
    Part {
        name: "IPT012N08N5",
        datasheet: "https://www.infineon.com/assets/row/public/documents/24/49/infineon-ipt012n08n5-datasheet-en.pdf",
        package: HSOF_8, voltage: "80V",
        currents: &[("400A", "Tc=25°C, VGS=10V"), ("56A", "Ta=25°C, VGS=10V, RthJA=40K/W")],
        resistance: ("1.2mOhm", "10V", "150A"),
        charge: ("178nC", "223nC", "10V", "40V", "100A"),
        lifetime_buy: false, case: "PG-HSOF-8 (TOLL)", family: "Infineon OptiMOS 5",
    },
    Part {
        name: "IPT015N10N5",
        datasheet: "https://www.infineon.com/assets/row/public/documents/24/49/infineon-ipt015n10n5-datasheet-en.pdf",
        package: HSOF_8, voltage: "100V",
        currents: &[("353A", "Tc=25°C, VGS=10V"), ("35A", "Ta=25°C, VGS=10V, RthJA=40K/W")],
        resistance: ("1.5mOhm", "10V", "150A"),
        charge: ("169nC", "211nC", "10V", "50V", "100A"),
        lifetime_buy: false, case: "PG-HSOF-8 (TOLL)", family: "Infineon OptiMOS 5",
    },
    Part {
        name: "IPT020N10N3",
        datasheet: "https://www.infineon.com/assets/row/public/documents/24/49/infineon-ipt020n10n3-ds-en.pdf",
        package: HSOF_8, voltage: "100V", currents: &[("300A", "Tc=25°C")],
        resistance: ("2mOhm", "10V", "150A"),
        charge: ("156nC", "207nC", "10V", "50V", "100A"),
        lifetime_buy: false, case: "PG-HSOF-8-1", family: "Infineon OptiMOS 3",
    },
    Part {
        name: "IPB180N10S4-02",
        datasheet: "https://www.infineon.com/assets/row/public/documents/10/49/infineon-ipb180n10s4-02-datasheet-en.pdf",
        package: TO_263_6, voltage: "100V",
        currents: &[("180A", "Tc=25°C, VGS=10V, bond wire limit")],
        resistance: ("2.5mOhm", "10V", "100A"),
        charge: ("156nC", "200nC", "10V", "80V", "180A"),
        lifetime_buy: false, case: "PG-TO263-7-3",
        family: "Infineon OptiMOS-T2 AEC-Q101 D2PAK",
    },
    Part {
        name: "STE40NC60",
        datasheet: "https://www.st.com/resource/en/datasheet/ste40nc60.pdf",
        package: SOT_227, voltage: "600V", currents: &[("40A", "Tc=25°C")],
        resistance: ("130mOhm", "10V", "20A"),
        charge: ("307.5nC", "430nC", "10V", "480V", "40A"),
        lifetime_buy: false, case: "SOT-227 (ISOTOP)",
        family: "STMicroelectronics PowerMESH II isolated",
    },
];

fn description(part: &Part) -> String {
    let voltage = part.voltage;
    let currents = part
        .currents
        .iter()
        .map(|(current, condition)| format!("{current} ID ({condition})"))
        .collect::<Vec<_>>()
        .join(", ");
    let (resistance, gate, load) = part.resistance;
    let (typical, maximum, drive, supply, charge_load) = part.charge;
    let status = if part.lifetime_buy {
        "lifetime buy, "
    } else {
        ""
    };
    let case = part.case;
    format!(
        "N-Channel enhancement-mode MOSFET, {voltage} VDS, {currents}, \
         {resistance} max RDS(on) at VGS={gate} and ID={load}, \
         {typical} typ and {maximum} max Qg at VGS={drive}, VDD={supply} and ID={charge_load}, \
         {status}{case}"
    )
}

fn keywords(part: &Part) -> String {
    let family = part.family;
    let case = part.case;
    let status = if part.lifetime_buy {
        " lifetime buy LTB"
    } else {
        ""
    };
    format!("{family} {case} N-Channel enhancement NMOS MOSFET avalanche{status}")
}

fn check_part(component: &Component, part: &Part) {
    let name = part.name;
    let (footprint, filter) = part.package;
    let description = description(part);
    let keywords = keywords(part);
    // Whole texts must match, so a stray lifecycle notice or condition fails
    // as well as a missing one.
    for (field, expected) in [
        ("Value", name),
        ("Footprint", footprint),
        ("ki_fp_filters", filter),
        ("Datasheet", part.datasheet),
        ("Description", description.as_str()),
        ("ki_keywords", keywords.as_str()),
    ] {
        assert_eq!(component.field(field), expected, "{name} {field}");
    }
    assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
}

#[test]
fn module_fets_keep_ratings_status_and_packages() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_FET.kicad_sym");
    let items = files::load(&path, None)?;
    let mut names = BTreeSet::new();
    for part in PARTS {
        let name = part.name;
        assert!(names.insert(name), "{name} listed twice");
        let mut symbols = items.iter().filter_map(|item| match &item.asset {
            Asset::Symbol(symbol) if item.name == name => Some(symbol),
            _ => None,
        });
        let component = symbols.next().ok_or_else(|| format!("{name} is missing"))?;
        assert!(symbols.next().is_none(), "{name} appears twice");
        check_part(component, part);
    }
    assert_eq!(names.len(), 11);
    Ok(())
}
