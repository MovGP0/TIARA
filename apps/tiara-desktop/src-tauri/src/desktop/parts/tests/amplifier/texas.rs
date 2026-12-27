use super::packages::{PinCheck, check_packages};

const CHANNELS: &[(&str, &str, &str)] = &[
    ("LMH6551MA LMH6551MM", "1 8 2 4 5 3 6", "7"),
    ("LMH6733", "1 2 14 16|4 5 12 3|7 8 10 6|9,13 11,15", ""),
    (
        "LOG114AxRGV",
        "4 3 5 7 9 10 11 12 13 14 15 16 1 6,17 8",
        "2",
    ),
    ("OPA2691-14", "1 2 14 3|7 6 8 5|4 11", "9 10 12 13"),
    (
        "OPA2695xRGT",
        "15 2 13 1|6 3 8 4|9,12 10,11 17",
        "5 7 14 16",
    ),
    ("OPA2890IDGS", "10 1 9 2|6 5 7 4|3 8", ""),
    ("OPA355NA", "4 3 1 5 2 6", ""),
    (
        "OPA569DWP",
        "5 6 14,15 2 9 3 19 4 7 8 1,10,11,20,21 12,13 17,18",
        "16",
    ),
    ("OPA818xDRG", "3 4 7 2 1 5 8 9", "6"),
    ("OPA855xDSG OPA858xDSG OPA859xDSG", "3 4 6,1 8 5,9 7", "2"),
    ("THS3491xDDA", "2 3 6 8 1 4 7 9", "5"),
    ("THS4226DGQ", "2 3 1 5|8 7 9 6|4 10 11", ""),
    (
        "TLV9064xRTE",
        "16 1 15|4 3 5|9 10 8|13 12 14|2 11,17",
        "6 7",
    ),
    (
        "TLV9064SxRTE",
        "16 1 15 6|4 3 5|9 10 8 7|13 12 14|2 11,17",
        "",
    ),
];

#[test]
fn ti_amplifier_packages_keep_controls_and_power_bonds_on_reload() -> Result<(), String> {
    check_packages(CHANNELS, special_pins)
}

fn special_pins(name: &str) -> &'static [PinCheck] {
    match name {
        "LMH6551MA" | "LMH6551MM" => &[
            ("2", "VCM", "input"),
            ("4", "+", "output"),
            ("5", "-", "output"),
        ],
        "LMH6733" => &[
            ("16", "~{DIS}", "input"),
            ("3", "~{DIS}", "input"),
            ("6", "~{DIS}", "input"),
        ],
        "LOG114AxRGV" => &[
            ("3", "I_{2}", "input"),
            ("4", "I_{1}", "input"),
            ("7", "COM", "input"),
            ("16", "V_{REF}", "output"),
        ],
        "OPA2691-14" => &[("3", "~{DIS_A}", "input"), ("5", "~{DIS_B}", "input")],
        "OPA2695xRGT" => &[
            ("1", "~{DIS_A}", "input"),
            ("4", "~{DIS_B}", "input"),
            ("17", "EP", "passive"),
        ],
        "OPA2890IDGS" => &[
            ("1", "+", "input"),
            ("10", "-", "input"),
            ("2", "~{DIS}", "input"),
            ("4", "~{DIS}", "input"),
        ],
        "OPA355NA" => &[("1", "", "tri_state"), ("5", "ENABLE", "input")],
        "OPA569DWP" => &[
            ("2", "POUT1", "passive"),
            ("9", "POUT2", "passive"),
            ("3", "ISET", "output"),
            ("19", "IMON", "output"),
        ],
        "OPA818xDRG" => &[
            ("1", "~{PD}", "input"),
            ("2", "FB", "output"),
            ("9", "EP", "passive"),
        ],
        "OPA855xDSG" | "OPA858xDSG" | "OPA859xDSG" => {
            &[("1", "FB", "input"), ("8", "~{PD}", "input")]
        }
        "THS3491xDDA" => &[("1", "REF", "input"), ("8", "~{PD}", "input")],
        "THS4226DGQ" => &[("5", "~{PD}", "input"), ("6", "~{PD}", "input")],
        "TLV9064SxRTE" => &[
            ("6", "~{SHDN_{12}}", "input"),
            ("7", "~{SHDN_{34}}", "input"),
            ("5", "", "tri_state"),
            ("8", "", "tri_state"),
            ("14", "", "tri_state"),
            ("15", "", "tri_state"),
        ],
        "TLV9064xRTE" => &[("6", "NC", "no_connect"), ("7", "NC", "no_connect")],
        _ => panic!("Missing pin checks for {name}"),
    }
}
