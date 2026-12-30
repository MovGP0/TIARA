//! CERN RF packages, including dual RF and DC ports and the separate
//! detector diode contacts of TGA3042-SM.
use super::CernLead;
use tiara_parts::drawing::{Drawing, Geometry};

const AG203_63G: &[CernLead] = &[
    ("1", "GND", "power_in"),
    ("2", "GND", "power_in"),
    ("3", "RF_IN", "input"),
    ("4", "GND", "power_in"),
    ("5", "GND", "power_in"),
    ("6", "RF_OUT/DC_IN", "output"),
];

const AHL5216T8: &[CernLead] = &[
    ("1", "NC", "passive"),
    ("2", "RF_IN", "input"),
    ("3", "NC", "passive"),
    ("4", "NC", "passive"),
    ("5", "NC", "passive"),
    ("6", "VC", "input"),
    ("7", "RF_OUT/DC_IN", "output"),
    ("8", "NC", "passive"),
    ("9", "GND", "power_in"),
];

const AVA_183A: &[CernLead] = &[
    ("1", "NC", "passive"),
    ("2", "RF_IN", "input"),
    ("3", "NC", "passive"),
    ("4", "NC", "passive"),
    ("5", "RF_OUT", "output"),
    ("6", "NC", "passive"),
    ("7", "VD2", "power_in"),
    ("8", "VD1", "power_in"),
    ("9", "GND", "power_in"),
];

const CMA_103: &[CernLead] = &[
    ("1", "NC", "passive"),
    ("2", "NC", "passive"),
    ("3", "RF_IN", "input"),
    ("4", "NC", "passive"),
    ("5", "NC", "passive"),
    ("6", "RF_OUT/DC_IN", "output"),
    ("7", "GND", "power_in"),
    ("8", "NC", "passive"),
    ("9", "EP(GND)", "power_in"),
];

const CMA_84: &[CernLead] = &[
    ("1", "GND", "power_in"),
    ("2", "RF_IN", "input"),
    ("3", "GND", "power_in"),
    ("4", "GND", "power_in"),
    ("5", "GND", "power_in"),
    ("6", "GND", "power_in"),
    ("7", "RF_OUT/DC_IN", "output"),
    ("8", "GND", "power_in"),
    ("9", "EP(GND)", "power_in"),
];

const F1241: &[CernLead] = &[
    ("1", "GA3", "input"),
    ("2", "GA4", "input"),
    ("3", "GA5", "input"),
    ("4", "ISET_A", "passive"),
    ("5", "ISET_B", "passive"),
    ("6", "GB5", "input"),
    ("7", "GB4", "input"),
    ("8", "GB3", "input"),
    ("9", "GB2", "input"),
    ("10", "GB1", "input"),
    ("11", "IN_B+", "input"),
    ("12", "IN_B-", "input"),
    ("13", "GND", "power_in"),
    ("14", "VCC", "power_in"),
    ("15", "NC", "passive"),
    ("16", "NC", "passive"),
    ("17", "OUT_B+", "output"),
    ("18", "OUT_B-", "output"),
    ("19", "~{STBY_B}", "input"),
    ("20", "GND", "power_in"),
    ("21", "GND", "power_in"),
    ("22", "~{STBY_A}", "input"),
    ("23", "OUT_A-", "output"),
    ("24", "OUT_A+", "output"),
    ("25", "NC", "passive"),
    ("26", "NC", "passive"),
    ("27", "VCC", "power_in"),
    ("28", "GND", "power_in"),
    ("29", "IN_A-", "input"),
    ("30", "IN_A+", "input"),
    ("31", "GA1", "input"),
    ("32", "GA2", "input"),
    ("33", "EP(GND)", "power_in"),
];

const MMG3012NT1: &[CernLead] = &[
    ("1", "RFIN", "input"),
    ("2", "GND", "power_in"),
    ("3", "RFOUT/DC_IN", "output"),
];

const MONOLITHIC: &[CernLead] = &[
    ("1", "RF_IN", "input"),
    ("2", "GND", "power_in"),
    ("3", "RF_OUT/DC_IN", "output"),
    ("4", "GND", "power_in"),
];

const HMC589AST89E: &[CernLead] = &[
    ("1", "RFIN", "input"),
    ("2", "GND", "power_in"),
    ("3", "RFOUT/VCC", "output"),
];

