//! CERN difference amplifiers, video receivers, line drivers and variable gain stages.
use super::CernLead;

const AD_AD629_A: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("1", "REF-", "input"),
    ("5", "REF+", "input"),
    ("7", "+Vs", "power_in"),
    ("6", "OUT", "output"),
    ("8", "NC", "no_connect"),
    ("4", "-Vs", "power_in"),
];
const AD_AD8207_A: &[CernLead] = &[
    ("8", "+IN", "input"),
    ("1", "-IN", "input"),
    ("4", "RANGE", "input"),
    ("6", "V+", "power_in"),
    ("5", "OUT", "output"),
    ("7", "VREF1", "input"),
    ("3", "VREF2", "input"),
    ("2", "GND", "power_in"),
];
const AD_AD8418A_A: &[CernLead] = &[
    ("8", "IN+", "input"),
    ("1", "IN-", "input"),
    ("4", "NC", "no_connect"),
    ("6", "Vs", "power_in"),
    ("7", "VREF1", "input"),
    ("5", "OUT", "output"),
    ("3", "VREF2", "input"),
    ("2", "GND", "power_in"),
];

const AD_8273_A: &[CernLead] = &[
    ("3", "+INA", "input"),
    ("2", "-INA", "input"),
    ("12", "SENSEA", "input"),
    ("13", "OUTA", "output"),
    ("14", "REFA", "input"),
];
const AD_8273_B: &[CernLead] = &[
    ("5", "+INB", "input"),
    ("6", "-INB", "input"),
    ("10", "SENSEB", "input"),
    ("9", "OUTB", "output"),
    ("8", "REFB", "input"),
];
const AD_8273_P: &[CernLead] = &[
    ("11", "+Vs", "power_in"),
    ("1", "NC", "no_connect"),
    ("4", "-Vs", "power_in"),
    ("7", "NC", "no_connect"),
];

const AD_8275_A: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("7", "+Vs", "power_in"),
    ("5", "SENSE", "input"),
    ("6", "OUT", "output"),
    ("8", "REF2", "input"),
    ("1", "REF1", "input"),
    ("4", "-Vs", "power_in"),
];
const AD_830_A: &[CernLead] = &[
    ("1", "X1", "input"),
    ("2", "X2", "input"),
    ("3", "Y1", "input"),
    ("4", "Y2", "input"),
    ("8", "VP", "power_in"),
    ("7", "OUT", "output"),
    ("6", "NC", "no_connect"),
    ("5", "VN", "power_in"),
];
const AD_8145_A: &[CernLead] = &[
    ("10", "IN+_R", "input"),
    ("11", "IN-_R", "input"),
    ("6", "REF_R", "input"),
    ("7", "GAIN_R", "input"),
    ("21", "OUT_R", "output"),
];
const AD_8145_B: &[CernLead] = &[
    ("4", "IN+_G", "input"),
    ("5", "IN-_G", "input"),
    ("2", "REF_G", "input"),
    ("3", "GAIN_G", "input"),
    ("22", "OUT_G", "output"),
];
const AD_8145_C: &[CernLead] = &[
    ("30", "IN+_B", "input"),
    ("31", "IN-_B", "input"),
    ("28", "REF_B", "input"),
    ("29", "GAIN_B", "input"),
    ("23", "OUT_B", "output"),
];
const AD_8145_D: &[CernLead] = &[
    ("12", "COMPA_IN+", "input"),
    ("13", "COMPA_IN-", "input"),
    ("14", "COMPA_OUT", "output"),
];
const AD_8145_E: &[CernLead] = &[
    ("19", "COMPB_IN+", "input"),
    ("18", "COMPB_IN-", "input"),
    ("15", "COMPB_OUT", "output"),
];
const AD_8145_F: &[CernLead] = &[
    ("27", "~{DIS/PD}", "input"),
    ("20", "VS+", "power_in"),
    ("26", "VS-", "power_in"),
    ("1", "GND", "power_in"),
    ("8", "GND", "power_in"),
    ("9", "GND", "power_in"),
    ("16", "GND", "power_in"),
    ("17", "GND", "power_in"),
    ("24", "GND", "power_in"),
    ("25", "GND", "power_in"),
    ("32", "GND", "power_in"),
    ("33", "EP", "power_in"),
];

