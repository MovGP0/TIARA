//! CERN wideband amplifiers. Expected pad functions follow the manufacturer
//! pin tables. Repeated VOUT contacts use one ERC driver per amplifier.
use super::CernLead;
use tiara_parts::drawing::{Drawing, Geometry};

// TI and Analog Devices differential drivers and wideband receivers.
const LMH2832: &[&[CernLead]] = &[
    &[
        ("1", "INMA", "input"),
        ("30", "OUTMA", "output"),
        ("31", "OUTPA", "output"),
        ("36", "PDA", "input"),
        ("40", "INPA", "input"),
    ],
    &[
        ("10", "INMB", "input"),
        ("11", "INPB", "input"),
        ("15", "PDB", "input"),
        ("20", "OUTPB", "output"),
        ("21", "OUTMB", "output"),
    ],
    &[
        ("2", "GND", "power_in"),
        ("3", "VCC", "power_in"),
        ("4", "~{CS}", "input"),
        ("5", "SCLK", "input"),
        ("6", "SDI", "input"),
        ("7", "SDO", "tri_state"),
        ("8", "VCC", "power_in"),
        ("9", "GND", "power_in"),
        ("12", "GND", "power_in"),
        ("13", "VCC", "power_in"),
        ("14", "VCC", "power_in"),
        ("16", "VCC", "power_in"),
        ("17", "VCC", "power_in"),
        ("18", "VCC", "power_in"),
        ("19", "GND", "power_in"),
        ("22", "GND", "power_in"),
        ("23", "VCC", "power_in"),
        ("24", "VCC", "power_in"),
        ("25", "VCC", "power_in"),
        ("26", "VCC", "power_in"),
        ("27", "VCC", "power_in"),
        ("28", "VCC", "power_in"),
        ("29", "GND", "power_in"),
        ("32", "GND", "power_in"),
        ("33", "VCC", "power_in"),
        ("34", "VCC", "power_in"),
        ("35", "VCC", "power_in"),
        ("37", "VCC", "power_in"),
        ("38", "VCC", "power_in"),
        ("39", "GND", "power_in"),
        ("41", "EP_GND", "power_in"),
    ],
];
const LMH5401: &[&[CernLead]] = &[&[
    ("1", "VS+", "power_in"),
    ("2", "CM", "input"),
    ("3", "VS-", "power_in"),
    ("4", "FB+", "output"),
    ("5", "IN-", "input"),
    ("6", "IN+", "input"),
    ("7", "FB-", "output"),
    ("8", "VS-", "power_in"),
    ("9", "PD", "input"),
    ("10", "VS+", "power_in"),
    ("11", "GND", "power_in"),
    ("12", "OUT-", "output"),
    ("13", "OUT+", "output"),
    ("14", "GND", "power_in"),
]];
const LMH6401: &[&[CernLead]] = &[&[
    ("1", "SDI", "input"),
    ("2", "INP", "input"),
    ("3", "INM", "input"),
    ("4", "SDO", "tri_state"),
    ("5", "VS-", "power_in"),
    ("6", "PD", "input"),
    ("7", "VOCM", "input"),
    ("8", "VS+", "power_in"),
    ("9", "GND", "power_in"),
    ("10", "OUTM", "output"),
    ("11", "OUTP", "output"),
    ("12", "GND", "power_in"),
    ("13", "VS+", "power_in"),
    ("14", "SCLK", "input"),
    ("15", "~{CS}", "input"),
    ("16", "VS-", "power_in"),
]];
const LMH6518SQ: &[&[CernLead]] = &[&[
    ("1", "+OUT_AUX", "tri_state"),
    ("2", "-OUT_AUX", "tri_state"),
    ("3", "VCC", "power_in"),
    ("4", "VCC", "power_in"),
    ("5", "GND", "power_in"),
    ("6", "+IN", "input"),
    ("7", "-IN", "input"),
    ("8", "GND", "power_in"),
    ("9", "~{CS}", "input"),
    ("10", "SDIO", "bidirectional"),
    ("11", "SCLK", "input"),
    ("12", "VDD", "power_in"),
    ("13", "VCM", "input"),
    ("14", "-OUT", "output"),
    ("15", "+OUT", "output"),
    ("16", "VCM_AUX", "input"),
    ("17", "EP_GND", "power_in"),
]];
const LTC6406CUD: &[&[CernLead]] = &[&[
    ("1", "~{SHDN}", "input"),
    ("2", "V+", "power_in"),
    ("3", "V-", "power_in"),
    ("4", "VOCM", "input"),
    ("5", "VTIP", "input"),
    ("6", "-IN", "input"),
    ("7", "+OUT", "tri_state"),
    ("8", "+OUTF", "tri_state"),
    ("9", "V-", "power_in"),
    ("10", "V+", "power_in"),
    ("11", "V+", "power_in"),
    ("12", "V-", "power_in"),
    ("13", "-OUTF", "tri_state"),
    ("14", "-OUT", "tri_state"),
    ("15", "+IN", "input"),
    ("16", "NC", "no_connect"),
    ("17", "EP_V-", "power_in"),
]];
const LTC6409IUDB: &[&[CernLead]] = &[&[
    ("1", "-OUT", "output"),
    ("2", "+IN", "input"),
    ("3", "~{SHDN}", "input"),
    ("4", "V+", "power_in"),
    ("5", "VOCM", "input"),
    ("6", "-IN", "input"),
    ("7", "+OUT", "output"),
    ("8", "V-", "power_in"),
    ("9", "V+", "power_in"),
    ("10", "V-", "power_in"),
    ("11", "EP_V-", "power_in"),
]];
const MAX4445: &[&[CernLead]] = &[&[
    ("1", "VCC", "power_in"),
    ("2", "VCC", "power_in"),
    ("3", "IN-", "input"),
    ("4", "RG", "passive"),
    ("5", "RG", "passive"),
    ("6", "IN+", "input"),
    ("7", "VEE", "power_in"),
    ("8", "VEE", "power_in"),
    ("9", "EN", "input"),
    ("10", "REF", "input"),
    ("11", "VEE", "power_in"),
    ("12", "VEE", "power_in"),
    ("13", "VEE", "power_in"),
    ("14", "VEE", "power_in"),
    ("15", "OUT", "output"),
    ("16", "GND", "power_in"),
]];
const MAX9626: &[&[CernLead]] = &[&[
    ("1", "IN+", "input"),
    ("2", "VOCM", "input"),
    ("3", "IN-", "input"),
    ("4", "RT-", "passive"),
    ("5", "VCC", "power_in"),
    ("6", "VCC", "power_in"),
    ("7", "OUT+", "output"),
    ("8", "~{SHDN}", "input"),
    ("9", "OUT-", "output"),
    ("10", "VEE", "power_in"),
    ("11", "VEE", "power_in"),
    ("12", "RT+", "passive"),
    ("13", "EP_VEE", "power_in"),
]];

