use super::super::{Asset, Path, files};
use super::Component;
use std::collections::BTreeSet;

// Package name in the metadata, footprint and footprint filter.
type Package = (&'static str, &'static str, &'static str);

const DFN_1006: Package = (
    "DFN1006-3L",
    "Package_DFN_QFN:Diodes_DFN1006-3",
    "*DFN1006*",
);
const TO_220_AB: Package = (
    "TO-220AB",
    "TIARA:Vishay_TO-220AB_92506_Vertical",
    "Vishay_TO-220AB_92506_Vertical",
);
const SC_70: Package = (
    "SC-70",
    "TIARA:Vishay_SC-70-3_AN826",
    "Vishay_SC-70-3_AN826",
);
const TO_92: Package = ("TO-92", "Package_TO_SOT_THT:TO-92_Inline", "TO?92*");
const TO_92_WIDE: Package = ("TO-92", "Package_TO_SOT_THT:TO-92_Inline_Wide", "TO?92*");
const SOT_23: Package = ("SOT-23", "Package_TO_SOT_SMD:SOT-23", "SOT?23*");
const ZETEX: Package = (
    "SOT-23",
    "TIARA:Zetex_SOT-23_MinimumPads",
    "Zetex_SOT-23_MinimumPads",
);
const SOT_223: Package = (
    "SOT-223",
    "Package_TO_SOT_SMD:SOT-223-3_TabPin2",
    "SOT?223*",
);
const SOT_323: Package = ("SOT-323", "Package_TO_SOT_SMD:SOT-323_SC-70", "SOT?323*");
const SOT_523: Package = ("SOT-523", "Package_TO_SOT_SMD:SOT-523", "SOT?523*");
const YJM_3: Package = (
    "YJM-3",
    "Package_DFN_QFN:Texas_PicoStar_DFN-3_0.69x0.60mm",
    "*PicoStar*DFN?3*",
);

// Conditions of the continuous drain current.
const TA25: &str = "Ta=25°C";
const ZETEX_LOW: &str = "Ta=25°C, VGS=4.5V, 25x25mm FR-4, high coverage 1oz Cu, still air";
const ZETEX_HIGH: &str = "Ta=25°C, VGS=10V, 25x25mm FR-4, high coverage 1oz Cu, still air";
const HIGH_COPPER: &str = "Ta=25°C, VGS=10V, 1in² board, high coverage 2oz Cu";
const DISSIPATION: &str = "package dissipation limits apply";

// Name, datasheet, package, VDS, ID with its condition, then maximum RDS(on)
// with the gate voltage and drain current of that test.
type Part = (
    &'static str,
    &'static str,
    Package,
    &'static str,
    (&'static str, &'static str),
    (&'static str, &'static str, &'static str),
);

#[rustfmt::skip]
const MAKERS: &[(&str, &[Part])] = &[
    ("Vishay Siliconix", &[
        ("IRF840A", "https://www.vishay.com/docs/91065/91065.pdf",
            TO_220_AB, "500V", ("8A", "Tc=25°C, VGS=10V"), ("850mOhm", "10V", "4.8A")),
        ("Si1308EDL", "https://www.vishay.com/docs/63399/si1308edl.pdf",
            SC_70, "30V", ("1.4A", "Tc=25°C"), ("132mOhm", "10V", "1.4A")),
        ("2N7000", "https://www.vishay.com/docs/70226/70226.pdf",
            TO_92, "60V", ("0.2A", TA25), ("5Ohm", "10V", "0.5A")),
        ("BS250", "https://datasheet.octopart.com/BS250-Vishay-datasheet-88570.pdf",
            TO_92, "-45V", ("-0.18A", TA25), ("14Ohm", "-10V", "-0.2A")),
    ]),
    ("onsemi", &[
        ("2N7002", "https://www.onsemi.com/pub/Collateral/NDS7002A-D.PDF",
            SOT_23, "60V", ("0.115A", "Tc=25°C"), ("7.5Ohm", "10V", "0.5A")),
        ("BSS138", "https://www.onsemi.com/pub/Collateral/BSS138-D.PDF",
            SOT_23, "50V", ("0.22A", "Ta=25°C, minimum pads"), ("3.5Ohm", "10V", "0.22A")),
        ("BS107", "https://www.onsemi.com/pdf/datasheet/bs107-d.pdf",
            TO_92, "200V", ("0.25A", DISSIPATION), ("14Ohm", "10V", "0.2A")),
        ("BS108", "https://www.onsemi.com/download/data-sheet/pdf/bs108-d.pdf",
            TO_92_WIDE, "200V", ("0.25A", DISSIPATION), ("8Ohm", "2.8V", "0.1A")),
        ("BS170", "https://www.onsemi.com/download/data-sheet/pdf/bs170-d.pdf",
            TO_92, "60V", ("0.5A", DISSIPATION), ("5Ohm", "10V", "0.2A")),
        ("NDT3055L", "https://www.onsemi.com/pdf/datasheet/ndt3055l-d.pdf",
            SOT_223, "60V", ("4A", "Ta=25°C, 1in² 2oz Cu"), ("100mOhm", "10V", "4A")),
    ]),
    ("Infineon", &[
        ("BSP89", "https://www.infineon.com/assets/row/public/documents/24/49/infineon-bsp89-ds-en.pdf",
            SOT_223, "240V", ("0.35A", TA25), ("6Ohm", "10V", "0.35A")),
        ("BSP129", "https://www.infineon.com/assets/row/public/documents/24/49/infineon-bsp129-ds-en.pdf",
            SOT_223, "240V", ("0.35A", TA25), ("6Ohm", "10V", "0.35A")),
        ("BSS214NW", "https://www.infineon.com/assets/row/public/documents/24/49/infineon-bss214nw-ds-en.pdf",
            SOT_323, "20V", ("1.5A", TA25), ("140mOhm", "4.5V", "1.5A")),
    ]),
    ("NXP", &[
        ("BUK7880-55A", "https://assets.nexperia.com/documents/data-sheet/BUK7880-55A.pdf",
            SOT_223, "55V", ("7A", "Tsp=25°C, VGS=10V"), ("80mOhm", "10V", "10A")),
    ]),
    ("Philips", &[
        ("BUK9832-55A", "https://assets.nexperia.com/documents/data-sheet/BUK9832-55A.pdf",
            SOT_223, "55V", ("12A", "Tsp=25°C, VGS=5V"), ("32mOhm", "5V", "8A")),
    ]),
    ("Diodes Zetex", &[
        ("VN10LF", "https://www.diodes.com/assets/Datasheets/VN10LF.pdf",
            SOT_23, "60V", ("0.15A", TA25), ("5Ohm", "10V", "0.5A")),
        ("ZVN3306F", "https://www.diodes.com/assets/Datasheets/ZVN3306F.pdf",
            SOT_23, "60V", ("0.15A", TA25), ("5Ohm", "10V", "0.5A")),
        ("ZVN3310F", "https://www.diodes.com/assets/Datasheets/ZVN3310F.pdf",
            SOT_23, "100V", ("0.1A", TA25), ("10Ohm", "10V", "0.5A")),
        ("ZVN3320F", "https://www.diodes.com/assets/Datasheets/ZVN3320F.pdf",
            SOT_23, "200V", ("0.06A", TA25), ("25Ohm", "10V", "0.1A")),
        ("ZVN4106F", "https://www.diodes.com/assets/Datasheets/ZVN4106F.pdf",
            SOT_23, "60V", ("0.2A", TA25), ("2.5Ohm", "10V", "0.5A")),
        ("ZXM61N02F", "https://www.diodes.com/assets/Datasheets/ZXM61N02F.pdf",
            ZETEX, "20V", ("1.7A", "Ta=25°C, VGS=4.5V, t≤5s, FR-4"), ("180mOhm", "4.5V", "0.93A")),
        ("ZXM61N03F", "https://www.diodes.com/assets/Datasheets/ZXM61N03F.pdf",
            ZETEX, "30V", ("1.4A", "Ta=25°C, VGS=10V, t≤5s, FR-4"), ("220mOhm", "10V", "0.91A")),
        ("ZXMN10A07F", "https://www.diodes.com/assets/Datasheets/ZXMN10A07F.pdf",
            SOT_23, "100V", ("0.7A", ZETEX_HIGH), ("700mOhm", "10V", "1.5A")),
        ("ZXMN2A01F", "https://www.diodes.com/assets/Datasheets/ZXMN2A01F.pdf",
            SOT_23, "20V", ("1.9A", ZETEX_HIGH), ("120mOhm", "4.5V", "4A")),
        ("ZXMN2A14F", "https://www.diodes.com/assets/Datasheets/ZXMN2A14F.pdf",
            ZETEX, "20V", ("3.4A", ZETEX_LOW), ("60mOhm", "4.5V", "3.4A")),
        ("ZXMN2B01F", "https://www.diodes.com/assets/Datasheets/ZXMN2B01F.pdf",
            SOT_23, "20V", ("2.1A", ZETEX_LOW), ("100mOhm", "4.5V", "2.4A")),
        ("ZXMN2B14FH", "https://www.diodes.com/assets/Datasheets/ZXMN2B14FH.pdf",
            SOT_23, "20V", ("3.5A", ZETEX_LOW), ("55mOhm", "4.5V", "3.5A")),
        ("ZXMN2F30FH", "https://www.diodes.com/assets/Datasheets/ZXMN2F30FH.pdf",
            SOT_23, "20V", ("4.1A", ZETEX_LOW), ("45mOhm", "4.5V", "2.5A")),
        ("ZXMN2F34FH", "https://www.diodes.com/assets/Datasheets/ZXMN2F34FH.pdf",
            SOT_23, "20V", ("3.4A", ZETEX_LOW), ("60mOhm", "4.5V", "2.5A")),
        ("ZXMN3A01F", "https://www.diodes.com/assets/Datasheets/ZXMN3A01F.pdf",
            SOT_23, "30V", ("1.8A", ZETEX_HIGH), ("120mOhm", "10V", "2.5A")),
        ("ZXMN3A14F", "https://www.diodes.com/assets/Datasheets/ZXMN3A14F.pdf",
            SOT_23, "30V", ("3.2A", ZETEX_HIGH), ("65mOhm", "10V", "3.2A")),
        ("ZXMN3B01F", "https://www.diodes.com/assets/Datasheets/ZXMN3B01F.pdf",
            ZETEX, "30V", ("1.7A", ZETEX_LOW), ("150mOhm", "4.5V", "1.7A")),
        ("ZXMN3B14F", "https://www.diodes.com/assets/Datasheets/ZXMN3B14F.pdf",
            ZETEX, "30V", ("2.9A", ZETEX_LOW), ("80mOhm", "4.5V", "3.1A")),
        ("ZXMN3F30FH", "https://www.diodes.com/assets/Datasheets/ZXMN3F30FH.pdf",
            SOT_23, "30V", ("3.8A", "Ta=25°C, 25x25mm FR-4, high coverage 1oz Cu, still air, conflicting VGS conditions in datasheet"), ("47mOhm", "10V", "3.2A")),
        ("ZXMN6A07F", "https://www.diodes.com/assets/Datasheets/ZXMN6A07F.pdf",
            SOT_23, "60V", ("1.2A", ZETEX_HIGH), ("250mOhm", "10V", "1.8A")),
    ]),
    ("Diodes", &[
        ("DMN6075S", "https://www.diodes.com/assets/Datasheets/DMN6075S.pdf",
            SOT_23, "60V", ("2.5A", "Ta=25°C, VGS=10V, 1in² bottom plate, 2oz Cu"), ("85mOhm", "10V", "3.2A")),
        ("DMN6140L", "https://www.diodes.com/assets/Datasheets/DMN6140L.pdf",
            SOT_23, "60V", ("2.3A", "Ta=25°C, VGS=10V, 1in² bottom plate, 2oz Cu"), ("140mOhm", "10V", "1.8A")),
        ("DMN67D7L", "https://www.diodes.com/assets/Datasheets/DMN67D7L.pdf",
            SOT_23, "60V", ("0.21A", HIGH_COPPER), ("5Ohm", "10V", "0.5A")),
        ("DMN67D8L", "https://www.diodes.com/assets/Datasheets/DMN67D8L.pdf",
            SOT_23, "60V", ("0.23A", HIGH_COPPER), ("5Ohm", "10V", "0.5A")),
        ("DMP3099L", "https://www.diodes.com/assets/Datasheets/DMP3099L.pdf",
            SOT_23, "-30V", ("-3.8A", "Ta=25°C, VGS=-10V, t≤5s, 0.5in² pads, 2oz Cu"), ("65mOhm", "-10V", "-3.8A")),
        ("MMBF170", "https://www.diodes.com/assets/Datasheets/ds30104.pdf",
            SOT_23, "60V", ("0.2A", "Ta=25°C, 1x0.75in FR-4, recommended pads"), ("5Ohm", "10V", "0.2A")),
        ("DMG2302U", "https://www.diodes.com/assets/Datasheets/DMG2302U.pdf",
            SOT_23, "20V", ("4.2A", "Ta=25°C, minimum pads"), ("90mOhm", "4.5V", "3.6A")),
        ("DMG3402L", "https://www.diodes.com/assets/Datasheets/DMG3402L.pdf",
            SOT_23, "30V", ("4A", "Ta=25°C, t≤5s, 1in FR-4 board, minimum pads, 2oz Cu"), ("52mOhm", "10V", "4A")),
        ("DMG3404L", "https://www.diodes.com/assets/Datasheets/DMG3404L.pdf",
            SOT_23, "30V", ("5.8A", "Ta=25°C, VGS=10V, 1in² bottom plate, 2oz Cu"), ("25mOhm", "10V", "5.8A")),
        ("DMG3406L", "https://www.diodes.com/assets/Datasheets/DMG3406L.pdf",
            SOT_23, "30V", ("3.6A", "Ta=25°C, VGS=10V, 1in² bottom plate, 2oz Cu"), ("50mOhm", "10V", "3.6A")),
        ("DMG3414U", "https://www.diodes.com/assets/Datasheets/ds31739.pdf",
            SOT_23, "20V", ("4.2A", "Ta=25°C, t≤10s, 2oz Cu"), ("25mOhm", "4.5V", "8.2A")),
        ("DMG3418L", "https://www.diodes.com/assets/Datasheets/DMG3418L.pdf",
            SOT_23, "30V", ("4A", "Ta=25°C, t≤10s, 2oz Cu"), ("60mOhm", "10V", "4A")),
        ("DMN10H220L", "https://www.diodes.com/assets/Datasheets/DMN10H220L.pdf",
            SOT_23, "100V", ("1.6A", "Ta=25°C, VGS=10V, 1in² bottom plate, 2oz Cu"), ("220mOhm", "10V", "1.6A")),
        ("DMN10H700S", "https://www.diodes.com/assets/Datasheets/DMN10H700S.pdf",
            SOT_23, "100V", ("0.7A", "Ta=25°C, VGS=10V, 1in² pad, 2oz Cu"), ("700mOhm", "10V", "1.5A")),
        ("DMN13H750S", "https://www.diodes.com/assets/Datasheets/DMN13H750S.pdf",
            SOT_23, "130V", ("1A", "Ta=25°C, VGS=10V, 1in² pad, 2oz Cu"), ("750mOhm", "10V", "2A")),
        ("DMN2040U", "https://www.diodes.com/assets/Datasheets/DMN2040U.pdf",
            SOT_23, "20V", ("6A", "Ta=25°C, VGS=4.5V, 1in² pad, 2oz Cu"), ("25mOhm", "4.5V", "8.2A")),
        ("DMN2041L", "https://www.diodes.com/assets/Datasheets/products_inactive_data/DMN2041L.pdf",
            SOT_23, "20V", ("6.4A", "Ta=25°C, minimum pads"), ("28mOhm", "4.5V", "6A")),
        ("DMN2050L", "https://www.diodes.com/assets/Datasheets/ds31502.pdf",
            SOT_23, "20V", ("5.9A", "Ta=25°C, 2oz Cu"), ("29mOhm", "4.5V", "5A")),
        ("DMN2056U", "https://www.diodes.com/assets/Datasheets/DMN2056U.pdf",
            SOT_23, "20V", ("4A", "Ta=25°C, VGS=4.5V, 1in² bottom plate, 2oz Cu"), ("38mOhm", "4.5V", "3.6A")),
        ("DMN2058U", "https://www.diodes.com/assets/Datasheets/DMN2058U.pdf",
            SOT_23, "20V", ("4.6A", "Ta=25°C, VGS=10V, 1in² bottom plate, 2oz Cu"), ("35mOhm", "10V", "6A")),
        ("DMN2075U", "https://www.diodes.com/assets/Datasheets/DMN2075U.pdf",
            SOT_23, "20V", ("4.2A", "Ta=25°C, minimum pads"), ("38mOhm", "4.5V", "3.6A")),
        ("DMN2230U", "https://www.diodes.com/assets/Datasheets/ds31180.pdf",
            SOT_23, "20V", ("2A", "Ta=25°C, minimum pads"), ("110mOhm", "4.5V", "2.5A")),
        ("DMN24H11DS", "https://www.diodes.com/assets/Datasheets/DMN24H11DS.pdf",
            SOT_23, "240V", ("0.27A", "Ta=25°C, VGS=10V, 1in² pad, 2oz Cu"), ("11Ohm", "10V", "0.3A")),
        ("DMN24H3D5L", "https://www.diodes.com/assets/Datasheets/DMN24H3D5L.pdf",
            SOT_23, "240V", ("0.48A", "Ta=25°C, VGS=10V, 1in² pad, 2oz Cu"), ("3.5Ohm", "10V", "0.3A")),
        ("DMN3042L", "https://www.diodes.com/assets/Datasheets/DMN3042L.pdf",
            SOT_23, "30V", ("5.8A", "Ta=25°C, VGS=10V, 1in² bottom plate, 2oz Cu"), ("26.5mOhm", "10V", "5.8A")),
        ("DMN3051L", "https://www.diodes.com/assets/Datasheets/ds31347.pdf",
            SOT_23, "30V", ("4.5A", HIGH_COPPER), ("38mOhm", "10V", "5.8A")),
        ("DMN30H4D0L", "https://www.diodes.com/assets/Datasheets/DMN30H4D0L.pdf",
            SOT_23, "300V", ("0.25A", "Ta=25°C, VGS=10V, 1in² pad, 2oz Cu"), ("4Ohm", "10V", "0.3A")),
        ("DMN3110S", "https://www.diodes.com/assets/Datasheets/DMN3110S.pdf",
            SOT_23, "30V", ("3.3A", "Ta=25°C, VGS=10V, 1in² pad, 2oz Cu"), ("73mOhm", "10V", "3.1A")),
        ("DMN3150L", "https://www.diodes.com/assets/Datasheets/ds31126.pdf",
            SOT_23, "30V", ("3.8A", "Ta=25°C, t≤5s, FR-4"), ("54mOhm", "10V", "3.8A")),
        ("DMN3300U", "https://www.diodes.com/assets/Datasheets/ds31181.pdf",
            SOT_23, "30V", ("2A", "Ta=25°C, VGS=4.5V, 1in² pad, 2oz Cu"), ("150mOhm", "4.5V", "4.5A")),
        ("DMN3404L", "https://www.diodes.com/assets/Datasheets/ds31787.pdf",
            SOT_23, "30V", ("5.8A", "Ta=25°C, VGS=10V, 1in² bottom plate, 2oz Cu"), ("28mOhm", "10V", "5.8A")),
        ("2N7002E", "https://www.diodes.com/assets/Datasheets/ds30376.pdf",
            SOT_23, "60V", ("0.3A", HIGH_COPPER), ("3Ohm", "10V", "0.25A")),
        ("2N7002H", "https://www.diodes.com/assets/Datasheets/2N7002H.pdf",
            SOT_23, "60V", ("0.21A", HIGH_COPPER), ("7.5Ohm", "5V", "0.05A")),
        ("2N7002K", "https://www.diodes.com/assets/Datasheets/ds30896.pdf",
            SOT_23, "60V", ("0.38A", HIGH_COPPER), ("2Ohm", "10V", "0.5A")),
        ("BS170F", "https://www.diodes.com/assets/Datasheets/BS170F.pdf",
            SOT_23, "60V", ("0.15A", TA25), ("5Ohm", "10V", "0.2A")),
        ("BS870", "https://www.diodes.com/assets/Datasheets/ds11302.pdf",
            SOT_23, "60V", ("0.25A", "Ta=25°C, recommended pads"), ("5Ohm", "10V", "0.2A")),
        ("BSN20", "https://www.diodes.com/assets/Datasheets/ds31898.pdf",
            SOT_23, "50V", ("0.5A", "25°C, minimum pads"), ("1.8Ohm", "10V", "0.22A")),
        ("BSS123", "https://www.diodes.com/assets/Datasheets/ds30366.pdf",
            SOT_23, "100V", ("0.17A", "Ta=25°C, recommended pads"), ("6Ohm", "10V", "0.17A")),
        ("BSS127S", "https://www.diodes.com/assets/Datasheets/BSS127.pdf",
            SOT_23, "600V", ("0.07A", HIGH_COPPER), ("160Ohm", "10V", "0.016A")),
        ("ZXMP4A16G", "https://www.diodes.com/assets/Datasheets/ZXMP4A16G.pdf",
            SOT_223, "-40V", ("-4.6A", "Ta=25°C, 25x25mm board, high coverage 1oz Cu"), ("60mOhm", "-10V", "-3.8A")),
        ("DMG1012T", "https://www.diodes.com/assets/Datasheets/DMG1012T.pdf",
            SOT_523, "20V", ("0.63A", "Ta=25°C, min pads"), ("400mOhm", "4.5V", "0.6A")),
        ("DMN60H080DS", "https://www.diodes.com/assets/Datasheets/DMN60H080DS.pdf",
            SOT_23, "600V", ("0.08A", "Ta=25°C, VGS=10V, 1in² board, high coverage 2oz Cu"), ("100Ohm", "10V", "0.06A")),
    ]),
    ("MCC Micro-Commercial-Components", &[
        ("2SK3019", "https://www.mccsemi.com/pdf/Products/2SK3019(SOT-523).pdf",
            SOT_523, "30V", ("0.1A", TA25), ("4Ohm", "10V", "0.5A")),
    ]),
    ("AOS Alpha Omega", &[
        ("AO3400A", "https://www.aosmd.com/pdfs/datasheet/AO3400A.pdf",
            SOT_23, "30V", ("5.7A", TA25), ("26.5mOhm", "10V", "5.7A")),
    ]),
    ("Infineon International Rectifier HEXFET Micro3", &[
        ("IRLML0030", "https://www.infineon.com/dgdl/irlml0030pbf.pdf?fileId=5546d462533600a401535664773825df",
            SOT_23, "30V", ("5.3A", "Ta=25°C, VGS=10V"), ("27mOhm", "10V", "5.2A")),
        ("IRLML2060", "https://www.infineon.com/dgdl/irlml2060pbf.pdf?fileId=5546d462533600a401535664b7fb25ee",
            SOT_23, "60V", ("1.2A", "Ta=25°C, VGS=10V"), ("480mOhm", "10V", "1.2A")),
        ("IRLML6244", "https://www.infineon.com/dgdl/Infineon-IRLML6244-DataSheet-v01_01-EN.pdf?fileId=5546d462533600a4015356686fed261f",
            SOT_23, "20V", ("6.3A", "Ta=25°C, VGS=10V"), ("21mOhm", "4.5V", "6.3A")),
    ]),
    ("Siliup", &[
        ("SP2002KNC", "https://www.siliup.com/upload/pdf/202310/SP2002KNC.pdf",
            DFN_1006, "20V", ("0.75A", TA25), ("380mOhm", "4.5V", "0.5A")),
    ]),
    ("Toshiba", &[
        ("T2N7002AK", "https://toshiba-semicon-storage.com/info/T2N7002AK_datasheet_en_20150401.pdf?did=29712&prodName=T2N7002AK",
            SOT_23, "60V", ("0.2A", TA25), ("3.9Ohm", "10V", "0.1A")),
    ]),
    ("Taiwan Semiconductor", &[
        ("TSM2302CX", "https://services.taiwansemi.com/storage/resources/datasheet/TSM2302CX_F2406.pdf",
            SOT_23, "20V", ("3.2A", TA25), ("65mOhm", "4.5V", "3.2A")),
    ]),
    ("Texas Instruments", &[
        ("CSD13380F3", "https://www.ti.com/lit/ds/symlink/csd13380f3.pdf",
            YJM_3, "12V", ("3.6A", "Ta=25°C, 1in² 2oz Cu, 2.1A on min Cu"), ("76mOhm", "4.5V", "0.4A")),
        ("CSD25480F3", "https://www.ti.com/lit/ds/symlink/csd25480f3.pdf",
            YJM_3, "-20V", ("-1.7A", "Ta=25°C, min copper"), ("159mOhm", "-4.5V", "-0.4A")),
    ]),
];

use super::small_switches::{avalanche, clamped, contains, depletion, polarity, single_protection};

// A datasheet referral leaves the original part available for existing designs.
fn suggested_replacement(name: &str) -> Option<&'static str> {
    match name {
        "DMG2302U" | "DMN2075U" => Some("DMN2056U"),
        "DMN2041L" => Some("DMN2040U"),
        "DMN2230U" => Some("DMN2025U"),
        "ZXMN6A07F" => Some("DMN6140L"),
        _ => None,
    }
}

// A manufacturer can discourage new designs without naming a successor.
fn nrnd(name: &str) -> bool {
    name == "ZXM61N02F" || suggested_replacement(name).is_some()
}

// Gate drive grade and technology.
fn grade(name: &str) -> &'static str {
    match name {
        "BUK9832-55A" => "Logic-Level Nexperia TrenchMOS",
        "BUK7880-55A" => "Nexperia TrenchMOS",
        "BS250" => "TO-92-18RM",
        "BS108" | "NDT3055L" | "BSP89" | "BSS214NW" => "Logic-Level",
        "CSD13380F3" | "CSD25480F3" => "FemtoFET PicoStar single",
        _ => "",
    }
}