const AD_AD624BDZ: &[CernLead] = &[
    ("2", "+IN", "input"),
    ("1", "-IN", "input"),
    ("13", "G=100", "passive"),
    ("12", "G=200", "passive"),
    ("11", "G=500", "passive"),
    ("16", "RG1", "passive"),
    ("3", "RG2", "passive"),
    ("4", "IN_NULL", "passive"),
    ("5", "IN_NULL", "passive"),
    ("8", "+VS", "power_in"),
    ("10", "SENSE", "input"),
    ("9", "OUT", "output"),
    ("6", "REF", "input"),
    ("14", "OUT_NULL", "passive"),
    ("15", "OUT_NULL", "passive"),
    ("7", "-VS", "power_in"),
];
const AD_AD625CDZ: &[CernLead] = &[
    ("1", "+IN", "input"),
    ("16", "-IN", "input"),
    ("15", "-GS", "input"),
    ("12", "-GD", "output"),
    ("5", "+GD", "output"),
    ("2", "+GS", "input"),
    ("3", "RTI", "passive"),
    ("4", "RTI", "passive"),
    ("9", "+VS", "power_in"),
    ("11", "SENSE", "input"),
    ("10", "VOUT", "output"),
    ("7", "REF", "input"),
    ("6", "NC", "no_connect"),
    ("13", "RTO", "passive"),
    ("14", "RTO", "passive"),
    ("8", "-VS", "power_in"),
];

const AD_8244_A: &[CernLead] = &[
    ("1", "IN_A", "input"),
    ("5", "IN_B", "input"),
    ("6", "IN_C", "input"),
    ("10", "IN_D", "input"),
    ("3", "+VS", "power_in"),
    ("2", "OUT_A", "output"),
    ("4", "OUT_B", "output"),
    ("7", "OUT_C", "output"),
    ("9", "OUT_D", "output"),
    ("8", "-VS", "power_in"),
];
const AD_8494_A: &[CernLead] = &[
    ("8", "IN+", "input"),
    ("1", "IN-", "input"),
    ("7", "V+", "power_in"),
    ("3", "V-", "power_in"),
    ("2", "REF", "input"),
    ("5", "SENSE", "input"),
    ("6", "OUT", "output"),
    ("4", "NC", "no_connect"),
];

const AD_AD8330ACPZ_A: &[CernLead] = &[
    ("2", "INHI", "input"),
    ("3", "INLO", "input"),
    ("4", "MODE", "input"),
    ("16", "ENBL", "input"),
    ("5", "VDBS", "input"),
    ("6", "CMGN", "input"),
    ("14", "VPOS", "power_in"),
    ("12", "VPSO", "power_in"),
    ("1", "VPSI", "power_in"),
    ("11", "OPHI", "output"),
    ("10", "OPLO", "output"),
    ("9", "CMOP", "power_in"),
    ("8", "VMAG", "input"),
    ("15", "OFST", "input"),
    ("13", "CNTR", "input"),
    ("7", "COMM", "power_in"),
    ("17", "EP", "passive"),
];
const AD_AD8336_A: &[CernLead] = &[
    ("4", "IN+", "input"),
    ("5", "IN-", "input"),
    ("8", "PRAO", "output"),
];
const AD_AD8336_B: &[CernLead] = &[
    ("11", "GPOS", "input"),
    ("12", "GNEG", "input"),
    ("2", "PWRA", "input"),
    ("9", "VGAI", "input"),
    ("13", "VPOS", "power_in"),
    ("3", "VCOM", "power_in"),
    ("10", "VNEG", "power_in"),
    ("1", "VOUT", "output"),
    ("16", "NC", "no_connect"),
    ("15", "NC", "no_connect"),
    ("14", "NC", "no_connect"),
    ("7", "NC", "no_connect"),
    ("6", "NC", "no_connect"),
    ("17", "EP", "passive"),
];
const AD_AD8376_A: &[CernLead] = &[
    ("30", "IPA+", "input"),
    ("29", "IPA-", "input"),
    ("4", "VCMA", "input"),
    ("31", "A0", "input"),
    ("32", "A1", "input"),
    ("1", "A2", "input"),
    ("2", "A3", "input"),
    ("3", "A4", "input"),
    ("23", "OPA-", "open_collector"),
    ("25", "OPA-", "open_collector"),
    ("24", "OPA+", "open_collector"),
    ("26", "OPA+", "open_collector"),
    ("22", "ENBA", "input"),
    ("27", "VCCA", "power_in"),
    ("33", "EP", "power_in"),
    ("21", "GNDA", "power_in"),
    ("28", "GNDA", "power_in"),
];
const AD_AD8376_B: &[CernLead] = &[
    ("11", "IPB+", "input"),
    ("12", "IPB-", "input"),
    ("5", "VCMB", "input"),
    ("10", "B0", "input"),
    ("9", "B1", "input"),
    ("8", "B2", "input"),
    ("7", "B3", "input"),
    ("6", "B4", "input"),
    ("16", "OPB-", "open_collector"),
    ("18", "OPB-", "open_collector"),
    ("15", "OPB+", "open_collector"),
    ("17", "OPB+", "open_collector"),
    ("19", "ENBB", "input"),
    ("14", "VCCB", "power_in"),
    ("13", "GNDB", "power_in"),
    ("20", "GNDB", "power_in"),
];

