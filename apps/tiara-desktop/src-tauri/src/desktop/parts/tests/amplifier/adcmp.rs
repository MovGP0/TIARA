use super::CernLead;

// Each signal unit starts with its noninverting and inverting inputs.
// ADCMP551 carries both channels in one unit. ADCMP562 and ADCMP563
// use the third unit for supply pins and the optional LFCSP pad.
const ADCMP551_LEADS: &[CernLead] = &[
    ("8", "+INA", "input"),
    ("7", "-INA", "input"),
    ("9", "+INB", "input"),
    ("10", "-INB", "input"),
    ("4", "LEA", "input"),
    ("5", "~{LEA}", "input"),
    ("13", "LEB", "input"),
    ("12", "~{LEB}", "input"),
    ("1", "QA", "open_emitter"),
    ("2", "~{QA}", "open_emitter"),
    ("16", "QB", "open_emitter"),
    ("15", "~{QB}", "open_emitter"),
    ("6", "VCCI", "power_in"),
    ("3", "VCCO", "power_in"),
    ("14", "VCCO", "power_in"),
    ("11", "AGND", "power_in"),
];

const ADCMP553BRM_LEADS: &[CernLead] = &[
    ("3", "+INA", "input"),
    ("4", "-INA", "input"),
    ("2", "LEA", "input"),
    ("1", "~{LEA}", "input"),
    ("6", "QA", "open_emitter"),
    ("5", "~{QA}", "open_emitter"),
    ("7", "VCC", "power_in"),
    ("8", "AGND", "power_in"),
];

const ADCMP562BRQZ_A: &[CernLead] = &[
    ("9", "+INA", "input"),
    ("8", "-INA", "input"),
    ("5", "LEA", "input"),
    ("6", "~{LEA}", "input"),
    ("10", "HYSA", "input"),
    ("2", "QA", "open_emitter"),
    ("3", "~{QA}", "open_emitter"),
];

const ADCMP562BRQZ_B: &[CernLead] = &[
    ("12", "+INB", "input"),
    ("13", "-INB", "input"),
    ("16", "LEB", "input"),
    ("15", "~{LEB}", "input"),
    ("11", "HYSB", "input"),
    ("19", "QB", "open_emitter"),
    ("18", "~{QB}", "open_emitter"),
];

const ADCMP562BRQZ_POWER: &[CernLead] = &[
    ("1", "VDD", "power_in"),
    ("4", "VDD", "power_in"),
    ("20", "VDD", "power_in"),
    ("7", "VEE", "power_in"),
    ("14", "VCC", "power_in"),
    ("17", "GND", "power_in"),
];

const ADCMP563BCPZ_A: &[CernLead] = &[
    ("2", "+INA", "input"),
    ("1", "-INA", "input"),
    ("14", "LEA", "input"),
    ("15", "~{LEA}", "input"),
    ("11", "QA", "open_emitter"),
    ("12", "~{QA}", "open_emitter"),
];

const ADCMP563BCPZ_B: &[CernLead] = &[
    ("3", "+INB", "input"),
    ("4", "-INB", "input"),
    ("7", "LEB", "input"),
    ("6", "~{LEB}", "input"),
    ("10", "QB", "open_emitter"),
    ("9", "~{QB}", "open_emitter"),
];

const ADCMP563BCPZ_POWER: &[CernLead] = &[
    ("5", "VCC", "power_in"),
    ("8", "GND", "power_in"),
    ("16", "VEE", "power_in"),
    ("13", "GND", "power_in"),
    ("17", "EP", "passive"),
];

const ADCMP563BRQZ_A: &[CernLead] = &[
    ("8", "+INA", "input"),
    ("7", "-INA", "input"),
    ("4", "LEA", "input"),
    ("5", "~{LEA}", "input"),
    ("1", "QA", "open_emitter"),
    ("2", "~{QA}", "open_emitter"),
];

