use super::{Drawing, serial_memory::signal};

pub(super) fn check(body: &Drawing, lib: &str, name: &str) {
    if body.style_name == "IEC 60617" {
        check_organization(body, name);
    }
    match lib {
        "Memory_EEPROM" => eeprom(body, name),
        "Memory_Flash"
            if ["28", "29", "AM29", "M29", "SST39"]
                .iter()
                .any(|prefix| name.starts_with(*prefix)) =>
        {
            flash(body, name);
            let width = match name {
                "AM29PDL128G" => 32,
                "28F400" => 16,
                _ if name.starts_with("AM29F400") => 16,
                _ => 8,
            };
            check_bus(body, name, width);
        }
        "Memory_RAM"
            if [
                "AS6C", "AS7C", "CY62", "CY7C199", "HM62", "HY6264", "IS6", "KM62256", "R1LP0108",
                "uPD4364",
            ]
            .iter()
            .any(|prefix| name.starts_with(*prefix)) =>
        {
            sram(body, name);
            check_bus(body, name, if name == "AS6C1616" { 16 } else { 8 });
        }
        _ => (),
    }
}

fn check_organization(body: &Drawing, name: &str) {
    let expected: &[&str] = match name {
        "24LC00" => &["16 × 8"],
        "24LC01" => &["128 × 8"],
        "24LC02" => &["256 × 8"],
        "24LC04" => &["512 × 8"],
        "24LC08" => &["1k × 8"],
        "24LC16" => &["2k × 8"],
        "24LC32" => &["4k × 8"],
        "24LC64" => &["8k × 8"],
        "24LC128" => &["16k × 8"],
        "24LC256" => &["32k × 8"],
        "24LC512" => &["64k × 8"],
        "24LC1025" => &["128k × 8"],
        "28F400" => &["256k × 16", "512k × 8"],
        "AM29PDL128G" => &["8M × 16", "4M × 32"],
        "AS6C1616" => &["1M × 16"],
        _ => return,
    };
    for organization in expected {
        assert!(
            body.artwork.graphics.iter().any(|g| matches!(
                &g.geometry, super::Geometry::Text { label } if label.value == *organization
            )),
            "{name} missing {organization}"
        );
    }
}

fn check_bus(body: &Drawing, name: &str, width: usize) {
    let mut lanes = std::collections::BTreeSet::new();
    for pin in &body.pins {
        if pin.name.starts_with("DQ") || pin.name.starts_with("I/O") {
            assert_eq!(pin.electrical, "bidirectional", "{name} pad {}", pin.number);
            assert!(lanes.insert(&pin.name), "{name} duplicate {}", pin.name);
        }
    }
    assert_eq!(lanes.len(), width, "{name} bus width");
}

fn eeprom(body: &Drawing, name: &str) {
    let pin = |n, label, role| signal(body, name, n, label, role);
    match name {
        "24AA02-OT" | "24AA02E-OT" | "24AA025E-OT" => {
            pin("1", "SCL", "input");
            pin("2", "VSS", "power_in");
            pin("3", "SDA", "bidirectional");
            if name == "24AA025E-OT" {
                pin("4", "A1", "input");
                pin("5", "A0", "input");
                pin("6", "VCC", "power_in");
            } else {
                pin("4", "VCC", "power_in");
                if name == "24AA02-OT" {
                    pin("5", "WP", "input");
                }
            }
        }
        _ if name.starts_with("M24C") => {
            pin("1", "E0", "input");
            pin("2", "E1", "input");
            pin("3", "E2", "input");
            pin("7", "~{WC}", "input");
        }
        _ if name.starts_with("24LC") || name.starts_with("CAT24") || name.starts_with("24AA") => {
            pin("4", "VSS", "power_in");
            pin("5", "SDA", "bidirectional");
            pin("6", "SCL", "input");
            pin("8", "VCC", "power_in");
            if !matches!(name, "24LC00" | "24AA02E-SN" | "24AA025E-SN") {
                pin("7", "WP", "input");
            }
            if name == "24LC1025" {
                pin("3", "A2/VCC", "input");
            } else if matches!(
                name,
                "24LC32"
                    | "24LC64"
                    | "24LC128"
                    | "24LC256"
                    | "24LC512"
                    | "24AA025E-SN"
                    | "CAT24C128"
                    | "CAT24C256"
            ) {
                pin("1", "A0", "input");
                pin("3", "A2", "input");
            }
        }
        _ => (),
    }
}

