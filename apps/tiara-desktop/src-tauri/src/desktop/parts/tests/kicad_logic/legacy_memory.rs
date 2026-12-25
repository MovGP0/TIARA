use super::Drawing;
use tiara_parts::Component;

pub(super) fn check_package(component: &Component, name: &str, last: u16) {
    let (total, used): (u16, &[u16]) = match name {
        "AT45DB161-JC" => (32, &[1, 4, 5, 6, 7, 27, 28, 29, 32]),
        _ if name.starts_with("AT45DB161") && name.contains("-RC") => {
            assert!(component.field("Footprint").is_empty());
            (28, &[1, 4, 5, 6, 7, 23, 24, 25, 28])
        }
        _ if name.starts_with("AT45DB161") && name.contains("-TC") => {
            assert!(component.field("Footprint").contains("TSOP-I-28"));
            (28, &[1, 2, 3, 6, 7, 11, 12, 13, 14])
        }
        "EPC2Lx20" => (20, &[1, 2, 3, 4, 5, 8, 9, 10, 11, 12, 13, 14, 18, 19, 20]),
        "IS25WP256D-xM" => (16, &[1, 2, 3, 7, 8, 9, 10, 15, 16]),
        "GD25D05CT" | "GD25D10CT" => (8, &[1, 2, 3, 4, 5, 6, 8]),
        "KM28C64A" => (28, &(2..=25).chain([27, 28]).collect::<Vec<_>>()),
        "KM28C65A" => (28, &(1..=25).chain([27, 28]).collect::<Vec<_>>()),
        _ if name.starts_with("93") && name.ends_with("xxC") => (8, &[1, 2, 3, 4, 5, 6, 8]),
        _ if name.starts_with("93") && !name.ends_with("OT") => (8, &[1, 2, 3, 4, 5, 8]),
        "25LCxxx-MF" | "25CSM04xxMF" | "M25PX32-VMP" => {
            let footprint = if name == "25LCxxx-MF" {
                "DFN-S-8-1EP_6x5mm_P1.27mm"
            } else {
                "WDFN-8-1EP_6x5mm_P1.27mm_EP3.4x4mm"
            };
            assert_eq!(
                component.field("Footprint"),
                format!("Package_DFN_QFN:{footprint}")
            );
            (9, &[1, 2, 3, 4, 5, 6, 7, 8, 9])
        }
        _ => return,
    };
    for style in 1..=last {
        let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
        assert_eq!(pins.len(), usize::from(total), "{name}");
        for n in 1..=total {
            let number = n.to_string();
            let pin = pins
                .iter()
                .find(|p| p.number == number)
                .unwrap_or_else(|| panic!("{name} pad {n}"));
            let unused = !used.contains(&n);
            assert_eq!(pin.hidden, unused, "{name} pad {n}");
            assert_eq!(pin.electrical == "no_connect", unused, "{name} pad {n}");
            if unused {
                assert_eq!(
                    pin.name,
                    if name == "AT45DB161-JC" && matches!(n, 16 | 17) {
                        "DNC"
                    } else {
                        "NC"
                    }
                );
            }
        }
    }
}

fn expect_pin(body: &Drawing, name: &str, number: &str, label: &str, role: &str) {
    let pin = body
        .terminal(number)
        .unwrap_or_else(|| panic!("{name} pad {number}"));
    assert_eq!(pin.name, label, "{name} pad {number}");
    assert_eq!(pin.electrical, role, "{name} pad {number}");
    let shape = if matches!(
        label,
        "CLK" | "SCLK" | "SCK" | "TCK" | "SRCK" | "SWCK" | "SC" | "C"
    ) || (label == "DCLK" && role == "input")
    {
        "clock"
    } else if label.starts_with("~{") && label.ends_with('}') {
        "inverted"
    } else {
        "line"
    };
    assert_eq!(pin.shape, shape, "{name} pad {number}");
}