const AD_AD8019ARU_A: &[CernLead] = &[
    ("4", "+IN", "input"),
    ("3", "-IN", "input"),
    ("2", "OUT", "output"),
];
const AD_AD8019ARU_B: &[CernLead] = &[
    ("10", "+IN", "input"),
    ("11", "-IN", "input"),
    ("12", "OUT", "output"),
];
const AD_AD8019ARU_C: &[CernLead] = &[
    ("6", "~{PWDN}", "input"),
    ("13", "+Vs", "power_in"),
    ("8", "DGND", "power_in"),
    ("9", "NC", "no_connect"),
    ("7", "NC", "no_connect"),
    ("1", "NC", "no_connect"),
    ("14", "NC", "no_connect"),
    ("5", "-Vs", "power_in"),
];
const AD_ADA4312_1_A: &[CernLead] = &[
    ("3", "+IN", "input"),
    ("2", "-IN", "input"),
    ("16", "OUT", "tri_state"),
];
const AD_ADA4312_1_B: &[CernLead] = &[
    ("10", "+IN", "input"),
    ("11", "-IN", "input"),
    ("13", "OUT", "tri_state"),
];
const AD_ADA4312_1_C: &[CernLead] = &[
    ("9", "SD", "input"),
    ("5", "IADJ", "input"),
    ("14", "VCC", "power_in"),
    ("4", "GND", "power_in"),
    ("7", "VEE", "power_in"),
    ("17", "EP", "passive"),
    ("1", "NC", "no_connect"),
    ("6", "NC", "no_connect"),
    ("8", "NC", "no_connect"),
    ("12", "NC", "no_connect"),
    ("15", "NC", "no_connect"),
];
const AD_ADA4861_A: &[CernLead] = &[
    ("5", "IN+", "input"),
    ("6", "IN-", "input"),
    ("4", "+Vs", "power_in"),
    ("11", "-Vs", "power_in"),
    ("1", "PWRDOWN", "input"),
    ("7", "OUT", "output"),
];
const AD_ADA4861_B: &[CernLead] = &[
    ("12", "IN+", "input"),
    ("13", "IN-", "input"),
    ("4", "+Vs", "power_in"),
    ("11", "-Vs", "power_in"),
    ("2", "PWRDOWN", "input"),
    ("14", "OUT", "output"),
];
const AD_ADA4861_C: &[CernLead] = &[
    ("10", "IN+", "input"),
    ("9", "IN-", "input"),
    ("4", "+Vs", "power_in"),
    ("11", "-Vs", "power_in"),
    ("3", "PWRDOWN", "input"),
    ("8", "OUT", "output"),
];

