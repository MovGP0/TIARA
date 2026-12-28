use super::CernLead;

// Each unit begins with the positive and negative inputs or IN and REF.
// Differential feedback taps share their matching load output.
const DRIVER_AD8475: &[CernLead] = &[
    ("9", "+IN0.4x", "input"),
    ("2", "-IN0.4x", "input"),
    ("10", "+IN0.8x", "input"),
    ("1", "-IN0.8x", "input"),
    ("4", "VOCM", "input"),
    ("3", "+Vs", "power_in"),
    ("8", "-Vs", "power_in"),
    ("6", "OUT-", "output"),
    ("5", "OUT+", "output"),
    ("7", "NC", "no_connect"),
];

const DRIVER_AD8476: &[CernLead] = &[
    ("8", "IN+", "input"),
    ("1", "IN-", "input"),
    ("3", "VOCM", "input"),
    ("2", "+Vs", "power_in"),
    ("7", "-Vs", "power_in"),
    ("5", "-OUT", "output"),
    ("4", "+OUT", "output"),
    ("6", "NC", "no_connect"),
];

const DRIVER_ADA4922_1: &[CernLead] = &[
    ("8", "IN", "input"),
    ("2", "REF", "input"),
    ("7", "~{DIS}", "input"),
    ("3", "Vs+", "power_in"),
    ("4", "OUT+", "output"),
    ("5", "OUT-", "output"),
    ("1", "NIC", "no_connect"),
    ("9", "EP", "passive"),
    ("6", "Vs-", "power_in"),
];

const DRIVER_DIFFERENTIAL_FEEDBACK_EP17: &[CernLead] = &[
    ("2", "+IN", "input"),
    ("3", "-IN", "input"),
    ("4", "+FB", "passive"),
    ("9", "VOCM", "input"),
    ("1", "-FB", "passive"),
    ("12", "~{PD}", "input"),
    ("5", "+VS", "power_in"),
    ("13", "-VS", "power_in"),
    ("6", "+VS", "power_in"),
    ("14", "-VS", "power_in"),
    ("7", "+VS", "power_in"),
    ("15", "-VS", "power_in"),
    ("8", "+VS", "power_in"),
    ("16", "-VS", "power_in"),
    ("10", "+OUT", "output"),
    ("11", "-OUT", "output"),
    ("17", "EP", "passive"),
];

const DRIVER_ADA4930_2_A: &[CernLead] = &[
    ("24", "+IN1", "input"),
    ("1", "-IN1", "input"),
    ("25", "EP", "passive"),
    ("2", "+FB1", "passive"),
    ("17", "VOCM1", "input"),
    ("23", "-FB1", "passive"),
    ("20", "~{PD1}", "input"),
    ("3", "+VS1", "power_in"),
    ("21", "-VS1", "power_in"),
    ("4", "+VS1", "power_in"),
    ("22", "-VS1", "power_in"),
    ("18", "+OUT1", "output"),
    ("19", "-OUT1", "output"),
];

const DRIVER_ADA4930_2_B: &[CernLead] = &[
    ("6", "+IN2", "input"),
    ("7", "-IN2", "input"),
    ("25", "EP", "passive"),
    ("8", "+FB2", "passive"),
    ("11", "VOCM2", "input"),
    ("5", "-FB2", "passive"),
    ("14", "~{PD2}", "input"),
    ("9", "+VS2", "power_in"),
    ("15", "-VS2", "power_in"),
    ("10", "+VS2", "power_in"),
    ("16", "-VS2", "power_in"),
    ("12", "+OUT2", "output"),
    ("13", "-OUT2", "output"),
];

const DRIVER_ADA4941_1YRZ: &[CernLead] = &[
    ("8", "IN", "input"),
    ("2", "REF", "input"),
    ("1", "FB", "input"),
    ("7", "DIS", "input"),
    ("3", "V+", "power_in"),
    ("4", "OUT+", "output"),
    ("5", "OUT-", "output"),
    ("6", "V-", "power_in"),
];

const DRIVER_ADA4945_1: &[CernLead] = &[
    ("2", "+IN", "input"),
    ("3", "-IN", "input"),
    ("5", "MODE", "input"),
    ("8", "+Vclamp", "input"),
    ("4", "+FB", "passive"),
    ("9", "VOCM", "input"),
    ("1", "-FB", "passive"),
    ("13", "-Vclamp", "input"),
    ("12", "~{DISABLE}", "input"),
    ("6", "+VS", "power_in"),
    ("14", "-VS", "power_in"),
    ("7", "+VS", "power_in"),
    ("15", "-VS", "power_in"),
    ("17", "EP", "power_in"),
    ("10", "+OUT", "output"),
    ("11", "-OUT", "output"),
    ("16", "DGND", "power_in"),
];

const DRIVER_ADL556X_EP17: &[CernLead] = &[
    ("1", "VIP2", "input"),
    ("4", "VIN2", "input"),
    ("2", "VIP1", "input"),
    ("3", "VIN1", "input"),
    ("12", "ENBL", "input"),
    ("5", "VCC", "power_in"),
    ("6", "VCC", "power_in"),
    ("7", "VCC", "power_in"),
    ("8", "VCC", "power_in"),
    ("11", "VOP", "output"),
    ("10", "VON", "output"),
    ("9", "VCOM", "input"),
    ("13", "GND", "power_in"),
    ("14", "GND", "power_in"),
    ("15", "GND", "power_in"),
    ("16", "GND", "power_in"),
    ("17", "EP", "power_in"),
];

pub(super) const CHANNELS: &[(&str, &[&[CernLead]])] = &[
    ("AD8475ARMZ", &[DRIVER_AD8475]),
    ("AD8476ARMZ", &[DRIVER_AD8476]),
    ("AD8476BRMZ", &[DRIVER_AD8476]),
    ("ADA4922-1", &[DRIVER_ADA4922_1]),
    ("ADA4927-1", &[DRIVER_DIFFERENTIAL_FEEDBACK_EP17]),
    ("ADA4930-1", &[DRIVER_DIFFERENTIAL_FEEDBACK_EP17]),
    ("ADA4930-2", &[DRIVER_ADA4930_2_A, DRIVER_ADA4930_2_B]),
    ("ADA4932-1", &[DRIVER_DIFFERENTIAL_FEEDBACK_EP17]),
    ("ADA4937-1", &[DRIVER_DIFFERENTIAL_FEEDBACK_EP17]),
    ("ADA4938-1", &[DRIVER_DIFFERENTIAL_FEEDBACK_EP17]),
    ("ADA4941-1YRZ", &[DRIVER_ADA4941_1YRZ]),
    ("ADA4945-1", &[DRIVER_ADA4945_1]),
    ("ADL5562", &[DRIVER_ADL556X_EP17]),
    ("ADL5565", &[DRIVER_ADL556X_EP17]), // TIARA_Bonds 13,14,15,16,17
];

pub(super) fn bonds(model: &str, unit: usize) -> &'static [&'static [&'static str]] {
    match (model, unit) {
        ("ADA4930-2", 1) => &[&["18", "2"], &["19", "23"]],
        ("ADA4930-2", 2) => &[&["12", "8"], &["13", "5"]],
        ("ADA4927-1" | "ADA4930-1" | "ADA4932-1" | "ADA4937-1" | "ADA4938-1" | "ADA4945-1", 1) => {
            &[&["10", "4"], &["11", "1"]]
        }
        ("ADL5565", 1) => &[&["13", "14", "15", "16", "17"]],
        _ => &[],
    }
}