fn check_zetex_gate_limit(component: &Component, name: &str) {
    let volts = match name {
        "ZXMN2B01F" | "ZXMN2B14FH" => 8,
        "ZXM61N02F" | "ZXMN2A01F" | "ZXMN2A14F" | "ZXMN2F30FH" | "ZXMN2F34FH" | "ZXMN3B01F"
        | "ZXMN3B14F" => 12,
        _ => 20,
    };
    let limit = format!(", ±{volts}V VGS, SOT-23");
    assert!(
        component.field("Description").contains(&limit),
        "{name} gate limit"
    );
}

fn check_description(component: &Component, part: &Part) {
    let &(name, _, (case, ..), voltage, (current, condition), (resistance, gate, load)) = part;
    let negative = polarity(name) < 0;
    for value in [voltage, current, gate, load] {
        assert_eq!(value.starts_with('-'), negative, "{name} sign of {value}");
    }

    let description = component.field("Description");
    let channel = if negative { "P" } else { "N" };
    let mode = if depletion(name) {
        "depletion-mode "
    } else {
        ""
    };
    assert!(
        description.starts_with(&format!("{channel}-Channel {mode}MOSFET, {voltage} VDS, ")),
        "{name} polarity, mode and voltage: {description}"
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
    let single = single_protection(name);
    for (fact, expected) in [
        (", gate ESD protection, ", clamped(name)),
        (", series gate resistor, ", name == "T2N7002AK"),
        (", avalanche rated, ", name == "IRF840A"),
        (
            ", gate protection diode and 16Ohm typ gate resistor, ",
            single,
        ),
    ] {
        assert_eq!(description.contains(fact), expected, "{name} {fact:?}");
    }
    assert_eq!(description.contains("NRND"), nrnd(name), "{name} NRND");
    if nrnd(name) {
        let referral = suggested_replacement(name)
            .map_or_else(String::new, |part| format!(", Diodes suggests {part}"));
        let expected = format!(", {case}, not recommended for new designs (NRND){referral}");
        assert!(
            description.ends_with(&expected),
            "{name} lifecycle: {description}"
        );
        assert!(!description.contains("discontinued") && !description.contains("obsolete"));
        return;
    }
    let suffix = match name {
        "BSP129" => "SOT-223, BSP129H6327XTSA1 active, BSP129H6906XTSA1 discontinued",
        "BS108" => "BS108ZL1G formed leads, TO-92",
        "BS250" => "Siliconix 70209, TO-92-18RM",
        "CSD13380F3" => {
            "0.91nC typ Qg at VGS=4.5V, VDS=6V and ID=0.4A, PicoStar 0.69x0.60mm nominal, YJM-3"
        }
        "CSD25480F3" => {
            "0.70nC typ Qg at VGS=-4.5V, VDS=-10V and ID=-0.4A, PicoStar 0.69x0.60mm nominal, YJM-3"
        }
        _ => case,
    };
    assert!(
        description.ends_with(&format!(", {suffix}")),
        "{name} package: {description}"
    );
}

// The sets must be equal, so a stray polarity, grade, protection or lifecycle
// keyword fails as well as a missing one.
fn check_keywords(component: &Component, name: &str, maker: &str, case: &str) {
    let channel = if polarity(name) < 0 {
        "P-Channel PMOS"
    } else {
        "N-Channel NMOS"
    };
    let mode = if depletion(name) {
        "depletion normally-on"
    } else {
        "enhancement"
    };
    let rated = if avalanche(name) { "avalanche" } else { "" };
    let gate = if clamped(name) || single_protection(name) {
        "ESD"
    } else {
        ""
    };
    let required = [
        maker,
        channel,
        "MOSFET",
        case,
        mode,
        rated,
        gate,
        grade(name),
        if nrnd(name) { "NRND" } else { "" },
    ]
    .join(" ");
    let required: BTreeSet<&str> = required.split_whitespace().collect();
    let actual: BTreeSet<&str> = component.field("ki_keywords").split_whitespace().collect();
    assert_eq!(actual, required, "{name} keywords");
}

#[test]
fn small_switches_keep_package_ratings_and_protection() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_FET.kicad_sym");
    let items = files::load(&path, None)?;
    let mut names = BTreeSet::new();
    for &(maker, parts) in MAKERS {
        for part in parts {
            let &(name, sheet, (case, footprint, filter), ..) = part;
            assert!(names.insert(name), "{name} listed twice");
            let component = items
                .iter()
                .find_map(|item| match &item.asset {
                    Asset::Symbol(symbol) if item.name == name => Some(symbol),
                    _ => None,
                })
                .ok_or_else(|| format!("{name} is missing"))?;
            for (field, expected) in [
                ("Value", name),
                ("Footprint", footprint),
                ("ki_fp_filters", filter),
                ("Datasheet", sheet),
            ] {
                assert_eq!(component.field(field), expected, "{name} {field}");
            }
            assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
            check_description(component, part);
            if maker == "Diodes Zetex" {
                check_zetex_gate_limit(component, name);
            }
            check_keywords(component, name, maker, case);
        }
    }
    assert_eq!(names.len(), 87);
    let listed = items.iter().filter(|item| contains(&item.name)).count();
    assert_eq!(listed, names.len(), "each part appears once in the library");
    Ok(())
}