const ADCMP563BRQZ_B: &[CernLead] = &[
    ("9", "+INB", "input"),
    ("10", "-INB", "input"),
    ("13", "LEB", "input"),
    ("12", "~{LEB}", "input"),
    ("16", "QB", "open_emitter"),
    ("15", "~{QB}", "open_emitter"),
];

const ADCMP563BRQZ_POWER: &[CernLead] = &[
    ("11", "VCC", "power_in"),
    ("14", "GND", "power_in"),
    ("6", "VEE", "power_in"),
    ("3", "GND", "power_in"),
];

const ADCMP573_LEADS: &[CernLead] = &[
    ("2", "VP", "input"),
    ("3", "VN", "input"),
    ("1", "VTP", "passive"),
    ("4", "VTN", "passive"),
    ("14", "HYS", "input"),
    ("7", "LE", "input"),
    ("6", "~{LE}", "input"),
    ("5", "VCCI", "power_in"),
    ("16", "VCCI", "power_in"),
    ("15", "GND", "power_in"),
    ("11", "Q", "open_emitter"),
    ("10", "~{Q}", "open_emitter"),
    ("8", "VTT", "power_in"),
    ("9", "VCCO", "power_in"),
    ("12", "VCCO", "power_in"),
    ("13", "GND", "power_in"),
    ("17", "EP", "passive"),
];

const ADCMP582_LEADS: &[CernLead] = &[
    ("2", "VP", "input"),
    ("3", "VN", "input"),
    ("1", "VTP", "passive"),
    ("4", "VTN", "passive"),
    ("14", "HYS", "input"),
    ("7", "LE", "input"),
    ("6", "~{LE}", "input"),
    ("5", "VCCI", "power_in"),
    ("16", "VCCI", "power_in"),
    ("13", "VEE", "power_in"),
    ("11", "Q", "open_emitter"),
    ("10", "~{Q}", "open_emitter"),
    ("8", "VTT", "power_in"),
    ("15", "GND", "power_in"),
    ("9", "VCCO", "power_in"),
    ("12", "VCCO", "power_in"),
    ("17", "EP", "passive"),
];

const ADCMP603_605_LEADS: &[CernLead] = &[
    ("4", "VP", "input"),
    ("6", "VN", "input"),
    ("2", "VCCI", "power_in"),
    ("1", "VCCO", "power_in"),
    ("12", "Q", "output"),
    ("10", "~{Q}", "output"),
    ("3", "VEE", "power_in"),
    ("5", "VEE", "power_in"),
    ("9", "VEE", "power_in"),
    ("11", "VEE", "power_in"),
    ("7", "~{SDN}", "input"),
    ("8", "~{LE}/HYS", "input"),
    ("13", "EP", "passive"),
];

const ADCMP604_LEADS: &[CernLead] = &[
    ("3", "VP", "input"),
    ("4", "VN", "input"),
    ("5", "VCCI/VCCO", "power_in"),
    ("2", "VEE", "power_in"),
    ("1", "Q", "output"),
    ("6", "~{Q}", "output"),
];

pub(super) const CHANNELS: &[(&str, &[&[CernLead]])] = &[
    ("ADCMP551", &[ADCMP551_LEADS]),
    ("ADCMP553BRM", &[ADCMP553BRM_LEADS]),
    (
        "ADCMP562BRQZ",
        &[ADCMP562BRQZ_A, ADCMP562BRQZ_B, ADCMP562BRQZ_POWER],
    ),
    (
        "ADCMP563BCPZ",
        &[ADCMP563BCPZ_A, ADCMP563BCPZ_B, ADCMP563BCPZ_POWER],
    ),
    (
        "ADCMP563BRQZ",
        &[ADCMP563BRQZ_A, ADCMP563BRQZ_B, ADCMP563BRQZ_POWER],
    ),
    ("ADCMP573BCPZ", &[ADCMP573_LEADS]),
    ("ADCMP582BCPZ", &[ADCMP582_LEADS]),
    ("ADCMP603", &[ADCMP603_605_LEADS]),
    ("ADCMP604", &[ADCMP604_LEADS]),
    ("ADCMP605BCPZ", &[ADCMP603_605_LEADS]),
];