const AD_ADA4004_4ACPZ_A: &[CernLead] = &[
    ("2", "IN+", "input"),
    ("1", "IN-", "input"),
    ("3", "V+", "power_in"),
    ("10", "V-", "power_in"),
    ("17", "EP", "passive"),
    ("15", "OUT", "output"),
    ("13", "NC", "no_connect"),
    ("16", "NC", "no_connect"),
];
const AD_ADA4004_4ACPZ_B: &[CernLead] = &[
    ("4", "IN+", "input"),
    ("5", "IN-", "input"),
    ("3", "V+", "power_in"),
    ("10", "V-", "power_in"),
    ("17", "EP", "passive"),
    ("6", "OUT", "output"),
    ("13", "NC", "no_connect"),
    ("16", "NC", "no_connect"),
];
const AD_ADA4004_4ACPZ_C: &[CernLead] = &[
    ("9", "IN+", "input"),
    ("8", "IN-", "input"),
    ("3", "V+", "power_in"),
    ("10", "V-", "power_in"),
    ("17", "EP", "passive"),
    ("7", "OUT", "output"),
    ("13", "NC", "no_connect"),
    ("16", "NC", "no_connect"),
];
const AD_ADA4004_4ACPZ_D: &[CernLead] = &[
    ("11", "IN+", "input"),
    ("12", "IN-", "input"),
    ("3", "V+", "power_in"),
    ("10", "V-", "power_in"),
    ("17", "EP", "passive"),
    ("14", "OUT", "output"),
    ("13", "NC", "no_connect"),
    ("16", "NC", "no_connect"),
];
const AD_ADA4870_A: &[CernLead] = &[
    ("6", "+IN", "input"),
    ("7", "-IN", "input"),
    ("2", "TFL", "output"),
    ("3", "~{SD}", "input"),
    ("4", "~{ON}", "input"),
    ("1", "VCC", "power_in"),
    ("18", "VCC", "power_in"),
    ("19", "VCC", "power_in"),
    ("20", "VCC", "power_in"),
    ("8", "OUT", "passive"),
    ("14", "OUT", "output"),
    ("15", "OUT", "passive"),
    ("16", "OUT", "passive"),
    ("17", "OUT", "passive"),
    ("5", "NC", "no_connect"),
    ("9", "NC", "no_connect"),
    ("10", "VEE", "power_in"),
    ("11", "VEE", "power_in"),
    ("12", "VEE", "power_in"),
    ("13", "VEE", "power_in"),
    ("21", "EP", "passive"),
];
const AD_ADHV4702_1_A: &[CernLead] = &[
    ("2", "IN+", "input"),
    ("12", "IN-", "input"),
    ("11", "COMP", "passive"),
    ("8", "~{SD}", "input"),
    ("7", "VCC", "power_in"),
    ("1", "Reserved", "passive"),
    ("3", "Reserved", "passive"),
    ("6", "OUT", "output"),
    ("5", "TMP", "output"),
    ("9", "RADJ", "passive"),
    ("4", "VEE", "power_in"),
    ("10", "DGND", "power_in"),
    ("13", "EP", "passive"),
];

const AD_ADL5205ACP_A: &[CernLead] = &[
    ("35", "VINA+", "input"),
    ("36", "VINA-", "input"),
    ("37", "LATCHA", "input"),
    ("38", "UPDN_DAT_A/A0", "input"),
    ("39", "UPDN_CLK_A/A1", "input"),
    ("40", "FA_A/A2", "input"),
    ("1", "~{CSA}/A3", "input"),
    ("2", "A4", "input"),
    ("3", "A5", "input"),
    ("33", "VCMA", "input"),
    ("34", "PWUPA", "input"),
    ("16", "VINB+", "input"),
    ("15", "VINB-", "input"),
    ("14", "LATCHB", "input"),
    ("13", "UPDN_DAT_B/B0", "input"),
    ("12", "UPDN_CLK_B/B1", "input"),
    ("11", "GS0/FA_B/B2", "input"),
    ("10", "GS1/~{CSB}/B3", "input"),
    ("9", "SCLK/B4", "input"),
    ("8", "SDIO/B5", "bidirectional"),
    ("18", "VCMB", "input"),
    ("17", "PWUPB", "input"),
    ("5", "MODE0", "input"),
    ("4", "MODE1", "input"),
    ("6", "PM", "input"),
    ("24", "VPOS", "power_in"),
    ("27", "VPOS", "power_in"),
    ("29", "VOUTA+", "output"),
    ("30", "VOUTA-", "output"),
    ("22", "VOUTB+", "output"),
    ("21", "VOUTB-", "output"),
    ("7", "DNC", "no_connect"),
    ("19", "DNC", "no_connect"),
    ("20", "DNC", "no_connect"),
    ("23", "DNC", "no_connect"),
    ("25", "DNC", "no_connect"),
    ("26", "DNC", "no_connect"),
    ("28", "DNC", "no_connect"),
    ("31", "DNC", "no_connect"),
    ("32", "DNC", "no_connect"),
    ("41", "EP", "power_in"),
];

const AD_ADL5535_A: &[CernLead] = &[
    ("1", "RFIN", "input"),
    ("3", "RFOUT", "output"),
    ("2", "GND", "power_in"),
];

const AD_ADL5536_A: &[CernLead] = &[
    ("1", "RFIN", "input"),
    ("3", "RFOUT", "output"),
    ("2", "GND", "power_in"),
];

