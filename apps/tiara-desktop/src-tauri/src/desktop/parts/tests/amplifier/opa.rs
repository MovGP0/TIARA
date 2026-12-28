use super::CernLead;

// Signal pairs start with the noninverting input. OPA2673 keeps both
// channels in one unit. OPA3692 uses unit four for supplies and controls.
const OPA_454: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("6", "OUT", "tri_state"),
    ("5", "~{FLAG}", "open_collector"),
    ("8", "E/D", "input"),
    ("1", "E/D_COM", "input"),
    ("9", "EP", "power_in"),
];

const OPA_462: &[CernLead] = &[
    ("3", "+IN", "input"),
    ("2", "-IN", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("6", "OUT", "tri_state"),
    ("5", "~{FLAG}", "open_collector"),
    ("8", "E/D", "input"),
    ("1", "E/D_COM", "input"),
    ("9", "EP", "power_in"),
];

const OPA_541AM: &[CernLead] = &[
    ("4", "IN+", "input"),
    ("5", "IN-", "input"),
    ("3", "+Vs", "power_in"),
    ("6", "-Vs", "power_in"),
    ("1", "ISENS", "input"),
    ("8", "VO", "output"),
    ("2", "NC", "no_connect"),
    ("7", "NC", "no_connect"),
    ("9", "CASE", "passive"),
    ("10", "CASE", "passive"),
];

const OPA_541AP: &[CernLead] = &[
    ("1", "IN+", "input"),
    ("2", "IN-", "input"),
    ("10", "+Vs", "power_in"),
    ("11", "+Vs", "power_in"),
    ("3", "-Vs", "power_in"),
    ("4", "-Vs", "power_in"),
    ("8", "ISENS", "input"),
    ("5", "VO", "output"),
    ("7", "VO", "passive"),
    ("6", "NC", "no_connect"),
    ("9", "NC", "no_connect"),
];

const OPA_547_548: &[CernLead] = &[
    ("1", "IN+", "input"),
    ("2", "IN-", "input"),
    ("7", "E/S", "bidirectional"),
    ("3", "ILIM", "input"),
    ("5", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("6", "VO", "tri_state"),
];

const OPA_548F: &[CernLead] = &[
    ("1", "IN+", "input"),
    ("2", "IN-", "input"),
    ("7", "E/S", "bidirectional"),
    ("3", "ILIM", "input"),
    ("5", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("6", "VO", "tri_state"),
    ("8", "EP", "power_in"),
];

const OPA_549: &[CernLead] = &[
    ("4", "IN+", "input"),
    ("3", "IN-", "input"),
    ("9", "E/S", "bidirectional"),
    ("8", "ILIM", "input"),
    ("6", "REF", "input"),
    ("10", "V+", "power_in"),
    ("11", "V+", "power_in"),
    ("5", "V-", "power_in"),
    ("7", "V-", "power_in"),
    ("1", "VO", "tri_state"),
    ("2", "VO", "passive"),
];

const OPA_564AIDWP: &[CernLead] = &[
    ("5", "IN+", "input"),
    ("6", "IN-", "input"),
    ("12", "TSENSE", "passive"),
    ("8", "IFLAG", "output"),
    ("9", "ISET", "input"),
    ("1", "V-", "power_in"),
    ("10", "V-", "power_in"),
    ("11", "V-", "power_in"),
    ("20", "V-", "power_in"),
    ("13", "V-_PWR", "power_in"),
    ("14", "V-_PWR", "power_in"),
    ("16", "VOUT", "passive"),
    ("15", "VOUT", "tri_state"),
    ("4", "E/~{S}", "input"),
    ("3", "TFLAG", "output"),
    ("7", "VDIG", "power_in"),
    ("2", "V+", "power_in"),
    ("17", "V+_PWR", "power_in"),
    ("18", "V+_PWR", "power_in"),
    ("19", "V+_PWR", "power_in"),
    ("21", "EP", "power_in"),
];

const OPA_2673: &[CernLead] = &[
    ("3", "+INA", "input"),
    ("2", "-INA", "input"),
    ("10", "+INB", "input"),
    ("11", "-INB", "input"),
    ("1", "NC", "no_connect"),
    ("5", "NC", "no_connect"),
    ("9", "A1", "input"),
    ("8", "A0", "input"),
    ("14", "V+", "power_in"),
    ("16", "OUTA", "tri_state"),
    ("13", "OUTB", "tri_state"),
    ("6", "NC", "no_connect"),
    ("12", "NC", "no_connect"),
    ("15", "NC", "no_connect"),
    ("4", "GND", "power_in"),
    ("7", "V-", "power_in"),
    ("17", "EP", "power_in"),
];

const OPA_3692_A: &[CernLead] = &[
    ("2", "+INA", "input"),
    ("1", "-INA", "input"),
    ("14", "OUTA", "tri_state"),
];

const OPA_3692_B: &[CernLead] = &[
    ("5", "+INB", "input"),
    ("4", "-INB", "input"),
    ("12", "OUTB", "tri_state"),
];

const OPA_3692_C: &[CernLead] = &[
    ("8", "+INC", "input"),
    ("7", "-INC", "input"),
    ("10", "OUTC", "tri_state"),
];

const OPA_3692_POWER: &[CernLead] = &[
    ("16", "~{DISA}", "input"),
    ("3", "~{DISB}", "input"),
    ("6", "~{DISC}", "input"),
    ("15", "+VS", "power_in"),
    ("11", "+VS", "power_in"),
    ("13", "-VS", "power_in"),
    ("9", "-VS", "power_in"),
];

const OPA_653: &[CernLead] = &[
    ("3", "+IN", "input"),
    ("2", "-IN", "input"),
    ("1", "NC", "no_connect"),
    ("5", "NC", "no_connect"),
    ("8", "NC", "no_connect"),
    ("7", "Vs+", "power_in"),
    ("6", "OUT", "output"),
    ("4", "Vs-", "power_in"),
    ("9", "EP", "power_in"),
];

const OPA_692IDBV: &[CernLead] = &[
    ("3", "+IN", "input"),
    ("4", "-IN", "input"),
    ("5", "~{DIS}", "input"),
    ("6", "Vs+", "power_in"),
    ("1", "OUT", "tri_state"),
    ("2", "Vs-", "power_in"),
];

const OPA_818IDRG: &[CernLead] = &[
    ("4", "IN+", "input"),
    ("3", "IN-", "input"),
    ("2", "FB", "output"),
    ("8", "VS+", "power_in"),
    ("5", "VS-", "power_in"),
    ("1", "~{PD}", "input"),
    ("9", "EP", "passive"),
    ("7", "OUT", "output"),
    ("6", "NC", "no_connect"),
];

const OPA_857: &[CernLead] = &[
    ("15", "IN", "input"),
    ("2", "CTRL", "input"),
    ("13", "TEST_SD", "input"),
    ("14", "TEST_IN", "input"),
    ("16", "NC", "no_connect"),
    ("9", "+VS", "power_in"),
    ("10", "+VS", "power_in"),
    ("11", "+VS", "power_in"),
    ("8", "OUT", "output"),
    ("5", "OUTN", "output"),
    ("1", "GND", "power_in"),
    ("3", "GND", "power_in"),
    ("4", "GND", "power_in"),
    ("6", "GND", "power_in"),
    ("7", "GND", "power_in"),
    ("12", "GND", "power_in"),
    ("17", "EP", "passive"),
];

pub(super) const CHANNELS: &[(&str, &[&[CernLead]])] = &[
    ("OPA454", &[OPA_454]),
    ("OPA462", &[OPA_462]),
    ("OPA541AM", &[OPA_541AM]),
    ("OPA541AP", &[OPA_541AP]),
    ("OPA547", &[OPA_547_548]),
    ("OPA548", &[OPA_547_548]),
    ("OPA548F", &[OPA_548F]),
    ("OPA549", &[OPA_549]),
    ("OPA564AIDWP", &[OPA_564AIDWP]),
    ("OPA2673", &[OPA_2673]),
    (
        "OPA3692",
        &[OPA_3692_A, OPA_3692_B, OPA_3692_C, OPA_3692_POWER],
    ),
    ("OPA653", &[OPA_653]),
    ("OPA692IDBV", &[OPA_692IDBV]),
    ("OPA818IDRG", &[OPA_818IDRG]),
    ("OPA857", &[OPA_857]),
];

pub(super) fn bonds(model: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match model {
        "OPA454" | "OPA462" => &[&["4", "9"]],
        "OPA541AP" => &[&["5", "7"], &["3", "4"], &["10", "11"]],
        "OPA548F" => &[&["4", "8"]],
        "OPA549" => &[&["1", "2"], &["5", "7"], &["10", "11"]],
        "OPA564AIDWP" => &[&["15", "16"], &["1", "10", "11", "20", "21"]],
        "OPA2673" => &[&["7", "17"]],
        _ => return None,
    })
}
