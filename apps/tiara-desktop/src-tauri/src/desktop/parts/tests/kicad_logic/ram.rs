use super::{Drawing, serial_memory::signal};

pub(super) fn unused_pads(
    name: &str,
    last: u16,
) -> (&'static [&'static str], u16, std::ops::RangeInclusive<u16>) {
    let (pads, unit): (&[&str], _) = match name {
        "IDT7027_TQ100" => (&["7", "8", "9", "50", "67", "68", "69", "91"], 1),
        "IDT71V65903S" => (&["A1", "N5", "P5", "P7", "R5", "R7"], 1),
        "H5AN8G8NAFR-UHC" => (&["F2", "G2", "G8", "N7"], 1),
        _ if name.starts_with("IS43LQ32256A") => (&["AA1", "AA12", "AB1", "AB12"], 2),
        _ => (super::parallel_memory::unused_pads(name), 1),
    };
    (pads, unit, 1..=last)
}

pub(super) fn check(body: &Drawing, name: &str, unit: u16) {
    let pin = |number: &str, label: &str, role: &str| signal(body, name, number, label, role);
    match name {
        "IDT7006PF" => {
            pin("39", "~{BUSYR}", "bidirectional");
            pin("42", "~{BUSYL}", "bidirectional");
            pin("43", "~{INTL}", "output");
            pin("40", "M/~{S}", "input");
        }
        "IDT7027_TQ100" => {
            pin("12", "~{CE0L}", "input");
            pin("13", "CE1L", "input");
            pin("63", "CE1R", "input");
            pin("64", "~{CE0R}", "input");
            pin("86", "~{BUSYR}", "bidirectional");
            pin("89", "~{BUSYL}", "bidirectional");
            pin("20", "I/O15L", "bidirectional");
            pin("55", "I/O14R", "bidirectional");
            pin("56", "I/O15R", "bidirectional");
        }
        "IDT7132" => {
            pin("3", "~{BUSYL}", "open_collector");
            pin("45", "~{BUSYR}", "open_collector");
            for bit in 0..8 {
                pin(
                    &(16 + bit).to_string(),
                    &format!("I/O{bit}L"),
                    "bidirectional",
                );
                pin(
                    &(25 + bit).to_string(),
                    &format!("I/O{bit}R"),
                    "bidirectional",
                );
            }
        }
        "IDT71V65903S" => {
            pin("A9", "A18", "input");
            pin("A6", "~{CE2}", "input");
            pin("B3", "CE2", "input");
            pin("B6", "CLK", "input");
            pin("C11", "IOP1", "bidirectional");
            pin("N1", "IOP2", "bidirectional");
        }
        _ if name.starts_with("IDT720") => {
            pin("1", "~{W}", "input");
            pin("15", "~{R}", "input");
            pin("20", "~{XO/HF}", "output");
            pin("23", "~{FL/RT}", "input");
            for (bit, number) in ["9", "10", "11", "12", "16", "17", "18", "19", "13"]
                .iter()
                .enumerate()
            {
                pin(number, &format!("Q{bit}"), "tri_state");
            }
        }
        "M48Tx2" | "M48Zx2" => {
            pin("18", "~{E}", "input");
            pin("19", "A10", "input");
            pin("20", "~{G}", "input");
            pin("21", "~{W}", "input");
        }
        _ => check_dram(body, name, unit),
    }
}

fn check_dram(body: &Drawing, name: &str, unit: u16) {
    let pin = |number, label, role| signal(body, name, number, label, role);
    match name {
        _ if name.starts_with("IS43LQ32256A") => match unit {
            1 => {
                pin("B2", "DQ0_A", "bidirectional");
                pin("B9", "DQ15_A", "bidirectional");
                pin("J8", "CK_T_A", "input");
            }
            2 => {
                pin("AA2", "DQ0_B", "bidirectional");
                pin("AA9", "DQ15_B", "bidirectional");
                pin("P8", "CK_T_B", "input");
                pin("A5", "ZQ0", "passive");
                pin("T11", "~{RESET}", "input");
            }
            _ => panic!("{name} unexpected channel {unit}"),
        },
        "H5AN8G8NAFR-UHC" => {
            pin("B9", "ZQ", "passive");
            pin("D7", "DQ3", "bidirectional");
            pin("L9", "~{ALERT}", "open_collector");
        }
        _ if name.starts_with("MT40A512M16") || name == "H5AN8G6NAFR-xxC" => {
            let mask = if name.starts_with("MT") {
                "~{LDM/LDBI}"
            } else {
                "~{DML/DBIL}"
            };
            pin("E7", mask, "bidirectional");
            pin("F9", "ZQ", "passive");
            pin("L3", "~{ACT}", "input");
            pin("P9", "~{ALERT}", "open_collector");
        }
        _ if name.starts_with("MT41K256M16") || name == "AS4C256M16D3" => {
            pin("A3", "DQ15", "bidirectional");
            pin("L8", "ZQ", "passive");
            pin("T2", "~{RESET}", "input");
        }
        _ if ["AS4C4M16SA", "MT48LC", "W9812G6KH", "IS42S16400J"]
            .iter()
            .any(|prefix| name.starts_with(prefix)) =>
        {
            pin("16", "~{WE}", "input");
            pin("22", "A10/AP", "input");
            pin("38", "CLK", "input");
            if name.starts_with("MT48LC") {
                pin("36", "A12", "input");
            }
        }
        _ => (),
    }
}