pub(super) const CHANNELS: &[(&str, &[&[CernLead]])] = &[
    ("AD629", &[AD_AD629_A]),
    ("AD8207", &[AD_AD8207_A]),
    ("AD8418A", &[AD_AD8418A_A]),
    ("AD8273", &[AD_8273_A, AD_8273_B, AD_8273_P]),
    ("AD8273_a", &[AD_8273_A, AD_8273_B, AD_8273_P]),
    ("AD8279", &[AD_8273_A, AD_8273_B, AD_8273_P]),
    ("AD8275", &[AD_8275_A]),
    ("AD830", &[AD_830_A]),
    (
        "AD8145",
        &[
            AD_8145_A, AD_8145_B, AD_8145_C, AD_8145_D, AD_8145_E, AD_8145_F,
        ],
    ),
    ("AD624BDZ", &[AD_AD624BDZ]),
    ("AD625CDZ", &[AD_AD625CDZ]),
    ("AD8244", &[AD_8244_A]),
    ("AD8494", &[AD_8494_A]),
    ("AD8330ACPZ", &[AD_AD8330ACPZ_A]),
    ("AD8336", &[AD_AD8336_A, AD_AD8336_B]),
    ("AD8376", &[AD_AD8376_A, AD_AD8376_B]),
    (
        "AD8019ARU",
        &[AD_AD8019ARU_A, AD_AD8019ARU_B, AD_AD8019ARU_C],
    ),
    (
        "ADA4312-1",
        &[AD_ADA4312_1_A, AD_ADA4312_1_B, AD_ADA4312_1_C],
    ),
    ("ADA4861", &[AD_ADA4861_A, AD_ADA4861_B, AD_ADA4861_C]),
    (
        "ADA4004-4ACPZ",
        &[
            AD_ADA4004_4ACPZ_A,
            AD_ADA4004_4ACPZ_B,
            AD_ADA4004_4ACPZ_C,
            AD_ADA4004_4ACPZ_D,
        ],
    ),
    ("ADA4870", &[AD_ADA4870_A]),
    ("ADHV4702-1", &[AD_ADHV4702_1_A]),
    ("ADL5205ACP", &[AD_ADL5205ACP_A]),
    ("ADL5535", &[AD_ADL5535_A]),
    ("ADL5536", &[AD_ADL5536_A]),
];