fn flash(body: &Drawing, name: &str) {
    let pin = |n, label, role| signal(body, name, n, label, role);
    match name {
        "28F400" => {
            pin("1", "VPP", "power_in");
            pin("31", "DQ15/A-1", "bidirectional");
            pin("44", "~{RP}", "input");
        }
        "AM29PDL128G" => {
            for pad in ["D2", "D8", "G1", "G7"] {
                pin(pad, "VIO", "power_in");
            }
            pin("G4", "VSS", "power_in");
            pin("A4", "RY/~{BY}", "open_collector");
            pin("C6", "DQ31/A-1", "bidirectional");
            pin("E4", "~{RESET}", "input");
        }
        "29F010-TSOP-SP" | "29W040" => {
            pin("8", "VCC", "power_in");
            pin("24", "VSS", "power_in");
            if name == "29W040" {
                pin("6", "A17", "input");
                pin("9", "A18", "input");
            }
        }
        "M29W004" | "M29W008" => {
            pin("10", "~{RP}", "input");
            pin("12", "~{RB}", "open_collector");
            if name == "M29W008" {
                pin("37", "A19", "input");
            }
        }
        _ if name.starts_with("AM29F400") => {
            let tsop = name.ends_with("Ex");
            pin(if tsop { "15" } else { "2" }, "RY/~{BY}", "open_collector");
            pin(if tsop { "45" } else { "31" }, "DQ15/A-1", "bidirectional");
        }
        _ if name.starts_with("SST39SF") => {
            pin("31", "~{WE}", "input");
            if name != "SST39SF010" {
                pin("30", "A17", "input");
            }
            if name == "SST39SF040" {
                pin("1", "A18", "input");
            }
        }
        _ => (),
    }
}

fn sram(body: &Drawing, name: &str) {
    let pin = |n, label, role| signal(body, name, n, label, role);
    match name {
        "CY62256-70PC" | "CY7C199" => {
            // The DIP has the same address order as the Cypress SOJ.
            for (i, pad) in [21, 23, 24, 25, 26, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
                .iter()
                .enumerate()
            {
                signal(body, name, &pad.to_string(), &format!("A{i}"), "input");
            }
        }
        "KM62256CLP" | "HM62256BLP" => {
            pin("1", "A14", "input");
            pin("21", "A10", "input");
            pin(
                "11",
                if name == "KM62256CLP" { "I/O1" } else { "I/O0" },
                "bidirectional",
            );
        }
        "AS6C1616" => {
            pin("14", "~{UB}", "input");
            pin("15", "~{LB}", "input");
            pin("45", "DQ15", "bidirectional");
        }
        "AS6C1008-xxB" => {
            pin("G3", "~{CE}", "input");
            pin("A3", "CE2", "input");
            pin("D1", "VSS", "power_in");
            pin("D6", "VCC", "power_in");
        }
        "IS61C5128AS-25HLI" => {
            pin("6", "A18", "input");
            pin("9", "A17", "input");
        }
        "IS61C5128AS-25QLI" | "IS61C5128AS-25TLI" => {
            pin("1", "A17", "input");
            pin("30", "A18", "input");
        }
        _ => (),
    }
}

pub(super) fn unused_pads(name: &str) -> &'static [&'static str] {
    match name {
        "24LC00" | "24AA02E-SN" => &["1", "2", "3", "7"],
        "24AA025E-SN" => &["7"],
        "24AA02E-OT" => &["5"],
        "24LC01" | "24LC02" | "24LC04" | "24LC08" | "24LC16" => &["1", "2", "3"],
        "29F010-TSOP-SP" => &["6", "9"],
        "AM29PDL128G" => &["A5", "F4", "F5", "J4", "K4", "K5"],
        "M29W004" => &["11", "29", "37", "38"],
        "M29W008" => &["11", "29", "38"],
        "SST39SF010" => &["1", "30"],
        "SST39SF020" => &["1"],
        "AS6C1616" => &["10", "13", "47"],
        "AS6C1008-xxB" => &["C3", "F3", "F4"],
        _ => &[],
    }
}
