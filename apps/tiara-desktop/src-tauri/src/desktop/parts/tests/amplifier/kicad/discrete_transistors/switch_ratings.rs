use super::super::{Asset, Path, files};
use super::Component;

// Footprint and footprint filter.
type Package = (&'static str, &'static str);

struct Part {
    name: &'static str,
    package: Package,
    datasheet: &'static str,
    description: &'static str,
    // Lowercase lifecycle keywords, empty when the part has none.
    lifecycle: &'static str,
}

const SOT_363: Package = ("Package_TO_SOT_SMD:SOT-363_SC-70-6", "SOT?363*");
const SOT_666: Package = ("Package_TO_SOT_SMD:SOT-666", "SOT?666*");
const SOT_26: Package = ("Package_TO_SOT_SMD:SOT-23-6", "SOT?23*");
const SOT_353: Package = ("Package_TO_SOT_SMD:SOT-353_SC-70-5", "SOT?353*");
const FULL_PAK_117P: Package = (
    "TIARA:Infineon_TO-220F-5_117P_StaggerEven_Vertical",
    "Infineon*220F*117P*",
);
const TSOT_419BL: Package = (
    "TIARA:ONSemi_TSOT-23-6_419BL_2.95x1.5mm_P0.95mm",
    "ONSemi*419BL*",
);
const POWER33: Package = (
    "Package_SON:Fairchild_DualPower33-6_3x3mm",
    "Fairchild*DualPower33*3x3mm*",
);

const UNMARKED: &str = "";
const LAST_SHIPMENTS: &str = "last shipments";
const NRND: &str = "nrnd";
const DISCONTINUED: &str = "discontinued obsolete eol";

// Each term must appear in the keywords only when the part's lifecycle has it.
const LIFECYCLE_TERMS: [&str; 6] = [
    "nrnd",
    "last shipments",
    "discontinued",
    "obsolete",
    "eol",
    "end of life",
];