// TI RGT, PWP and DSG packages. The THS3491 feedback trace has finite resistance.
const THS3491IRGT: &[&[CernLead]] = &[&[
    ("1", "FB", "output"),
    ("2", "NC", "passive"),
    ("3", "VIN-", "input"),
    ("4", "VIN+", "input"),
    ("5", "GND", "power_in"),
    ("6", "TJ_SENSE", "output"),
    ("7", "-VS", "power_in"),
    ("8", "-VS", "power_in"),
    ("9", "NC", "passive"),
    ("10", "VOUT", "output"),
    ("11", "VOUT", "passive"),
    ("12", "NC", "passive"),
    ("13", "+VS", "power_in"),
    ("14", "+VS", "power_in"),
    ("15", "NC", "passive"),
    ("16", "~{PD}", "input"),
    ("17", "EP", "passive"),
]];
const THS4303: &[&[CernLead]] = &[&[
    ("1", "VS-", "power_in"),
    ("2", "VS-", "power_in"),
    ("3", "VS-", "power_in"),
    ("4", "VS-", "power_in"),
    ("5", "VOUT", "output"),
    ("6", "VOUT", "passive"),
    ("7", "VOUT", "passive"),
    ("8", "VOUT", "passive"),
    ("9", "VS+", "power_in"),
    ("10", "VS+", "power_in"),
    ("11", "VS+", "power_in"),
    ("12", "VS+", "power_in"),
    ("13", "NC", "no_connect"),
    ("14", "VIN-", "input"),
    ("15", "VIN+", "input"),
    ("16", "~{PD}", "input"),
    ("17", "EP", "passive"),
]];
const THS7002: &[&[CernLead]] = &[
    &[
        ("4", "PREAMP-A_OUT", "output"),
        ("5", "PREAMP-A_IN-", "input"),
        ("6", "PREAMP-A_IN+", "input"),
        ("7", "PREAMP_VCC-", "power_in"),
        ("8", "PREAMP_VCC+", "power_in"),
        ("9", "PREAMP-B_IN+", "input"),
        ("10", "PREAMP-B_IN-", "input"),
        ("11", "PREAMP-B_OUT", "output"),
    ],
    &[
        ("1", "GND-A", "power_in"),
        ("2", "PGA-A_REF", "input"),
        ("3", "PGA-A_IN-", "input"),
        ("12", "PGA-B_IN-", "input"),
        ("13", "PGA-B_REF", "input"),
        ("14", "GND-B", "power_in"),
        ("15", "G0-B", "input"),
        ("16", "G1-B", "input"),
        ("17", "G2-B", "input"),
        ("18", "SHDN-B", "input"),
        ("19", "PGA-B_OUT", "output"),
        ("20", "CLAMP+", "input"),
        ("21", "PGA_VCC+", "power_in"),
        ("22", "PGA_VCC-", "power_in"),
        ("23", "CLAMP-", "input"),
        ("24", "PGA-A_OUT", "output"),
        ("25", "SHDN-A", "input"),
        ("26", "G2-A", "input"),
        ("27", "G1-A", "input"),
        ("28", "G0-A", "input"),
        ("29", "EP", "passive"),
    ],
];
const TRF37A73: &[&[CernLead]] = &[&[
    ("1", "VCC", "power_in"),
    ("2", "RFIN", "input"),
    ("3", "NC", "passive"),
    ("4", "NC", "passive"),
    ("5", "PWDN", "input"),
    ("6", "NC", "passive"),
    ("7", "RFOUT/DC_IN", "output"),
    ("8", "NC", "passive"),
    ("9", "EP(GND)", "power_in"),
]];

