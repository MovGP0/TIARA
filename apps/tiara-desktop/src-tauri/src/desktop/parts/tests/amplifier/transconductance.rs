use super::packages::{PinCheck, check_packages};

// FN475 p1, ALFA AS13704 v2 p1, National DS007980 p1, TI LM13700
// Rev F p3, National DS009300 connection diagrams.
#[test]
fn transconductance_amplifier_packages_keep_current_inputs_and_buffers_separate()
-> Result<(), String> {
    check_packages(
        &[
            ("CA3080 CA3080A", "3 2 6 5 4 7", "1 8"),
            (
                "AS13704",
                "3 4 5 1 2|10 9 8 12 11|15 16 17 13 14|22 21 20 24 23|6 19",
                "7 18",
            ),
            (
                "LM13600 LM13700",
                "14 13 12 16 15|10 9|3 4 5 1 2|7 8|6 11",
                "",
            ),
            ("LM4250", "3 2 6 1 5 8 4 7", ""),
        ],
        special_pins,
    )
}

fn special_pins(name: &str) -> &'static [PinCheck] {
    match name {
        "CA3080" | "CA3080A" => &[("5", "IABC", "input"), ("6", "", "output")],
        "AS13704" => &[
            ("1", "IABC", "input"),
            ("12", "IABC", "input"),
            ("13", "IABC", "input"),
            ("24", "IABC", "input"),
            ("2", "I_D", "input"),
            ("11", "I_D", "input"),
            ("14", "I_D", "input"),
            ("23", "I_D", "input"),
        ],
        "LM13600" | "LM13700" => &[
            ("1", "IABC", "input"),
            ("16", "IABC", "input"),
            ("2", "I_D", "input"),
            ("15", "I_D", "input"),
            ("7", "", "input"),
            ("8", "", "output"),
            ("10", "", "input"),
            ("9", "", "output"),
        ],
        "LM4250" => &[
            ("1", "NULL", "passive"),
            ("5", "NULL", "passive"),
            ("8", "ISET", "input"),
        ],
        _ => panic!("missing amplifier {name}"),
    }
}