const PARTS: [Part; 12] = [
    Part {
        name: "BSD235C",
        package: SOT_363,
        datasheet: "https://www.infineon.com/assets/row/public/documents/24/49/infineon-bsd235c-ds-en.pdf",
        description: "Complementary enhancement MOSFETs, N: 20V VDS, 0.95A ID, 350mOhm max RDS(on) at VGS=4.5V and ID=0.95A, P: -20V VDS, -0.53A ID, 1200mOhm max RDS(on) at VGS=-4.5V and ID=-0.53A, Ta=25°C one device active, SOT-363",
        lifecycle: UNMARKED,
    },
    Part {
        name: "PMDT290UCE",
        package: SOT_666,
        datasheet: "https://assets.nexperia.com/documents/data-sheet/PMDT290UCE.pdf",
        description: "Complementary enhancement MOSFETs, N: 20V VDS, 0.8A ID, 380mOhm max RDS(on) at VGS=4.5V and ID=0.5A, P: -20V VDS, -0.55A ID, 850mOhm max RDS(on) at VGS=-4.5V and ID=-0.4A, Ta=25°C 1cm² drain pad, protected gates, SOT-666",
        lifecycle: UNMARKED,
    },
    Part {
        name: "FDG1024NZ",
        package: SOT_363,
        datasheet: "https://www.onsemi.com/pdf/datasheet/fdg1024nz-d.pdf",
        description: "Dual N-channel enhancement MOSFET, independent, 20V VDS, 1.2A ID (Ta=25°C, 1in² copper), 175mOhm max RDS(on) at VGS=4.5V and ID=1.2A, protected gates, Last Shipments, SC-88 (SOT-363)",
        lifecycle: LAST_SHIPMENTS,
    },
    Part {
        name: "BSD840N",
        package: SOT_363,
        datasheet: "https://www.infineon.com/assets/row/public/documents/24/49/bsd840n-rev2-4.pdf",
        description: "Dual N-channel enhancement MOSFET, independent, 20V VDS, 0.88A ID (Ta=25°C, one active), 400mOhm max RDS(on) at VGS=2.5V and ID=0.88A, 560mOhm max at VGS=1.8V and ID=0.19A, SOT-363",
        lifecycle: UNMARKED,
    },
    Part {
        name: "FDG6335N",
        package: SOT_363,
        datasheet: "https://www.onsemi.com/download/data-sheet/pdf/fdg6335n-d.pdf",
        description: "Dual N-channel enhancement MOSFET, independent, 20V VDS, 0.7A ID (Ta=25°C, minimum pad), 300mOhm max RDS(on) at VGS=4.5V and ID=0.7A, Last Shipments, SC-88 (SOT-363)",
        lifecycle: LAST_SHIPMENTS,
    },
    Part {
        name: "DMG9926UDM",
        package: SOT_26,
        datasheet: "https://www.diodes.com/assets/Datasheets/ds31770.pdf",
        description: "Dual N-channel enhancement MOSFET, common drain, 20V VDS, 4.2A ID (Ta=25°C, t<=10s), 28mOhm max RDS(on) at VGS=4.5V and ID=8.2A, SOT-26",
        lifecycle: UNMARKED,
    },
    Part {
        name: "DMN32D2LDF",
        package: SOT_353,
        datasheet: "https://www.diodes.com/assets/Datasheets/ds31238.pdf",
        description: "Dual N-channel enhancement MOSFET, common source, 30V VDS, 0.4A ID (Ta=25°C), 1200mOhm max RDS(on) at VGS=4V and ID=0.1A, protected gates, SOT-353",
        lifecycle: UNMARKED,
    },
    Part {
        name: "IRFI4019H",
        package: FULL_PAK_117P,
        datasheet: "https://www.infineon.com/assets/row/public/documents/24/49/infineon-irfi4019h-117p-datasheet-en.pdf",
        description: "Dual N-channel enhancement MOSFET, half-bridge, 150V VDS, 8.7A ID (Tc=25°C, VGS=10V), 95mOhm max RDS(on) at VGS=10V and ID=5.2A, IRFI4019H-117PXKMA1 discontinued (EOL), TO-220 Full-Pak 117P",
        lifecycle: DISCONTINUED,
    },
    Part {
        name: "IRFI4020H",
        package: FULL_PAK_117P,
        datasheet: "https://www.infineon.com/assets/row/public/documents/24/49/infineon-irfi4020h-117p-datasheet-en.pdf",
        description: "Dual N-channel enhancement MOSFET, half-bridge, 200V VDS, 9.1A ID (Tc=25°C, VGS=10V), 100mOhm max RDS(on) at VGS=10V and ID=5.5A, IRFI4020H-117PXKMA1 discontinued (EOL), TO-220 Full-Pak 117P",
        lifecycle: DISCONTINUED,
    },
    Part {
        name: "IRFI4212H",
        package: FULL_PAK_117P,
        datasheet: "https://www.infineon.com/assets/row/public/documents/24/49/infineon-irfi4212h-117p-datasheet-en.pdf",
        description: "Dual N-channel enhancement MOSFET, half-bridge, 100V VDS, 11A ID (Tc=25°C, VGS=10V), 72.5mOhm max RDS(on) at VGS=10V and ID=6.6A, IRFI4212H-117PXKMA1 not recommended for new designs (NRND), TO-220 Full-Pak 117P",
        lifecycle: NRND,
    },
    Part {
        name: "FDC6330L",
        package: TSOT_419BL,
        datasheet: "https://www.onsemi.com/pdf/datasheet/fdc6330l-d.pdf",
        description: "N-channel driver and P-channel load switch, VIN 3 to 20V, 2.3A load (Ta=25°C), 80mOhm max RDS(on) at VGS=-12V and ID=-2.3A, protected control gate, TSOT-23-6 (419BL)",
        lifecycle: UNMARKED,
    },
    Part {
        name: "FDMC8032L",
        package: POWER33,
        datasheet: "https://www.onsemi.com/pdf/datasheet/fdmc8032l-d.pdf",
        description: "Dual N-channel enhancement MOSFET, independent, 40V VDS, 7A ID (Ta=25°C, 1in² copper), 20mOhm max RDS(on) at VGS=10V and ID=7A, Last Shipments, Power33 (511DG)",
        lifecycle: LAST_SHIPMENTS,
    },
];

fn check_part(component: &Component, part: &Part) {
    let name = part.name;
    let (footprint, filter) = part.package;
    for (field, expected) in [
        ("Reference", "Q"),
        ("Value", name),
        ("Footprint", footprint),
        ("ki_fp_filters", filter),
        ("Datasheet", part.datasheet),
        ("Description", part.description),
    ] {
        assert_eq!(component.field(field), expected, "{name} {field}");
    }
    let keywords = component.field("ki_keywords").to_lowercase();
    for term in LIFECYCLE_TERMS {
        let expected = part.lifecycle.contains(term);
        assert_eq!(keywords.contains(term), expected, "{name} {term}");
    }
    assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
}

#[test]
fn switch_fets_keep_ratings_status_and_packages() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_FET.kicad_sym");
    let items = files::load(&path, None)?;
    for part in &PARTS {
        let name = part.name;
        let mut symbols = items.iter().filter_map(|item| match &item.asset {
            Asset::Symbol(symbol) if item.name == name => Some(symbol),
            _ => None,
        });
        let component = symbols.next().ok_or_else(|| format!("{name} is missing"))?;
        assert!(symbols.next().is_none(), "{name} appears twice");
        check_part(component, part);
    }
    Ok(())
}