// Mini-Circuits gain stages use an RF output with a DC feed.
const PHA_101: &[&[CernLead]] = &[&[
    ("1", "RF_IN", "input"),
    ("2", "GND", "power_in"),
    ("3", "RF_OUT/DC_IN", "output"),
    ("4", "GND", "power_in"),
]];
const PHA_202: &[&[CernLead]] = &[&[
    ("1", "NC", "passive"),
    ("2", "RF_IN", "input"),
    ("3", "NC", "passive"),
    ("4", "NC", "passive"),
    ("5", "NC", "passive"),
    ("6", "NC", "passive"),
    ("7", "RF_OUT/DC_IN", "output"),
    ("8", "NC", "passive"),
    ("9", "EP/GND", "power_in"),
]];
const PMA_5455: &[&[CernLead]] = &[&[
    ("1", "RF_IN", "input"),
    ("2", "NC", "passive"),
    ("3", "NC", "passive"),
    ("4", "NC", "passive"),
    ("5", "NC", "passive"),
    ("6", "RF_OUT/DC_IN", "output"),
    ("7", "BIAS", "input"),
    ("8", "NC", "passive"),
    ("9", "EP/GND", "power_in"),
]];
const PMA2_33LN: &[&[CernLead]] = &[&[
    ("1", "BIAS", "input"),
    ("2", "RF_IN", "input"),
    ("3", "NC", "passive"),
    ("4", "NC", "passive"),
    ("5", "NC", "passive"),
    ("6", "NC", "passive"),
    ("7", "RF_OUT/DC_IN", "output"),
    ("8", "NC", "passive"),
    ("9", "EP/GND", "power_in"),
]];
const PSA_39: &[&[CernLead]] = &[&[
    ("1", "GND", "power_in"),
    ("2", "GND", "power_in"),
    ("3", "RF_IN", "input"),
    ("4", "GND", "power_in"),
    ("5", "GND", "power_in"),
    ("6", "RF_OUT/DC_IN", "output"),
]];
const TSS_13: &[&[CernLead]] = &[&[
    ("1", "VG/SHDN", "input"),
    ("2", "NC", "passive"),
    ("3", "RF_IN", "input"),
    ("4", "NC", "passive"),
    ("5", "NC", "passive"),
    ("6", "NC", "passive"),
    ("7", "RF_OUT/DC_IN", "output"),
    ("8", "NC", "passive"),
    ("9", "NC", "passive"),
    ("10", "NC", "passive"),
    ("11", "NC", "passive"),
    ("12", "NC", "passive"),
    ("13", "EP/GND", "power_in"),
]];