const HMC637BPM5E: &[CernLead] = &[
    ("1", "GND", "power_in"),
    ("2", "VGG2", "input"),
    ("3", "NIC_GND", "passive"),
    ("4", "GND", "power_in"),
    ("5", "RFIN", "input"),
    ("6", "GND", "power_in"),
    ("7", "NIC_GND", "passive"),
    ("8", "GND", "power_in"),
    ("9", "GND", "power_in"),
    ("10", "NIC_GND", "passive"),
    ("11", "NIC_GND", "passive"),
    ("12", "NIC_GND", "passive"),
    ("13", "VGG1", "input"),
    ("14", "NIC_GND", "passive"),
    ("15", "ACG3", "passive"),
    ("16", "GND", "power_in"),
    ("17", "GND", "power_in"),
    ("18", "NIC_GND", "passive"),
    ("19", "NIC_GND", "passive"),
    ("20", "GND", "power_in"),
    ("21", "RFOUT/VDD", "output"),
    ("22", "GND", "power_in"),
    ("23", "NIC_GND", "passive"),
    ("24", "GND", "power_in"),
    ("25", "GND", "power_in"),
    ("26", "NIC_GND", "passive"),
    ("27", "NIC_GND", "passive"),
    ("28", "NIC_GND", "passive"),
    ("29", "ACG2", "passive"),
    ("30", "ACG1", "passive"),
    ("31", "NIC_GND", "passive"),
    ("32", "GND", "power_in"),
    ("33", "EP_GND", "power_in"),
];

const HMC8411LP2FE: &[CernLead] = &[
    ("1", "RBIAS", "passive"),
    ("2", "RFIN", "input"),
    ("3", "NC_GND", "passive"),
    ("4", "NC_GND", "passive"),
    ("5", "RFOUT/VDD", "output"),
    ("6", "GND", "power_in"),
    ("7", "EP_GND", "power_in"),
];

const HMC8413LP2FE: &[CernLead] = &[
    ("1", "RBIAS", "passive"),
    ("2", "RFIN", "input"),
    ("3", "GND", "power_in"),
    ("4", "GND", "power_in"),
    ("5", "RFOUT/VDD", "output"),
    ("6", "NC_GND", "passive"),
    ("7", "EP_GND", "power_in"),
];

const NPTB00004A: &[CernLead] = &[
    ("1", "NC", "no_connect"),
    ("2", "RFIN/VG", "passive"),
    ("3", "RFIN/VG", "passive"),
    ("4", "NC", "no_connect"),
    ("5", "NC", "no_connect"),
    ("6", "RFOUT/VD", "passive"),
    ("7", "RFOUT/VD", "passive"),
    ("8", "NC", "no_connect"),
    ("9", "SOURCE_GND", "passive"),
];

const QPA2609: &[CernLead] = &[
    ("1", "GND", "power_in"),
    ("2", "RFIN", "input"),
    ("3", "GND", "power_in"),
    ("4", "VG1", "power_in"),
    ("5", "NC_GND", "passive"),
    ("6", "VG2", "power_in"),
    ("7", "NC_GND", "passive"),
    ("8", "VG3", "power_in"),
    ("9", "GND", "power_in"),
    ("10", "RFOUT", "output"),
    ("11", "GND", "power_in"),
    ("12", "VD3", "power_in"),
    ("13", "NC_GND", "passive"),
    ("14", "VD2", "power_in"),
    ("15", "NC_GND", "passive"),
    ("16", "VD1", "power_in"),
    ("17", "EP_GND", "power_in"),
];

const QPB8808: &[CernLead] = &[
    ("1", "NC", "passive"),
    ("2", "NC", "passive"),
    ("3", "NC", "passive"),
    ("4", "RFIN_A", "input"),
    ("5", "ILIN", "input"),
    ("6", "GNDCS", "power_in"),
    ("7", "GNDCS", "power_in"),
    ("8", "NC", "passive"),
    ("9", "RFIN_B", "input"),
    ("10", "NC", "passive"),
    ("11", "NC", "passive"),
    ("12", "NC", "passive"),
    ("13", "NC", "passive"),
    ("14", "NC", "passive"),
    ("15", "NC", "passive"),
    ("16", "NC", "passive"),
    ("17", "NC", "passive"),
    ("18", "NC", "passive"),
    ("19", "VDD", "power_in"),
    ("20", "NC", "passive"),
    ("21", "NC", "passive"),
    ("22", "NC", "passive"),
    ("23", "NC", "passive"),
    ("24", "RFOUT_B/VDD", "output"),
    ("25", "NC", "passive"),
    ("26", "NC", "passive"),
    ("27", "VCG_ADJ", "input"),
    ("28", "NC", "passive"),
    ("29", "RFOUT_A/VDD", "output"),
    ("30", "NC", "passive"),
    ("31", "NC", "passive"),
    ("32", "NC", "passive"),
    ("33", "NC", "passive"),
    ("34", "VDD", "power_in"),
    ("35", "NC", "passive"),
    ("36", "NC", "passive"),
    ("37", "NC", "passive"),
    ("38", "IDD_ADJ", "input"),
    ("39", "NC", "passive"),
    ("40", "NC", "passive"),
    ("41", "EP_GND", "power_in"),
];