pub(super) fn check(body: &Drawing, lib: &str, name: &str) {
    if !lib.starts_with("Memory_") {
        return;
    }
    let pin = |n, label, role| expect_pin(body, name, n, label, role);
    match name {
        "TMS4C1050N" => {
            pin("1", "W", "input");
            pin("3", "SWCK", "input");
            pin("8", "VSS", "power_in");
            pin("9", "Q3", "tri_state");
            pin("12", "Q0", "tri_state");
            pin("13", "SRCK", "input");
            pin("15", "R", "input");
        }
        "MK4116N" | "MK4164N" | "HM50256P" | "TMM41256AP" => {
            match name {
                "MK4116N" => {
                    pin("1", "VBB", "power_in");
                    pin("8", "VDD", "power_in");
                    pin("9", "VCC", "power_in");
                }
                "MK4164N" => pin("1", "~{RFSH}", "input"),
                _ => pin("1", "A8", "input"),
            }
            pin("4", "~{RAS}", "input");
            pin("6", "A2", "input");
            pin("7", "A1", "input");
            pin("14", "DOUT", "tri_state");
            pin("15", "~{CAS}", "input");
        }
        "uPD41264C" => {
            pin("1", "SC", "input");
            pin("4", "~{DT/OE}", "input");
            pin("7", "~{WB/WE}", "input");
            pin("20", "W3/IO3", "bidirectional");
            pin("21", "~{SOE}", "input");
            pin("23", "SO3", "tri_state");
        }
        "KM28C64A" | "KM28C65A" | "28C256" | "uPD4168C" | "uPD42832C" | "TC51832P" => {
            for (i, pad) in ["11", "12", "13", "15", "16", "17", "18", "19"]
                .iter()
                .enumerate()
            {
                let lane = i + usize::from(name == "TC51832P");
                expect_pin(body, name, pad, &format!("I/O{lane}"), "bidirectional");
            }
            pin("20", "~{CE}", "input");
            match name {
                "KM28C65A" => pin("1", "RDY/~{BSY}", "open_collector"),
                "28C256" => pin("26", "A13", "input"),
                "uPD4168C" => pin("1", "~{RFSH}", "input"),
                "uPD42832C" | "TC51832P" => pin("22", "~{OE/RFSH}", "input"),
                _ => (),
            }
        }
        _ if name.starts_with("93") => {
            if name.ends_with("OT") {
                pin("1", "DO", "tri_state");
                pin("4", "CLK", "input");
                pin("5", "CS", "input");
            } else {
                pin("1", "CS", "input");
                pin("2", "CLK", "input");
                pin("4", "DO", "tri_state");
                if name.ends_with('C') {
                    pin("6", "ORG", "input");
                }
            }
        }
        _ if name.starts_with("M95") => {
            pin("1", "~{S}", "input");
            pin("2", "Q", "tri_state");
            pin("6", "C", "input");
        }
        _ if lib == "Memory_EEPROM"
            && ["25CS", "25LC", "AT25", "BR25", "CAT250"]
                .iter()
                .any(|p| name.starts_with(p)) =>
        {
            pin("1", "~{CS}", "input");
            pin("2", "SO", "tri_state");
            pin("6", "SCK", "input");
            if name.contains('-') || name.ends_with("MF") {
                pin("9", "EP", "passive");
                assert!(!body.has_stacks());
            }
        }
        _ if lib == "Memory_Flash" => flash(body, name),
        _ => (),
    }
}

fn flash(body: &Drawing, name: &str) {
    let pin = |n, label, role| expect_pin(body, name, n, label, role);
    match name {
        "AT45DB161D-SU" => {
            pin("3", "~{RESET}", "input");
            pin("8", "SO", "tri_state");
        }
        _ if name.starts_with("AT45DB161") => {
            let (busy, cs, out) = if name.contains("-TC") {
                ("1", "11", "14")
            } else if name.contains("-RC") {
                ("23", "4", "7")
            } else {
                ("27", "4", "7")
            };
            pin(busy, "RDY/~{BUSY}", "open_collector");
            pin(cs, "~{CS}", "input");
            pin(out, "SO", "tri_state");
        }
        "EPC2Lx20" => {
            pin("1", "TDO", "tri_state");
            pin("4", "DCLK", "bidirectional");
            pin("8", "OE", "bidirectional");
            pin("13", "~{INIT_CONF}", "open_collector");
        }
        "EPCQ16ASI8N" | "EPCQ32ASI8N" => {
            pin("6", "DCLK", "input");
            pin("7", "DATA3", "bidirectional");
        }
        "GD25D05CT" | "GD25D10CT" => {
            pin("2", "SO/O1", "tri_state");
            pin("5", "SI/IO0", "bidirectional");
        }
        "GD25QxxxEY" => pin("7", "~{HOLD}/~{RESET}/IO3", "bidirectional"),
        "IS25WP256D-xM" => pin("3", "~{RESET}/NC", "input"),
        "MT25QUxxxxxx1xW7" => {
            pin("3", "~{W}/DQ2", "bidirectional");
            pin("7", "~{HOLD}/DQ3", "bidirectional");
            pin("9", "EP/VSS", "passive");
        }
        "M25PX32-VMW" | "M25PX32-VMP" => {
            pin("2", "DQ1", "bidirectional");
            pin("3", "~{W}/VPP", "input");
            pin("5", "DQ0", "bidirectional");
        }
        _ if name.starts_with("XTSD") => {
            pin("3", "CLK", "input");
            pin("5", "CMD/DI", "bidirectional");
            pin("6", "SD0/DO", "bidirectional");
        }
        _ => (),
    }
}