pub(super) const CHANNELS: &[(&str, &[&[CernLead]])] = &[
    ("LMH2832", LMH2832),
    ("LMH5401", LMH5401),
    ("LMH6401", LMH6401),
    ("LMH6518SQ", LMH6518SQ),
    ("LTC6406CUD", LTC6406CUD),
    ("LTC6409IUDB", LTC6409IUDB),
    ("MAX4445", MAX4445),
    ("MAX9626", MAX9626),
    ("THS3491IRGT", THS3491IRGT),
    ("THS4303", THS4303),
    ("THS7002", THS7002),
    ("TRF37A73", TRF37A73),
    ("PHA-101+", PHA_101),
    ("PHA-202+", PHA_202),
    ("PMA-5455+", PMA_5455),
    ("PMA2-33LN+", PMA2_33LN),
    ("PSA-39+", PSA_39),
    ("TSS-13", TSS_13),
];

pub(super) fn check(name: &str, unit: usize, body: &Drawing) -> Result<(), String> {
    for pin in &body.pins {
        let expected = match pin.name.as_str() {
            "SCLK" => "clock",
            "~{CS}" | "~{SHDN}" | "~{PD}" => "inverted",
            _ => "line",
        };
        assert_eq!(pin.shape, expected, "{name} pin {}", pin.number);
    }
    let model = name.trim_end_matches(" [alt]");
    if model == "THS3491IRGT" {
        let y = |pad| body.terminal(pad).map(|p| p.position_nm[1]).ok_or(name);
        assert_eq!(y("3")? < y("4")?, model != name);
    }
    if body.style == 2 && !(model == "LMH2832" && unit == 3) {
        let factor = match (model, unit) {
            ("THS7002", 1) | ("THS3491IRGT" | "LMH5401" | "LTC6406CUD" | "LTC6409IUDB", _) => "∞",
            ("MAX9626", _) => "1",
            ("THS4303", _) => "10",
            _ => "m",
        };
        let count = body
            .artwork
            .graphics
            .iter()
            .filter(|g| matches!(&g.geometry, Geometry::Text{label} if label.value==factor))
            .count();
        let channels = if matches!(model, "THS7002" | "LMH6518SQ") {
            2
        } else {
            1
        };
        assert_eq!(count, channels, "{name} unit {unit} gain marks");
    }
    Ok(())
}