const QPL9065: &[CernLead] = &[
    ("1", "GND", "power_in"),
    ("2", "RFIN", "input"),
    ("3", "GND", "power_in"),
    ("4", "GND", "power_in"),
    ("5", "VPD", "input"),
    ("6", "NC", "passive"),
    ("7", "GND", "power_in"),
    ("8", "VBYP", "input"),
    ("9", "GND", "power_in"),
    ("10", "GND", "power_in"),
    ("11", "RFOUT", "output"),
    ("12", "GND", "power_in"),
    ("13", "VDD2", "power_in"),
    ("14", "GND", "power_in"),
    ("15", "GND", "power_in"),
    ("16", "VDD1", "power_in"),
    ("17", "EP_GND", "power_in"),
];

const TGA2237_SM: &[CernLead] = &[
    ("1", "GND", "power_in"),
    ("2", "GND", "power_in"),
    ("3", "NC", "no_connect"),
    ("4", "GND", "power_in"),
    ("5", "RFIN", "input"),
    ("6", "GND", "power_in"),
    ("7", "NC", "no_connect"),
    ("8", "GND", "power_in"),
    ("9", "GND", "power_in"),
    ("10", "NC", "no_connect"),
    ("11", "NC", "no_connect"),
    ("12", "NC", "no_connect"),
    ("13", "NC", "no_connect"),
    ("14", "NC", "no_connect"),
    ("15", "NC", "no_connect"),
    ("16", "GND", "power_in"),
    ("17", "GND", "power_in"),
    ("18", "NC", "no_connect"),
    ("19", "GND", "power_in"),
    ("20", "RFOUT/DRAIN", "output"),
    ("21", "GND", "power_in"),
    ("22", "NC", "no_connect"),
    ("23", "GND", "power_in"),
    ("24", "GND", "power_in"),
    ("25", "GND", "power_in"),
    ("26", "GATE", "input"),
    ("27", "NC", "no_connect"),
    ("28", "NC", "no_connect"),
    ("29", "NC", "no_connect"),
    ("30", "NC", "no_connect"),
    ("31", "NC", "no_connect"),
    ("32", "GND", "power_in"),
    ("33", "EP_GND", "power_in"),
];

const TGA3042_SM: &[CernLead] = &[
    ("1", "GND", "power_in"),
    ("2", "RFIN", "input"),
    ("3", "GND", "power_in"),
    ("4", "VG1-2", "power_in"),
    ("5", "VG3", "power_in"),
    ("6", "VD", "power_in"),
    ("7", "VREF", "passive"),
    ("8", "VDET", "passive"),
    ("9", "GND", "power_in"),
    ("10", "RFOUT", "output"),
    ("11", "GND", "power_in"),
    ("12", "VDET", "passive"),
    ("13", "VREF", "passive"),
    ("14", "VD", "power_in"),
    ("15", "VG3", "power_in"),
    ("16", "VG1-2", "power_in"),
    ("17", "EP_GND", "power_in"),
];

pub(super) const CHANNELS: &[(&str, &[&[CernLead]])] = &[
    ("AG203-63G", &[AG203_63G]),
    ("AHL5216T8", &[AHL5216T8]),
    ("AVA-183A+", &[AVA_183A]),
    ("CMA-103+", &[CMA_103]),
    ("CMA-84+", &[CMA_84]),
    ("F1241", &[F1241]),
    ("MMG3012NT1", &[MMG3012NT1]),
    ("MMG3H21NT1", &[MMG3012NT1]),
    ("Monolithic Amplifier Type 1", &[MONOLITHIC]),
    ("HMC589AST89E", &[HMC589AST89E]),
    ("HMC637BPM5E", &[HMC637BPM5E]),
    ("HMC8411LP2FE", &[HMC8411LP2FE]),
    ("HMC8413LP2FE", &[HMC8413LP2FE]),
    ("NPTB00004A", &[NPTB00004A]),
    ("QPA2609", &[QPA2609]),
    ("QPB8808", &[QPB8808]),
    ("QPL9065", &[QPL9065]),
    ("TGA2237-SM", &[TGA2237_SM]),
    ("TGA3042-SM", &[TGA3042_SM]),
    ("TQP7M9105", &[HMC589AST89E]),
    ("Monolithic Amplifier Type 1 Tab", &[MONOLITHIC]),
];

pub(super) fn check(name: &str, body: &Drawing) {
    for pin in &body.pins {
        let expected = match pin.name.as_str() {
            "~{STBY_A}" | "~{STBY_B}" => "inverted",
            _ => "line",
        };
        assert_eq!(pin.shape, expected, "{name} pin {}", pin.number);
    }
    let count = |text: &str| {
        body.artwork
            .graphics
            .iter()
            .filter(|g| matches!(&g.geometry, Geometry::Text{label} if label.value==text))
            .count()
    };
    if name == "NPTB00004A" {
        assert_eq!(count("GaN"), 1);
        assert_eq!(count("m"), 0);
    } else if body.style == 2 {
        let channels = if matches!(name, "F1241" | "QPB8808") {
            2
        } else {
            1
        };
        assert_eq!(count("m"), channels, "{name} gain marks");
    }
    if name.starts_with("Monolithic Amplifier Type 1") {
        assert_eq!(count("TAB"), usize::from(name.ends_with(" Tab")));
    }
}
