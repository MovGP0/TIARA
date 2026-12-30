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

const PARTS: [Part; 25] = [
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
    Part {
        name: "GS66502B",
        package: (
            "Transistor_Power:GaN_Systems_GaNPX-3_5x6.6mm_Drain2.93x0.6mm",
            "GaN?Systems?GaNPX*5x6.6mm*Drain2.93x0.6mm*",
        ),
        datasheet: "https://www.infineon.com/assets/row/public/documents/24/49/infineon-gs66502b-datasheet-en.pdf",
        description: "7.5A Id at Tc=25°C, 650V Vds, 260mOhm max Rds(on) at VGS=6V, Id=2.25A, enhancement-mode GaN transistor, GaNPX-3, GS66502BTRXUMA1 discontinued (EOL)",
        lifecycle: DISCONTINUED,
    },
    Part {
        name: "GS66504B",
        package: (
            "Transistor_Power:GaN_Systems_GaNPX-3_5x6.6mm_Drain3.76x0.6mm",
            "GaN?Systems?GaNPX*5x6.6mm*Drain3.76x0.6mm*",
        ),
        datasheet: "https://www.infineon.com/assets/row/public/documents/24/49/infineon-gs66504b-datasheet-en.pdf",
        description: "15A Id at Tc=25°C, 650V Vds, 130mOhm max Rds(on) at VGS=6V, Id=4.5A, enhancement-mode GaN transistor, GaNPX-3, GS66504BTRXUMA1 discontinued (EOL)",
        lifecycle: DISCONTINUED,
    },
    Part {
        name: "GS66508B",
        package: (
            "Transistor_Power:GaN_Systems_GaNPX-4_7x8.4mm",
            "GaN?Systems?GaNPX*7x8.4mm*",
        ),
        datasheet: "https://www.infineon.com/assets/row/public/documents/24/49/infineon-gs66508b-datasheet-en.pdf",
        description: "30A Id at Tc=25°C, 650V Vds, 63mOhm max Rds(on) at VGS=6V, Id=9A, enhancement-mode GaN transistor, GaNPX-4, GS66508BTRXUMA1 discontinued (EOL)",
        lifecycle: DISCONTINUED,
    },
    Part {
        name: "PGA26E07BA",
        package: (
            "Package_DFN_QFN:Panasonic_HSON-8_8x8mm_P2.00mm",
            "Panasonic*HSON*8x8mm*P2.00mm*",
        ),
        datasheet: "https://datasheet.octopart.com/PGA26E07BA-Panasonic-datasheet-180977455.pdf",
        description: "31A Id at Tc=25°C, 600V Vds, 56mOhm typ Rds(on) at IG=26.1mA, Id=8A, enhancement-mode GaN transistor, HSON-8",
        lifecycle: UNMARKED,
    },
    Part {
        name: "PGA26E19BA",
        package: (
            "Package_DFN_QFN:Panasonic_HSON-8_8x8mm_P2.00mm",
            "Panasonic*HSON*8x8mm*P2.00mm*",
        ),
        datasheet: "https://datasheet.octopart.com/PGA26E19BA-Panasonic-datasheet-138897790.pdf",
        description: "15A Id at Tc=25°C, 600V Vds, 190mOhm max Rds(on) at IG=10mA, Id=5A, enhancement-mode GaN transistor, HSON-8",
        lifecycle: UNMARKED,
    },
    Part {
        name: "SGT65R65AL",
        package: (
            "Package_SON:ST_PowerFLAT_HV-8_5x6mm",
            "ST?PowerFLAT?HV*5x6mm*",
        ),
        datasheet: "https://www.st.com/resource/en/datasheet/sgt65r65al.pdf",
        description: "25A Id at Tc=25°C, 650V Vds, 65mOhm max Rds(on) at VGS=6V, Id=15A, enhancement-mode GaN transistor, PowerFLAT 5x6 HV",
        lifecycle: UNMARKED,
    },
    Part {
        name: "IGLD60R070D1",
        package: ("Package_SON:Infineon_PG-LSON-8-1", "Infineon*PG*LSON*1*"),
        datasheet: "https://www.infineon.com/assets/row/public/documents/24/49/infineon-igld60r070d1-datasheet-en.pdf",
        description: "15A Id at Tc=25°C, 600V Vds, 70mOhm max Rds(on) at IG=26.1mA, Id=8A, enhancement-mode GaN transistor, PG-LSON-8-1, IGLD60R070D1AUMA3 discontinued (EOL)",
        lifecycle: DISCONTINUED,
    },
    Part {
        name: "IGLD60R190D1",
        package: ("Package_SON:Infineon_PG-LSON-8-1", "Infineon*PG*LSON*1*"),
        datasheet: "https://www.infineon.com/assets/row/public/documents/24/49/infineon-igld60r190d1-datasheet-en.pdf",
        description: "10A Id at Tc=25°C, 600V Vds, 190mOhm max Rds(on) at IG=9.6mA, Id=5A, enhancement-mode GaN transistor, PG-LSON-8-1, IGLD60R190D1AUMA3 discontinued (EOL)",
        lifecycle: DISCONTINUED,
    },
    Part {
        name: "IGO60R070D1",
        package: ("Package_SO:Infineon_PG-DSO-20-85", "Infineon*PG*DSO*85*"),
        datasheet: "https://www.infineon.com/assets/row/public/documents/24/49/infineon-igo60r070d1-datasheet-en.pdf",
        description: "31A Id at Tc=25°C, 600V Vds, 70mOhm max Rds(on) at IG=26.1mA, Id=8A, enhancement-mode GaN transistor, PG-DSO-20-85, IGO60R070D1AUMA2 discontinued (EOL)",
        lifecycle: DISCONTINUED,
    },
    Part {
        name: "IGOT60R070D1",
        package: ("TIARA:Infineon_PG-DSO-20-87_CW", "Infineon*DSO*20*87*CW*"),
        datasheet: "https://www.infineon.com/assets/row/public/documents/24/49/infineon-igot60r070d1-datasheet-en.pdf",
        description: "31A Id at Tc=25°C, 600V Vds, 70mOhm max Rds(on) at IG=26.1mA, Id=8A, enhancement-mode GaN transistor, PG-DSO-20-87, IGOT60R070D1AUMA1 and IGOT60R070D1AUMA3 discontinued (EOL)",
        lifecycle: DISCONTINUED,
    },
    Part {
        name: "IGT60R070D1",
        package: (
            "Package_TO_SOT_SMD:Infineon_PG-HSOF-8-3_ThermalVias",
            "Infineon*PG*HSOF*3*",
        ),
        datasheet: "https://www.infineon.com/assets/row/public/documents/24/49/infineon-igt60r070d1-datasheet-en.pdf",
        description: "31A Id at Tc=25°C, 600V Vds, 70mOhm max Rds(on) at IG=26.1mA, Id=8A, enhancement-mode GaN transistor, PG-HSOF-8-3, IGT60R070D1ATMA4 discontinued (EOL)",
        lifecycle: DISCONTINUED,
    },
    Part {
        name: "IGT40R070D1_E8220",
        package: (
            "Package_TO_SOT_SMD:Infineon_PG-HSOF-8-3_ThermalVias",
            "Infineon*PG*HSOF*3*",
        ),
        datasheet: "https://www.infineon.com/assets/row/public/documents/non-assigned/49/infineon-igt40r070d1-e8220-datasheet-en.pdf",
        description: "31A Id at Tc=25°C, 400V Vds, 70mOhm max Rds(on) at IG=26.1mA, Id=8A, enhancement-mode GaN transistor, PG-HSOF-8-3",
        lifecycle: UNMARKED,
    },
    Part {
        name: "IGT60R190D1S",
        package: (
            "Package_TO_SOT_SMD:Infineon_PG-HSOF-8-3_ThermalVias",
            "Infineon*PG*HSOF*3*",
        ),
        datasheet: "https://components101.com/sites/default/files/2021-03/IGT60R190D1S-Datasheet.pdf",
        description: "12.5A Id at Tc=25°C, 600V Vds, 190mOhm max Rds(on) at IG=9.6mA, Id=5A, enhancement-mode GaN transistor, PG-HSOF-8-3",
        lifecycle: UNMARKED,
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