pub(super) fn check(
    name: &str,
    unit: usize,
    body: &tiara_parts::drawing::Drawing,
) -> Result<(), String> {
    let base = name.trim_end_matches(" [alt]");
    let exchanged = base != name;
    if base == "ADL5205ACP" {
        for pad in ["39", "12"] {
            assert_eq!(
                body.terminal(pad).ok_or(name)?.shape,
                "clock",
                "{name} pad {pad}"
            );
        }
    }
    // The first chain is reversed in the three alternate input layouts.
    let chains: &[&[&str]] = match (base, unit) {
        ("AD629", 1) => &[&["2", "3"], &["1", "5"]],
        ("AD8207" | "AD8418A", 1) => &[&["8", "1"], &["7", "3"]],
        ("AD8273" | "AD8273_a" | "AD8279", 1) => &[&["2", "3"], &["12", "14"]],
        ("AD8273" | "AD8273_a" | "AD8279", 2) => &[&["6", "5"], &["10", "8"]],
        ("AD8275", 1) => &[&["2", "3"], &["5", "8", "1"]],
        ("AD830", 1) => &[&["1", "2", "3", "4"]],
        ("AD8145", 1) => &[&["10", "11"], &["6", "7"]],
        ("AD8145", 2) => &[&["4", "5"], &["2", "3"]],
        ("AD8145", 3) => &[&["30", "31"], &["28", "29"]],
        ("AD8145", 4) => &[&["13", "12"]],
        ("AD8145", 5) => &[&["18", "19"]],
        ("AD624BDZ", 1) => &[&["1", "13", "12", "11", "16", "3", "2"], &["10", "6"]],
        ("AD625CDZ", 1) => &[&["16", "15", "12", "5", "2", "1"], &["11", "7"]],
        ("AD8244", 1) => &[&["1", "5", "6", "10"], &["2", "4", "7", "9"]],
        ("AD8494", 1) => &[&["8", "1"], &["7", "3"], &["2", "5"]],
        ("AD8330ACPZ", 1) => &[&["2", "3"], &["11", "10"]],
        ("AD8336", 1) => &[&["5", "4"]],
        ("AD8336", 2) => &[&["11", "12"]],
        ("AD8376", 1) => &[
            &["30", "29"],
            &["31", "32", "1", "2", "3"],
            &["23", "25", "24", "26"],
        ],
        ("AD8376", 2) => &[
            &["11", "12"],
            &["10", "9", "8", "7", "6"],
            &["16", "18", "15", "17"],
        ],
        ("AD8019ARU", 1) => &[&["3", "4"]],
        ("ADA4312-1", 1) => &[&["2", "3"]],
        ("AD8019ARU" | "ADA4312-1", 2) => &[&["11", "10"]],
        ("ADA4861", 1) => &[&["6", "5"], &["4", "11"]],
        ("ADA4861", 2) => &[&["13", "12"], &["4", "11"]],
        ("ADA4861", 3) => &[&["9", "10"], &["4", "11"]],
        ("ADA4004-4ACPZ", 1) => &[&["1", "2"], &["3", "10"]],
        ("ADA4004-4ACPZ", 2) => &[&["5", "4"], &["3", "10"]],
        ("ADA4004-4ACPZ", 3) => &[&["8", "9"], &["3", "10"]],
        ("ADA4004-4ACPZ", 4) => &[&["12", "11"], &["3", "10"]],
        ("ADA4870", 1) => &[&["7", "6"], &["8", "14", "15", "16", "17"]],
        ("ADHV4702-1", 1) => &[&["12", "2"]],
        ("ADL5205ACP", 1) => &[
            &["35", "36", "37", "38", "39", "40", "1", "2", "3"],
            &["16", "15", "14", "13", "12", "11", "10", "9", "8"],
            &["39", "12"],
            &["29", "30", "22", "21"],
        ],
        ("ADL5535" | "ADL5536", 1) => &[&["1", "2"], &["3", "2"]],
        // Supply units have no signal pairs.
        ("AD8273" | "AD8273_a" | "AD8279" | "AD8019ARU" | "ADA4312-1", 3) | ("AD8145", 6) => &[],
        _ => return Err(format!("{name} unit {unit} has no order table")),
    };
    for (index, chain) in chains.iter().enumerate() {
        for pair in chain.windows(2) {
            let &[first, second] = pair else {
                continue;
            };
            let (upper, lower) = if exchanged && index == 0 {
                (second, first)
            } else {
                (first, second)
            };
            let above = body
                .terminal(upper)
                .ok_or_else(|| format!("{name} unit {unit} missing {upper}"))?;
            let below = body
                .terminal(lower)
                .ok_or_else(|| format!("{name} unit {unit} missing {lower}"))?;
            assert!(
                above.position_nm[1] > below.position_nm[1],
                "{name} unit {unit} pad {upper} must be above pad {lower}"
            );
        }
    }
    if base == "ADA4870" {
        assert_eq!(body.bonds.len(), 1);
        assert_eq!(body.bonds[0], ["14", "8", "15", "16", "17"]);
    }
    if base == "AD8145" && matches!(unit, 4 | 5) && body.style == 2 {
        check_comparator_box(name, unit, body);
    }
    Ok(())
}

/// The IEC comparator view is one labelled rectangle without an amplifier triangle.
pub(super) fn check_comparator_box(name: &str, unit: usize, body: &tiara_parts::drawing::Drawing) {
    use tiara_parts::drawing::Geometry;

    let mut boxes = 0;
    let mut steps = 0;
    let mut labels = Vec::new();
    for graphic in &body.artwork.graphics {
        match &graphic.geometry {
            Geometry::Rectangle { .. } => boxes += 1,
            Geometry::Text { label } => labels.push(label.value.as_str()),
            Geometry::Polyline { points } => {
                if let [a, b, c, d] = points.as_slice()
                    && a[0] < b[0]
                    && b[0] == c[0]
                    && c[0] < d[0]
                    && a[1] == b[1]
                    && b[1] < c[1]
                    && c[1] == d[1]
                {
                    let x = i32::midpoint(a[0], b[0]);
                    let back = [[x, a[1]], [x, c[1]], *c];
                    assert!(body.artwork.graphics.iter().any(|g|matches!(&g.geometry,Geometry::Polyline{points}if points.as_slice()==back)));
                    steps += 1;
                }
                // A closed outline with three corners repeats its first point.
                let triangle = matches!(points.as_slice(), [first, _, _, last] if first == last);
                assert!(!triangle, "{name} unit {unit} contains a triangle");
            }
            _ => {}
        }
    }
    assert_eq!(steps, 1, "{name} unit {unit} comparator hysteresis");
    assert_eq!(boxes, 1, "{name} unit {unit} rectangles");
    for wanted in ["UCOMP", "X", "Y", "X > Y"] {
        assert!(
            labels.contains(&wanted),
            "{name} unit {unit} missing label {wanted}"
        );
    }
}
